//! What the CLI adds when the daemon turns it away because an agent started
//! it (ADR 0237): whose mark this process carries, read from its own
//! `ENSEMBLR_AGENT`, and how to get a shell without it. The daemon's refusal
//! speaks to the agent; this speaks to a user who opened a terminal inside
//! something an agent started, such as a tmux server or an editor.

use ensemblr_client::ClientError;

use crate::CliError;

/// The variable that carries the mark.
const VARIABLE: &str = "ENSEMBLR_AGENT";

/// The lines to print after `error`, when it is the daemon's refusal of a
/// process an agent started.
///
/// # Arguments
///
/// * `error` - What the command failed with.
///
/// # Returns
///
/// The hint, or `None` for any other error.
pub(crate) fn hint(error: &CliError) -> Option<String> {
    matches!(error, CliError::Client(ClientError::AgentProcess))
        .then(|| describe(std::env::var(VARIABLE).ok().as_deref()))
}

/// The hint for a process whose mark reads `mark`.
///
/// # Arguments
///
/// * `mark` - The value of `ENSEMBLR_AGENT` in this process, if it has one.
///
/// # Returns
///
/// Who started the process, as far as the mark says, and that a terminal
/// outside it is clean.
///
/// It names no way to shed the mark: an agent reads this same stderr, and
/// the refusal is there to send it to its control tools.
fn describe(mark: Option<&str>) -> String {
    let who = mark.and_then(|mark| mark.split('@').next()).unwrap_or("");
    let started_by = if let Some(session) = who.strip_prefix("session:") {
        format!("Ensemblr Session {session}")
    } else if let Some(workspace) = who.strip_prefix("workspace:") {
        format!("an agent in a shell of Ensemblr Workspace {workspace}")
    } else if who == "concierge" {
        "the Concierge, through Ensemblr".to_owned()
    } else {
        "an Ensemblr agent".to_owned()
    };
    format!(
        "ensemblr: this process was started by {started_by}, or by something it started \
         (a tmux server, an editor), and carries its {VARIABLE} mark.\n\
         ensemblr: to use the CLI yourself, open a terminal outside it."
    )
}

#[cfg(test)]
mod tests {
    use super::describe;

    #[test]
    fn the_hint_names_the_session_whose_mark_the_process_carries() {
        let said = describe(Some("session:0192abcd@/run/user/1000/ensemblr/daemon.sock"));

        assert!(
            said.contains("started by Ensemblr Session 0192abcd,"),
            "{said}"
        );
        assert!(said.contains("open a terminal outside it"), "{said}");
        assert!(!said.contains("env -u"), "{said}");
    }

    #[test]
    fn a_workspace_shell_the_concierge_or_no_readable_mark_are_named_too() {
        assert!(describe(Some("workspace:w1@/s")).contains("Ensemblr Workspace w1"));
        assert!(describe(Some("concierge@/s")).contains("the Concierge"));
        assert!(describe(None).contains("started by an Ensemblr agent"));
    }
}
