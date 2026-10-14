//! The daemon's launchd agent, `dev.soldunov.concierge.daemon`, in the
//! user's GUI domain. The Mac app carries it and registers it with
//! `SMAppService` (ADR 0067). The binary `just app` builds loads the
//! development one `just daemon-start` installs in `~/Library/LaunchAgents`
//! from `crates/concierge-daemon/launchd/`.
//!
//! It builds on Linux too, for its tests.

use std::path::{Path, PathBuf};

use crate::app_service::{DAEMON_AGENT, Registration, Status};
use crate::model::open_at_login::LOGIN_ITEMS;

/// The agent's label.
const LABEL: &str = "dev.soldunov.concierge.daemon";

/// Runs `launchctl` with the given arguments.
pub(super) type Launchctl<'a> = &'a mut dyn FnMut(&[&str]) -> Result<(), String>;

/// Where launchd gets the agent from when it isn't loaded.
#[derive(Debug)]
enum Source {
    /// The plist `just daemon-start` wrote, which `launchctl bootstrap`
    /// loads.
    Plist(PathBuf),
    /// The one the app carries, which `SMAppService` registers.
    App(Box<dyn Registration>),
}

/// The daemon's agent for one user.
#[derive(Debug)]
pub(super) struct Agent {
    /// The launchd domain it runs in: `gui/<uid>`.
    domain: String,
    source: Source,
}

impl Agent {
    /// The agent of the user this app runs as: the app's own when it runs
    /// from its bundle, the development one otherwise.
    #[cfg(target_os = "macos")]
    pub(super) fn of_user() -> Result<Self, String> {
        let uid = rustix::process::getuid().as_raw();
        if crate::app_service::from_bundle() {
            let agent = crate::app_service::SystemService::agent(DAEMON_AGENT);
            return Ok(Self::registered(uid, Box::new(agent)));
        }
        let home = dirs::home_dir().ok_or_else(|| "there is no home folder".to_owned())?;
        Ok(Self::installed(uid, &home))
    }

    /// The development agent, installed in `Library/LaunchAgents` in `home`.
    fn installed(uid: u32, home: &Path) -> Self {
        Self {
            domain: format!("gui/{uid}"),
            source: Source::Plist(home.join("Library/LaunchAgents").join(DAEMON_AGENT)),
        }
    }

    /// The app's agent, which `registration` registers.
    fn registered(uid: u32, registration: Box<dyn Registration>) -> Self {
        Self {
            domain: format!("gui/{uid}"),
            source: Source::App(registration),
        }
    }

    /// The service, as `launchctl` names it.
    fn service(&self) -> String {
        format!("{}/{LABEL}", self.domain)
    }

    /// Starts the daemon unless it runs already, loading the agent first
    /// when it isn't loaded.
    pub(super) fn start(&self, launchctl: Launchctl<'_>) -> Result<(), String> {
        if self.loaded(launchctl) {
            launchctl(&["kickstart", &self.service()])
        } else {
            self.load(launchctl)
        }
    }

    /// Stops the daemon if it runs and starts it again, loading the agent
    /// first when it isn't loaded.
    pub(super) fn restart(&self, launchctl: Launchctl<'_>) -> Result<(), String> {
        if self.loaded(launchctl) {
            launchctl(&["kickstart", "-k", &self.service()])
        } else {
            self.load(launchctl)
        }
    }

    fn loaded(&self, launchctl: Launchctl<'_>) -> bool {
        launchctl(&["print", &self.service()]).is_ok()
    }

    /// Loads the agent, whose `RunAtLoad` starts the daemon.
    fn load(&self, launchctl: Launchctl<'_>) -> Result<(), String> {
        match &self.source {
            Source::Plist(plist) => self.bootstrap(plist, launchctl),
            Source::App(registration) => register(registration.as_ref()),
        }
    }

    /// Loads the development agent from its plist.
    fn bootstrap(&self, plist: &Path, launchctl: Launchctl<'_>) -> Result<(), String> {
        if !plist.is_file() {
            return Err(format!(
                "its launchd agent isn't installed: there is no {}",
                plist.display()
            ));
        }
        let plist = plist
            .to_str()
            .ok_or_else(|| format!("{} isn't a UTF-8 path", plist.display()))?;
        launchctl(&["bootstrap", &self.domain, plist])
    }
}

