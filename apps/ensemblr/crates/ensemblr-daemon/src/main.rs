//! `ensemblr-daemon`: `--version`, or the daemon. It detaches into its own
//! session, logs to `places.log_file()` (or journald under systemd),
//! refuses Ensemblr 0.2's and Concierge's places, registers its signals
//! before it listens, and shuts down on SIGTERM, SIGINT or a client's
//! `Stop` (phase 4, Builder B).

use std::process::ExitCode;

fn main() -> ExitCode {
    ExitCode::FAILURE
}
