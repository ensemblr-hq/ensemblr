//! The declaration of one `[automations.<name>]` block (ADR 0250, 0275).

use std::fmt::Write as _;

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use super::interval::Span;
use super::pickup::PickupLimit;
use crate::diagnostics::DiagnosticCode;

/// What the bytes hashed for a pickup start with, hashed on their own, so no
/// `command` string can produce them but by a hash collision.
const PICKUP_DOMAIN: &[u8] = b"ensemblr pickup";

/// One `[automations.<name>]` block: something the daemon does every `every`,
/// once the user has turned it on for an Environment.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Automation {
    /// How often it runs; at least a minute.
    pub every: Span,
    /// What it does when it runs.
    pub action: Action,
}

/// What an automation does when it falls due.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Action {
    /// Run a shell command.
    Command {
        /// The shell command it runs.
        command: String,
        /// How long a run may last before it is stopped.
        timeout: Span,
    },
    /// Issue pickup: start a Session for each ready issue.
    Pickup {
        /// The ready marker: a status on Linear and Kaneo, a label on a
        /// forge.
        issues: String,
        /// What the Session is told, before the issue's page.
        prompt: String,
        /// The most Sessions of the Project at work at once.
        max_active: PickupLimit,
    },
}

/// What the user is shown of an automation, and approves by turning it on.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Shown {
    /// A command automation's command.
    Command {
        /// The shell command.
        command: String,
    },
    /// A pickup's ready marker and prompt.
    Pickup {
        /// The ready marker.
        issues: String,
        /// The prompt.
        prompt: String,
    },
}

impl Action {
    /// What the user is shown of this action.
    #[must_use]
    pub fn shown(&self) -> Shown {
        match self {
            Self::Command { command, .. } => Shown::Command {
                command: command.clone(),
            },
            Self::Pickup { issues, prompt, .. } => Shown::Pickup {
                issues: issues.clone(),
                prompt: prompt.clone(),
            },
        }
    }
}

impl Shown {
    /// The fingerprint an approval records: the plain SHA-256 of a command,
    /// as it always was, or a hash of a pickup's marker and prompt, each
    /// hashed apart so text can't move between them unseen.
    #[must_use]
    pub fn fingerprint(&self) -> [u8; 32] {
        match self {
            Self::Command { command } => command_fingerprint(command),
            Self::Pickup { issues, prompt } => Sha256::new()
                .chain_update(Sha256::digest(PICKUP_DOMAIN))
                .chain_update(Sha256::digest(issues.as_bytes()))
                .chain_update(Sha256::digest(prompt.as_bytes()))
                .finalize()
                .into(),
        }
    }
}

impl Automation {
    /// The fingerprint of what this automation shows the user.
    #[must_use]
    pub fn fingerprint(&self) -> [u8; 32] {
        self.action.shown().fingerprint()
    }
}

/// The SHA-256 of `command`'s bytes. A turned-on automation whose command
/// changes no longer matches the fingerprint the user approved, so it is
/// turned off.
#[must_use]
pub fn command_fingerprint(command: &str) -> [u8; 32] {
    Sha256::digest(command.as_bytes()).into()
}

/// The ready marker `text` spells, trimmed. The parser and the form that
/// writes the file both call it.
///
/// # Errors
///
/// [`DiagnosticCode::EmptyValue`] when nothing is left of `text`.
pub fn ready_marker(text: &str) -> Result<String, DiagnosticCode> {
    filled(text)
}

/// The prompt `text` spells, trimmed. The parser and the form that writes the
/// file both call it.
///
/// # Errors
///
/// [`DiagnosticCode::EmptyValue`] when nothing is left of `text`, and
/// [`DiagnosticCode::InvalidValue`] for a goal command, which only the user
/// may send.
pub fn prompt(text: &str) -> Result<String, DiagnosticCode> {
    let prompt = filled(text)?;
    if goal_args(&prompt).is_some() {
        return Err(DiagnosticCode::InvalidValue);
    }
    Ok(prompt)
}

