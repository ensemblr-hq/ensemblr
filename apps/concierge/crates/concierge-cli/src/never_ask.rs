//! The confirmation Never ask needs before the CLI sets it (ADR 0084).

use std::io::{self, BufRead, IsTerminal, Write};

use concierge_core::ApprovalMode;

use crate::CliError;

/// What the user reads before Never ask is set.
pub(crate) const WARNING: &str = "Never ask lets Claude delete files for good without asking you first, and an Automation in it does that with nobody watching. The Access level still limits what the Task can reach.";

/// What the terminal asks.
const QUESTION: &str = "Use Never ask? [y/N] ";

/// What setting a mode needs before it goes ahead.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Confirmation {
    /// Nothing: the mode isn't Never ask, or `--yes` confirmed it.
    NotNeeded,
    /// Ask on the terminal.
    Ask,
    /// There's no terminal to ask on and no `--yes`.
    Refuse,
}

/// Whether setting `mode` needs the user's word, given `--yes` and whether
/// stdin is a terminal.
pub(crate) const fn confirmation(
    mode: Option<ApprovalMode>,
    yes: bool,
    terminal: bool,
) -> Confirmation {
    match (mode, yes, terminal) {
        (Some(ApprovalMode::NeverAsk), false, true) => Confirmation::Ask,
        (Some(ApprovalMode::NeverAsk), false, false) => Confirmation::Refuse,
        _ => Confirmation::NotNeeded,
    }
}

/// Whether `answer` is a yes. Anything else, an empty line included, is a no.
pub(crate) fn is_yes(answer: &str) -> bool {
    matches!(answer.trim().to_ascii_lowercase().as_str(), "y" | "yes")
}

/// Settles setting `mode`: returns `Ok(true)` to go ahead and `Ok(false)`
/// when the user declined, and an error when there's nobody to ask and no
/// `--yes`.
pub(crate) fn confirm(mode: Option<ApprovalMode>, yes: bool) -> Result<bool, CliError> {
    let stdin = io::stdin();
    match confirmation(mode, yes, stdin.is_terminal()) {
        Confirmation::NotNeeded => Ok(true),
        Confirmation::Refuse => Err(CliError::Usage(format!(
            "{WARNING}\nStdin isn't a terminal to ask on: pass --yes to confirm Never ask."
        ))),
        Confirmation::Ask => {
            eprint!("{WARNING}\n{QUESTION}");
            let _unflushed = io::stderr().flush();
            let mut line = String::new();
            stdin.lock().read_line(&mut line).map_err(CliError::Stdin)?;
            let go_ahead = is_yes(&line);
            if !go_ahead {
                eprintln!("Left as it was.");
            }
            Ok(go_ahead)
        }
    }
}

#[cfg(test)]
mod tests {
    use concierge_core::ApprovalMode;

    use clap::Parser;

    use super::{Confirmation, confirmation, is_yes};
    use crate::Arguments;

    fn parses(words: &[&str]) -> bool {
        Arguments::try_parse_from(std::iter::once("concierge").chain(words.iter().copied())).is_ok()
    }

    #[test]
    fn never_ask_is_a_flag_next_to_ask_and_auto_everywhere_a_mode_is_set() {
        assert!(parses(&["chat", "--never-ask", "hi"]));
        assert!(parses(&["chat", "--never-ask", "--yes", "hi"]));
        assert!(parses(&["mode", "0190f0e2", "never-ask", "--yes"]));
        assert!(parses(&["defaults", "set", "--never-ask"]));
        assert!(parses(&["automation", "edit", "x", "--never-ask", "--yes"]));
        assert!(parses(&[
            "automation",
            "create",
            "--name",
            "A",
            "--prompt",
            "B",
            "--terminal",
            "--never-ask",
        ]));
    }

    #[test]
    fn never_ask_conflicts_with_ask_and_auto() {
        for other in ["--ask", "--auto"] {
            assert!(
                !parses(&["chat", "--never-ask", other, "hi"]),
                "chat {other}"
            );
            assert!(
                !parses(&["defaults", "set", "--never-ask", other]),
                "defaults {other}"
            );
            assert!(
                !parses(&["automation", "edit", "x", "--never-ask", other]),
                "automation {other}"
            );
        }
    }

    #[test]
    fn yes_means_nothing_without_never_ask() {
        assert!(!parses(&["chat", "--yes", "hi"]));
        assert!(!parses(&["defaults", "set", "--yes"]));
    }

    #[test]
    fn never_ask_on_a_terminal_asks() {
        assert_eq!(
            confirmation(Some(ApprovalMode::NeverAsk), false, true),
            Confirmation::Ask
        );
    }

    #[test]
    fn never_ask_without_a_terminal_is_refused_unless_yes() {
        assert_eq!(
            confirmation(Some(ApprovalMode::NeverAsk), false, false),
            Confirmation::Refuse
        );
        assert_eq!(
            confirmation(Some(ApprovalMode::NeverAsk), true, false),
            Confirmation::NotNeeded
        );
    }

    #[test]
    fn yes_skips_the_question_on_a_terminal() {
        assert_eq!(
            confirmation(Some(ApprovalMode::NeverAsk), true, true),
            Confirmation::NotNeeded
        );
    }

    #[test]
    fn switching_away_from_never_ask_needs_no_confirmation() {
        for mode in [ApprovalMode::Ask, ApprovalMode::Auto] {
            for terminal in [true, false] {
                assert_eq!(
                    confirmation(Some(mode), false, terminal),
                    Confirmation::NotNeeded
                );
            }
        }
        assert_eq!(confirmation(None, false, false), Confirmation::NotNeeded);
    }

    #[test]
    fn only_y_and_yes_are_a_yes() {
        for yes in ["y", "Y", " yes\n", "YES"] {
            assert!(is_yes(yes), "{yes:?}");
        }
        for no in ["", "\n", "n", "no", "yep", "sure"] {
            assert!(!is_yes(no), "{no:?}");
        }
    }
}
