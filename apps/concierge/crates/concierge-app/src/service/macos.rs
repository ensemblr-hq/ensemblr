//! The daemon's launchd agent, `dev.ensemblr.concierge.daemon`, in the
//! user's GUI domain. The Mac app carries it and registers it with
//! `SMAppService` (ADR 0067), by `ensemblr-desktop`'s rules. The binary
//! `just app` builds loads the development one `just daemon-start` installs
//! in `~/Library/LaunchAgents` from
//! `apps/concierge/crates/concierge-daemon/launchd/`.
//!
//! It builds on Linux too, for its tests.

use std::path::{Path, PathBuf};

use ensemblr_desktop::launchd::{self, Launchctl};

use crate::app_service::{DAEMON_AGENT, agent_error};

/// The agent's label.
const LABEL: &str = "dev.ensemblr.concierge.daemon";

/// The daemon's program, beside the app's inside its bundle.
#[cfg(target_os = "macos")]
const DAEMON_PROGRAM: &str = "concierge-daemon";

/// The daemon's agent for one user.
#[derive(Debug)]
pub(super) enum Agent {
    /// The development agent, loaded into `domain` (`gui/<uid>`) from the
    /// plist `just daemon-start` wrote.
    Installed { domain: String, plist: PathBuf },
    /// The one the app carries, which `SMAppService` registers.
    Bundled(launchd::Agent),
}

impl Agent {
    /// The agent of the user this app runs as: the app's own when it runs
    /// from its bundle, the development one otherwise.
    ///
    /// # Errors
    ///
    /// When the app's own path or the home folder can't be told.
    #[cfg(target_os = "macos")]
    pub(super) fn of_user() -> Result<Self, String> {
        let executable = std::env::current_exe().map_err(|error| error.to_string())?;
        let daemon = executable.with_file_name(DAEMON_PROGRAM);
        if let Some(agent) = launchd::Agent::for_main_bundle(crate::app::APP_ID, &daemon) {
            return Ok(Self::Bundled(agent));
        }
        let home = dirs::home_dir().ok_or_else(|| "there is no home folder".to_owned())?;
        Ok(Self::installed(rustix::process::getuid().as_raw(), &home))
    }

    /// The development agent of user `uid`, installed in
    /// `Library/LaunchAgents` in `home`.
    fn installed(uid: u32, home: &Path) -> Self {
        Self::Installed {
            domain: format!("gui/{uid}"),
            plist: home.join("Library/LaunchAgents").join(DAEMON_AGENT),
        }
    }

    /// Starts the daemon unless it runs already, asking `launchctl`, and
    /// loads the agent first when it isn't loaded, or is loaded for another
    /// copy of the app.
    ///
    /// # Errors
    ///
    /// Why the agent didn't start, in words for the user.
    pub(super) fn start(&self, launchctl: Launchctl<'_>) -> Result<(), String> {
        match self {
            Self::Installed { domain, plist } => {
                bring_up_installed(domain, plist, &["kickstart"], launchctl)
            }
            Self::Bundled(agent) => agent.start_with(launchctl).map_err(agent_error),
        }
    }

    /// [`Agent::start`], but stops a daemon that runs and starts it again, with
    /// `launchctl` running the commands.
    ///
    /// # Errors
    ///
    /// Why the agent didn't start, in words for the user.
    pub(super) fn restart(&self, launchctl: Launchctl<'_>) -> Result<(), String> {
        match self {
            Self::Installed { domain, plist } => {
                bring_up_installed(domain, plist, &["kickstart", "-k"], launchctl)
            }
            Self::Bundled(agent) => agent.restart_with(launchctl).map_err(agent_error),
        }
    }
}

