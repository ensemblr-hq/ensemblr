//! `concierge daemon`: asking the running daemon to restart (ADR 0025).

use clap::Subcommand;
use concierge_client::Client;

use crate::CliError;

/// What to ask of the daemon.
#[derive(Debug, Subcommand)]
pub(crate) enum DaemonCommand {
    /// Restart the daemon so an upgraded binary replaces it. It waits until
    /// no Task is working or waiting for an answer, then exits and its
    /// service manager starts it again.
    Restart {
        /// Restart at once. Turns in progress end as interrupted, and each
        /// Task continues with its next message.
        #[arg(long, conflicts_with = "cancel")]
        now: bool,
        /// Withdraw a restart that is still waiting for Tasks to finish.
        #[arg(long)]
        cancel: bool,
    },
}

/// Carries out a `daemon` command and says what will happen.
pub(crate) async fn daemon(client: &Client, command: DaemonCommand) -> Result<(), CliError> {
    let DaemonCommand::Restart { now, cancel } = command;
    if cancel {
        client.cancel_daemon_restart().await?;
        eprintln!("The daemon won't restart for now.");
        return Ok(());
    }
    let version = client.daemon_version().await?;
    let waiting = client.restart_daemon(now).await?;
    eprintln!("{}", restarting(&version, now, waiting));
    Ok(())
}

/// What the daemon's answer to a restart request means.
fn restarting(version: &str, now: bool, waiting: u32) -> String {
    match (now, waiting) {
        (true, _) => format!(
            "Restarting the daemon ({version}). Turns in progress end as interrupted; \
             each Task continues with its next message."
        ),
        (false, 0) => format!("Restarting the daemon ({version}); no Task is working."),
        (false, 1) => {
            format!("The daemon ({version}) restarts once the Task that is working finishes.")
        }
        (false, tasks) => format!(
            "The daemon ({version}) restarts once the {tasks} Tasks that are working finish."
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::restarting;

    #[test]
    fn a_restart_that_waits_says_for_how_many_tasks() {
        assert!(restarting("0.1.0", false, 3).contains("3 Tasks"));
        assert!(restarting("0.1.0", false, 1).contains("the Task that is working"));
        assert!(restarting("0.1.0", false, 0).contains("no Task is working"));
    }

    #[test]
    fn a_restart_now_says_turns_are_interrupted() {
        assert!(restarting("0.1.0", true, 0).contains("interrupted"));
    }
}
