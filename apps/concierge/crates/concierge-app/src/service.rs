//! The service manager that runs the daemon: its systemd user unit on
//! Linux and its launchd agent on macOS (ADR 0003). The app asks it to
//! start the daemon when nothing answers on the socket, and to restart a
//! daemon that can't be asked to restart itself when the user wants that
//! (ADR 0025, 0064).

#[cfg(any(target_os = "linux", test))]
mod linux;
#[cfg(any(target_os = "macos", test))]
mod macos;

use std::fmt;
use std::sync::Arc;

/// Asks the service manager for something, from a blocking thread: `Err`
/// carries what it said went wrong.
type Request = Arc<dyn Fn() -> Result<(), String> + Send + Sync>;

/// Starts and restarts the daemon through its service manager.
#[derive(Clone)]
pub(crate) struct Supervisor {
    start: Request,
    restart: Request,
}

impl Supervisor {
    /// This platform's service manager.
    pub(crate) fn system() -> Self {
        #[cfg(target_os = "linux")]
        let (start, restart): (Request, Request) = (
            Arc::new(|| {
                linux::start(&mut |arguments| service_command("systemctl", arguments).map(drop))
            }),
            Arc::new(|| {
                linux::restart(&mut |arguments| service_command("systemctl", arguments).map(drop))
            }),
        );
        #[cfg(target_os = "macos")]
        let (start, restart): (Request, Request) = (
            Arc::new(|| {
                macos::Agent::of_user()?
                    .start(&mut |arguments| service_command("launchctl", arguments))
            }),
            Arc::new(|| {
                macos::Agent::of_user()?
                    .restart(&mut |arguments| service_command("launchctl", arguments))
            }),
        );
        Self { start, restart }
    }

    /// A service manager that answers with `start` and `restart`.
    #[cfg(test)]
    pub(crate) fn fake(
        start: impl Fn() -> Result<(), String> + Send + Sync + 'static,
        restart: impl Fn() -> Result<(), String> + Send + Sync + 'static,
    ) -> Self {
        Self {
            start: Arc::new(start),
            restart: Arc::new(restart),
        }
    }

    /// Starts the daemon unless it runs already. It blocks until the
    /// service manager answers.
    pub(crate) fn start(&self) -> Result<(), String> {
        (self.start)()
    }

    /// Restarts the daemon, stopping the Tasks that work; each continues
    /// with its next message. It blocks until the service manager answers.
    pub(crate) fn restart(&self) -> Result<(), String> {
        (self.restart)()
    }
}

impl fmt::Debug for Supervisor {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("Supervisor")
    }
}

/// Runs `program` with `arguments` and answers what it printed: `Err` with
/// what it printed on stderr when it fails, or its exit status when it
/// printed nothing.
fn service_command(program: &str, arguments: &[&str]) -> Result<String, String> {
    ensemblr_desktop::service::output(program, arguments).map_err(|error| error.to_string())
}

#[cfg(test)]
mod tests {
    use super::service_command;

    #[test]
    fn a_failing_command_says_what_it_printed() {
        let said =
            service_command("sh", &["-c", "echo 'Unit not found.' >&2; exit 5"]).unwrap_err();

        assert_eq!(said, "Unit not found.");
    }

    #[test]
    fn a_silent_failure_gives_its_exit_status() {
        let said = service_command("sh", &["-c", "exit 3"]).unwrap_err();

        assert!(said.starts_with("sh failed:"), "{said}");
    }

    #[test]
    fn a_missing_program_says_it_didnt_run() {
        let said = service_command("concierge-no-such-program", &[]).unwrap_err();

        assert!(
            said.starts_with("concierge-no-such-program didn't run"),
            "{said}"
        );
    }
}
