//! The daemon's launchd agent, `dev.soldunov.concierge.daemon`, in the
//! user's GUI domain. `just daemon-start` installs a development one in
//! `~/Library/LaunchAgents` from `crates/concierge-daemon/launchd/`; the
//! signed app registers its own in phase 16.
//!
//! It builds on Linux too, for its tests.

use std::path::{Path, PathBuf};

/// The agent's label.
const LABEL: &str = "dev.soldunov.concierge.daemon";

/// Runs `launchctl` with the given arguments.
pub(super) type Launchctl<'a> = &'a mut dyn FnMut(&[&str]) -> Result<(), String>;

/// The daemon's agent for one user.
#[derive(Debug)]
pub(super) struct Agent {
    /// The launchd domain it runs in: `gui/<uid>`.
    domain: String,
    /// Where launchd loads it from when it isn't loaded.
    plist: PathBuf,
}

impl Agent {
    /// The agent of the user this app runs as.
    #[cfg(target_os = "macos")]
    pub(super) fn of_user() -> Result<Self, String> {
        let home = dirs::home_dir().ok_or_else(|| "there is no home folder".to_owned())?;
        Ok(Self::new(rustix::process::getuid().as_raw(), &home))
    }

    fn new(uid: u32, home: &Path) -> Self {
        Self {
            domain: format!("gui/{uid}"),
            plist: home
                .join("Library/LaunchAgents")
                .join(format!("{LABEL}.plist")),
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

    /// Loads the agent from its plist, whose `RunAtLoad` starts the daemon.
    fn load(&self, launchctl: Launchctl<'_>) -> Result<(), String> {
        if !self.plist.is_file() {
            return Err(format!(
                "its launchd agent isn't installed: there is no {}",
                self.plist.display()
            ));
        }
        let plist = self
            .plist
            .to_str()
            .ok_or_else(|| format!("{} isn't a UTF-8 path", self.plist.display()))?;
        launchctl(&["bootstrap", &self.domain, plist])
    }
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::Path;

    use tempfile::TempDir;

    use super::Agent;

    const SERVICE: &str = "gui/501/dev.soldunov.concierge.daemon";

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
        home: &Path,
        loaded: bool,
        act: impl FnOnce(&Agent, super::Launchctl<'_>) -> Result<(), String>,
    ) -> (Result<(), String>, Vec<String>) {
        let agent = Agent::new(501, home);
        let mut calls = Vec::new();
        let outcome = act(&agent, &mut |arguments| {
            calls.push(arguments.join(" "));
            if arguments[0] == "print" && !loaded {
                Err("Could not find service in domain for user gui: 501".to_owned())
            } else {
                Ok(())
            }
        });
        (outcome, calls)
    }

    #[test]
    fn a_loaded_agent_is_kickstarted_and_a_restart_kills_the_daemon_first() {
        let home = home(true);

        for (act, kickstart) in [
            (Agent::start as Act, "kickstart"),
            (Agent::restart, "kickstart -k"),
        ] {
            let (outcome, calls) = asked(home.path(), true, act);

            outcome.unwrap();
            assert_eq!(
                calls,
                [format!("print {SERVICE}"), format!("{kickstart} {SERVICE}")]
            );
        }
    }

    #[test]
    fn an_agent_that_isnt_loaded_is_loaded_from_its_plist() {
        let home = home(true);
        let plist = home
            .path()
            .join("Library/LaunchAgents/dev.soldunov.concierge.daemon.plist");

        for act in [Agent::start as Act, Agent::restart] {
            let (outcome, calls) = asked(home.path(), false, act);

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

        let (outcome, calls) = asked(home.path(), false, Agent::start);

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
}
