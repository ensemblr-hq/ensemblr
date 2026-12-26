//! What both apps say when a sign-in to Claude Code failed.

use ensemblr_base::ClaudeSignInFailure;

use crate::words::{tr, tr_with};

/// Returns what to show of a failed sign-in: `why` in the user's language when
/// the daemon says it as data, else its own `message`.
#[must_use]
pub fn said(message: &str, why: Option<&ClaudeSignInFailure>) -> String {
    why.map_or_else(|| message.to_owned(), failure)
}

/// Returns why the sign-in failed, `failure`, in the user's language. What a
/// program or the system said stays as it was.
fn failure(failure: &ClaudeSignInFailure) -> String {
    match failure {
        ClaudeSignInFailure::NotStarted { detail } => tr_with(
            "ui-claude-sign-in-not-started",
            &[("detail", detail.clone().into())],
        ),
        ClaudeSignInFailure::Ended { code, said } => ended(*code, said),
        ClaudeSignInFailure::TimedOut { minutes } => tr_with(
            "ui-claude-sign-in-timed-out",
            &[("minutes", (*minutes).into())],
        ),
        ClaudeSignInFailure::LostTrack { detail } => tr_with(
            "ui-claude-sign-in-lost-track",
            &[("detail", detail.clone().into())],
        ),
    }
}

/// Returns the sentence for a sign-in that ended with exit `code`, or was
/// stopped, having `said` something last or nothing.
fn ended(code: Option<i32>, said: &str) -> String {
    let code = code.map(|code| code.to_string());
    match (code, said.is_empty()) {
        (Some(code), false) => tr_with(
            "ui-claude-sign-in-exited-saying",
            &[("code", code.into()), ("said", said.to_owned().into())],
        ),
        (Some(code), true) => tr_with("ui-claude-sign-in-exited", &[("code", code.into())]),
        (None, false) => tr_with(
            "ui-claude-sign-in-stopped-saying",
            &[("said", said.to_owned().into())],
        ),
        (None, true) => tr("ui-claude-sign-in-stopped").to_owned(),
    }
}

#[cfg(test)]
mod tests {
    use ensemblr_base::ClaudeSignInFailure;

    use super::{failure, said};

    #[test]
    fn every_failure_reads_in_english_as_the_cli_says_it() {
        let detail = || "no such file".to_owned();
        for why in [
            ClaudeSignInFailure::NotStarted { detail: detail() },
            ClaudeSignInFailure::Ended {
                code: Some(1),
                said: "OAuth error".to_owned(),
            },
            ClaudeSignInFailure::Ended {
                code: Some(1),
                said: String::new(),
            },
            ClaudeSignInFailure::Ended {
                code: None,
                said: "OAuth error".to_owned(),
            },
            ClaudeSignInFailure::Ended {
                code: None,
                said: String::new(),
            },
            ClaudeSignInFailure::TimedOut { minutes: 15 },
            ClaudeSignInFailure::LostTrack { detail: detail() },
        ] {
            assert_eq!(failure(&why), why.to_string());
            assert_eq!(said("as the daemon says", Some(&why)), why.to_string());
        }
        assert_eq!(said("codex login failed", None), "codex login failed");
    }
}