/// Registers the app's agent. One the system has registered but launchd
/// hasn't loaded, as after `launchctl bootout`, is registered again.
fn register(agent: &dyn Registration) -> Result<(), String> {
    match agent.status() {
        Status::NotRegistered => agent.register(),
        Status::Enabled => {
            agent.unregister()?;
            agent.register()
        }
        Status::RequiresApproval => Err(format!(
            "Concierge isn't allowed to run in the background; turn it on in {LOGIN_ITEMS}"
        )),
        Status::NotFound => Err("the app doesn't carry the daemon's launchd agent".to_owned()),
    }
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;
    use std::fs;
    use std::rc::Rc;

    use tempfile::TempDir;

    use super::Agent;
    use crate::app_service::{Registration, Status};

    const SERVICE: &str = "gui/501/dev.soldunov.concierge.daemon";

    /// No calls at all.
    const NONE: [&str; 0] = [];

    /// Starting or restarting the agent.
    type Act = fn(&Agent, super::Launchctl<'_>) -> Result<(), String>;

    /// A home folder, with the agent's plist in it when `installed`.
    fn home(installed: bool) -> TempDir {
        let home = tempfile::tempdir().unwrap();
        let agents = home.path().join("Library/LaunchAgents");
        fs::create_dir_all(&agents).unwrap();
        if installed {
            fs::write(
                agents.join("dev.soldunov.concierge.daemon.plist"),
                "<plist/>",
            )
            .unwrap();
        }
        home
    }

    /// What `act` asked `launchctl`, which says the agent is `loaded` or
    /// not.
    fn asked(
        agent: &Agent,
        loaded: bool,
        act: impl FnOnce(&Agent, super::Launchctl<'_>) -> Result<(), String>,
    ) -> (Result<(), String>, Vec<String>) {
        let mut calls = Vec::new();
        let outcome = act(agent, &mut |arguments| {
            calls.push(arguments.join(" "));
            if arguments[0] == "print" && !loaded {
                Err("Could not find service in domain for user gui: 501".to_owned())
            } else {
                Ok(())
            }
        });
        (outcome, calls)
    }

    /// The app's agent as the system sees it, and what the app asked of it.
    #[derive(Debug)]
    struct Fake {
        status: Status,
        calls: Rc<RefCell<Vec<&'static str>>>,
    }

    impl Registration for Fake {
        fn status(&self) -> Status {
            self.status
        }

        fn register(&self) -> Result<(), String> {
            self.calls.borrow_mut().push("register");
            Ok(())
        }

        fn unregister(&self) -> Result<(), String> {
            self.calls.borrow_mut().push("unregister");
            Ok(())
        }
    }

    /// The app's agent, whose registration has `status`, and the calls the
    /// app makes on it.
    fn app_agent(status: Status) -> (Agent, Rc<RefCell<Vec<&'static str>>>) {
        let calls = Rc::new(RefCell::new(Vec::new()));
        let fake = Fake {
            status,
            calls: Rc::clone(&calls),
        };
        (Agent::registered(501, Box::new(fake)), calls)
    }

    #[test]
    fn a_loaded_agent_is_kickstarted_and_a_restart_kills_the_daemon_first() {
        let home = home(true);
        let (app, registrations) = app_agent(Status::Enabled);

        for agent in [&Agent::installed(501, home.path()), &app] {
            for (act, kickstart) in [
                (Agent::start as Act, "kickstart"),
                (Agent::restart, "kickstart -k"),
            ] {
                let (outcome, calls) = asked(agent, true, act);

                outcome.unwrap();
                assert_eq!(
                    calls,
                    [format!("print {SERVICE}"), format!("{kickstart} {SERVICE}")]
                );
            }
        }
        assert_eq!(*registrations.borrow(), NONE);
    }

    #[test]
    fn an_agent_that_isnt_loaded_is_loaded_from_its_plist() {
        let home = home(true);
        let plist = home
            .path()
            .join("Library/LaunchAgents/dev.soldunov.concierge.daemon.plist");

        for act in [Agent::start as Act, Agent::restart] {
            let (outcome, calls) = asked(&Agent::installed(501, home.path()), false, act);

            outcome.unwrap();
            assert_eq!(
                calls,
                [
                    format!("print {SERVICE}"),
                    format!("bootstrap gui/501 {}", plist.display())
                ]
            );
        }
    }

    #[test]
    fn an_agent_that_isnt_installed_says_which_file_is_missing() {
        let home = home(false);

        let (outcome, calls) = asked(&Agent::installed(501, home.path()), false, Agent::start);

        let said = outcome.unwrap_err();
        assert!(
            said.starts_with("its launchd agent isn't installed"),
            "{said}"
        );
        assert!(
            said.contains("dev.soldunov.concierge.daemon.plist"),
            "{said}"
        );
        assert_eq!(calls, [format!("print {SERVICE}")]);
    }

    #[test]
    fn the_apps_agent_is_registered_when_launchd_hasnt_loaded_it() {
        for (status, registrations) in [
            (Status::NotRegistered, &["register"][..]),
            (Status::Enabled, &["unregister", "register"][..]),
        ] {
            for act in [Agent::start as Act, Agent::restart] {
                let (agent, calls) = app_agent(status);

                let (outcome, launchctl) = asked(&agent, false, act);

                outcome.unwrap();
                assert_eq!(launchctl, [format!("print {SERVICE}")], "{status:?}");
                assert_eq!(*calls.borrow(), registrations, "{status:?}");
            }
        }
    }

    #[test]
    fn an_agent_the_user_turned_off_stays_off_and_says_where_to_turn_it_on() {
        let (agent, calls) = app_agent(Status::RequiresApproval);

        let (outcome, _) = asked(&agent, false, Agent::start);

        let said = outcome.unwrap_err();
        assert!(said.contains("Login Items"), "{said}");
        assert_eq!(*calls.borrow(), NONE);
    }

    #[test]
    fn an_app_without_the_agent_says_so() {
        let (agent, calls) = app_agent(Status::NotFound);

        let (outcome, _) = asked(&agent, false, Agent::start);

        assert_eq!(
            outcome.unwrap_err(),
            "the app doesn't carry the daemon's launchd agent"
        );
        assert_eq!(*calls.borrow(), NONE);
    }
}
