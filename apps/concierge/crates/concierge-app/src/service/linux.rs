//! The daemon's systemd user unit, which every way of installing Concierge
//! on Linux sets up: `just daemon-start`, the Nix package, the home-manager
//! module and the AppImage (`apps/concierge/crates/concierge-daemon/systemd/`).

/// The unit that runs the daemon.
const UNIT: &str = "concierge-daemon.service";

/// Runs `systemctl` with the given arguments.
pub(super) type Systemctl<'a> = &'a mut dyn FnMut(&[&str]) -> Result<(), String>;

/// Starts the unit. A unit that runs already is left alone.
pub(super) fn start(systemctl: Systemctl<'_>) -> Result<(), String> {
    systemctl(&["--user", "start", UNIT])
}

/// Restarts the unit, which stops the daemon first if it runs.
pub(super) fn restart(systemctl: Systemctl<'_>) -> Result<(), String> {
    systemctl(&["--user", "restart", UNIT])
}

#[cfg(test)]
mod tests {
    use super::{restart, start};

    fn calls(act: impl FnOnce(super::Systemctl<'_>) -> Result<(), String>) -> Vec<String> {
        let mut calls = Vec::new();
        act(&mut |arguments| {
            calls.push(arguments.join(" "));
            Ok(())
        })
        .unwrap();
        calls
    }

    #[test]
    fn starting_starts_the_user_unit() {
        assert_eq!(calls(start), ["--user start concierge-daemon.service"]);
    }

    #[test]
    fn restarting_restarts_the_user_unit() {
        assert_eq!(calls(restart), ["--user restart concierge-daemon.service"]);
    }

    #[test]
    fn what_systemctl_said_comes_back() {
        let said = start(&mut |_| Err("Unit concierge-daemon.service not found.".to_owned()));

        assert_eq!(
            said.unwrap_err(),
            "Unit concierge-daemon.service not found."
        );
    }
}