/// What follows `/goal` when `text` is a goal command: the exact slash word,
/// alone or before white space.
#[must_use]
pub fn goal_args(text: &str) -> Option<&str> {
    let args = text.strip_prefix("/goal")?;
    (args.is_empty() || args.starts_with(char::is_whitespace)).then(|| args.trim())
}

/// `text` trimmed, or [`DiagnosticCode::EmptyValue`] when that leaves nothing.
fn filled(text: &str) -> Result<String, DiagnosticCode> {
    Some(text.trim())
        .filter(|trimmed| !trimmed.is_empty())
        .map(str::to_owned)
        .ok_or(DiagnosticCode::EmptyValue)
}

/// `fingerprint` as 64 lowercase hex digits.
#[must_use]
pub fn fingerprint_hex(fingerprint: [u8; 32]) -> String {
    fingerprint
        .iter()
        .fold(String::with_capacity(64), |mut hex, byte| {
            let _ = write!(hex, "{byte:02x}");
            hex
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    const ECHO_HI: &str = "56a79f3b115448072387c2480044bfa2cf8f90e4f5fddd8c943b4e051b81f80b";

    /// A command [`Automation`] from `every`, `command` and `timeout` as text;
    /// panics on a span that does not parse.
    fn automation(every: &str, command: &str, timeout: &str) -> Automation {
        Automation {
            every: Span::parse(every).unwrap(),
            action: Action::Command {
                command: command.to_owned(),
                timeout: Span::parse(timeout).unwrap(),
            },
        }
    }

    /// A pickup's [`Shown`] of `issues` and `prompt`.
    fn pickup(issues: &str, prompt: &str) -> Shown {
        Shown::Pickup {
            issues: issues.to_owned(),
            prompt: prompt.to_owned(),
        }
    }

    #[test]
    fn the_fingerprint_is_the_plain_sha256_of_the_command() {
        assert_eq!(fingerprint_hex(command_fingerprint("echo hi")), ECHO_HI);
    }

    #[test]
    fn every_and_timeout_do_not_change_the_fingerprint() {
        let one = automation("15m", "echo hi", "10m");
        let other = automation("2h", "echo hi", "30s");
        assert_eq!(one.fingerprint(), other.fingerprint());
        assert_eq!(one.fingerprint(), command_fingerprint("echo hi"));
    }

    #[test]
    fn a_pickups_fingerprint_follows_its_marker_and_prompt_only() {
        let action = |issues: &str, prompt: &str, limit| Action::Pickup {
            issues: issues.to_owned(),
            prompt: prompt.to_owned(),
            max_active: PickupLimit::new(limit).unwrap(),
        };
        let print = |action: Action| action.shown().fingerprint();

        assert_eq!(
            print(action("Ready", "go", 1)),
            print(action("Ready", "go", 9))
        );
        assert_ne!(
            print(action("Ready", "go", 1)),
            print(action("Ready2", "go", 1))
        );
        assert_ne!(
            print(action("Ready", "go", 1)),
            print(action("Ready", "stop", 1))
        );
    }

    #[test]
    fn text_cannot_move_between_the_marker_and_the_prompt() {
        assert_ne!(
            pickup("ab", "c").fingerprint(),
            pickup("a", "bc").fingerprint()
        );
        assert_ne!(
            pickup("a", "").fingerprint(),
            Shown::Command {
                command: "a".to_owned()
            }
            .fingerprint()
        );
    }

    #[test]
    fn a_marker_and_a_prompt_are_trimmed_and_never_blank() {
        assert_eq!(ready_marker("  Ready \n").unwrap(), "Ready");
        assert_eq!(prompt("/go\n").unwrap(), "/go");
        assert_eq!(ready_marker(" "), Err(DiagnosticCode::EmptyValue));
        assert_eq!(prompt(""), Err(DiagnosticCode::EmptyValue));
    }
}