/// Runs `kickstart` on the development agent in `domain` when `launchctl`
/// has it loaded, and bootstraps it from `plist` otherwise, whose
/// `RunAtLoad` starts the daemon.
///
/// # Errors
///
/// What `launchctl` said, or that `plist` is missing or not UTF-8.
fn bring_up_installed(
    domain: &str,
    plist: &Path,
    kickstart: &[&str],
    launchctl: Launchctl<'_>,
) -> Result<(), String> {
    let service = format!("{domain}/{LABEL}");
    if launchctl(&["print", &service]).is_ok() {
        return launchctl(&[kickstart, &[service.as_str()]].concat()).map(drop);
    }
    if !plist.is_file() {
        return Err(format!(
            "its launchd agent isn't installed: there is no {}",
            plist.display()
        ));
    }
    let plist = plist
        .to_str()
        .ok_or_else(|| format!("{} isn't a UTF-8 path", plist.display()))?;
    launchctl(&["bootstrap", domain, plist]).map(drop)
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;
    use std::fs;
    use std::rc::Rc;

    use ensemblr_desktop::launchd::{self, Identity, Launchctl, Refusal};
    use tempfile::TempDir;

    use super::Agent;
    use crate::app_service::{Registration, Status};

    const SERVICE: &str = "gui/501/dev.ensemblr.concierge.daemon";

    /// The daemon of the copy of the app under test.
    const PROGRAM: &str = "/Applications/Concierge.app/Contents/MacOS/concierge-daemon";

    /// The daemon of a copy of the app that has since moved.
    const STALE: &str = "/private/tmp/Concierge.app/Contents/MacOS/concierge-daemon";

    /// No calls at all.
    const NONE: [&str; 0] = [];

    /// Starting or restarting the agent.
    type Act = fn(&Agent, Launchctl<'_>) -> Result<(), String>;

    /// A home folder, with the agent's plist in it when `installed`.
    fn home(installed: bool) -> TempDir {
        let home = tempfile::tempdir().unwrap();
        let agents = home.path().join("Library/LaunchAgents");
        fs::create_dir_all(&agents).unwrap();
        if installed {
            fs::write(
                agents.join("dev.ensemblr.concierge.daemon.plist"),
                "<plist/>",
            )
            .unwrap();
        }
        home
    }

    /// Runs `act` on `agent` with a `launchctl` that says the agent is
    /// loaded for the daemon at `loaded`, or not loaded, and answers the
    /// outcome and what `launchctl` was asked.
    fn asked(
        agent: &Agent,
        loaded: Option<&str>,
        act: impl FnOnce(&Agent, Launchctl<'_>) -> Result<(), String>,
    ) -> (Result<(), String>, Vec<String>) {
        let mut calls = Vec::new();
        let outcome = act(agent, &mut |arguments| {
            calls.push(arguments.join(" "));
            match (arguments[0], loaded) {
                ("print", None) => {
                    Err("Could not find service in domain for user gui: 501".to_owned())
                }
                ("print", Some(program)) => Ok(format!("\"Executable\" => \"{program}\"")),
                _ => Ok(String::new()),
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
        /// The status this fake was made with.
        fn status(&self) -> Status {
            self.status
        }

        /// Records a registration and succeeds.
        fn register(&self) -> Result<(), Refusal> {
            self.calls.borrow_mut().push("register");
            Ok(())
        }

        /// Records an unregistration and succeeds.
        fn unregister(&self) -> Result<(), Refusal> {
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
        let agent = launchd::Agent::new(
            501,
            Identity::new(crate::app::APP_ID),
            PROGRAM.to_owned(),
            Box::new(fake),
        );
        (Agent::Bundled(agent), calls)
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
                let (outcome, calls) = asked(agent, Some(PROGRAM), act);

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
    fn an_agent_loaded_for_another_copy_of_the_app_is_not_kickstarted() {
        let (agent, registrations) = app_agent(Status::Enabled);

        let (outcome, calls) = asked(&agent, Some(STALE), Agent::start);

        outcome.unwrap();
        assert_eq!(calls[1], format!("bootout {SERVICE}"));
        assert_eq!(*registrations.borrow(), ["unregister", "register"]);
    }

    #[test]
    fn an_agent_that_isnt_loaded_is_loaded_from_its_plist() {
        let home = home(true);
        let plist = home
            .path()
            .join("Library/LaunchAgents/dev.ensemblr.concierge.daemon.plist");

        for act in [Agent::start as Act, Agent::restart] {
            let (outcome, calls) = asked(&Agent::installed(501, home.path()), None, act);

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

        let (outcome, calls) = asked(&Agent::installed(501, home.path()), None, Agent::start);

        let said = outcome.unwrap_err();
        assert!(
            said.starts_with("its launchd agent isn't installed"),
            "{said}"
        );
        assert!(
            said.contains("dev.ensemblr.concierge.daemon.plist"),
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

                let (outcome, launchctl) = asked(&agent, None, act);

                outcome.unwrap();
                assert_eq!(launchctl, [format!("print {SERVICE}")], "{status:?}");
                assert_eq!(*calls.borrow(), registrations, "{status:?}");
            }
        }
    }

    #[test]
    fn an_agent_the_user_turned_off_stays_off_and_says_where_to_turn_it_on() {
        let (agent, calls) = app_agent(Status::RequiresApproval);

        let (outcome, _) = asked(&agent, None, Agent::start);

        let said = outcome.unwrap_err();
        assert!(said.contains("Login Items"), "{said}");
        assert_eq!(*calls.borrow(), NONE);
    }

    #[test]
    fn an_app_without_the_agent_says_so() {
        let (agent, calls) = app_agent(Status::NotFound);

        let (outcome, _) = asked(&agent, None, Agent::start);

        assert_eq!(
            outcome.unwrap_err(),
            "this copy of Concierge is missing a part; reinstall it"
        );
        assert_eq!(*calls.borrow(), NONE);
    }
}
