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
        ClaudeSignInFailure::NotFound {
            program,
            directories,
        } => tr_with(
            "ui-claude-sign-in-not-found",
            &[
                ("program", program.clone().into()),
                ("directories", (*directories).into()),
            ],
        ),
        ClaudeSignInFailure::NotLaunched { program, detail } => tr_with(
            "ui-claude-sign-in-not-launched",
            &[
                ("program", program.clone().into()),
                ("detail", detail.clone().into()),
            ],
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
    use ensemblr_lang::Language;

    use super::{failure, said};

    /// A sign-in whose `claude` is in none of the `directories` searched.
    /// Returns that failure.
    fn not_found(directories: usize) -> ClaudeSignInFailure {
        ClaudeSignInFailure::NotFound {
            program: "claude".to_owned(),
            directories,
        }
    }

    /// Formats sign-in failures in the selected language while holding its serial guard.
    #[test]
    fn a_sign_in_that_never_started_is_said_in_the_users_language() {
        let _language = ensemblr_lang::serial();
        let not_launched = ClaudeSignInFailure::NotLaunched {
            program: "/opt/claude".to_owned(),
            detail: "No such file or directory (os error 2)".to_owned(),
        };
        ensemblr_lang::set(Language::German);
        let said = [failure(&not_found(12)), failure(&not_launched)];
        ensemblr_lang::set(Language::English);

        assert_eq!(
            said,
            [
                "claude wurde in 12 Verzeichnissen nicht gefunden.",
                "/opt/claude konnte nicht ausgeführt werden: No such file or directory (os error 2)",
            ]
        );
    }

    #[test]
    fn every_failure_reads_in_english_as_the_cli_says_it() {
        let detail = || "no such file".to_owned();
        for why in [
            not_found(1),
            not_found(12),
            ClaudeSignInFailure::NotLaunched {
                program: "/opt/claude".to_owned(),
                detail: detail(),
            },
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
