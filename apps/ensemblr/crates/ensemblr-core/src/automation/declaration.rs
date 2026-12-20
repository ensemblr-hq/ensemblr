//! The declaration of one `[automations.<name>]` block (ADR 0250).

use std::fmt::Write as _;

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use super::interval::Span;

/// One `[automations.<name>]` block: a command the daemon runs every
/// `every`, once the user has turned it on for an Environment.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Automation {
    /// How often it runs; at least a minute.
    pub every: Span,
    /// The shell command it runs.
    pub command: String,
    /// How long a run may last before it is stopped.
    pub timeout: Span,
}

impl Automation {
    /// The fingerprint of this automation's command.
    #[must_use]
    pub fn fingerprint(&self) -> [u8; 32] {
        command_fingerprint(&self.command)
    }
}

/// The SHA-256 of `command`'s bytes. A turned-on automation whose command
/// changes no longer matches the fingerprint the user approved, so it is
/// turned off.
#[must_use]
pub fn command_fingerprint(command: &str) -> [u8; 32] {
    Sha256::digest(command.as_bytes()).into()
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

    /// An [`Automation`] from `every`, `command` and `timeout` as text; panics
    /// on a span that does not parse.
    fn automation(every: &str, command: &str, timeout: &str) -> Automation {
        Automation {
            every: Span::parse(every).unwrap(),
            command: command.to_owned(),
            timeout: Span::parse(timeout).unwrap(),
        }
    }

    #[test]
    fn the_fingerprint_is_the_plain_sha256_of_the_command() {
        assert_eq!(fingerprint_hex(command_fingerprint("echo hi")), ECHO_HI);
    }

    #[test]
    fn another_command_has_another_fingerprint() {
        assert_ne!(
            command_fingerprint("echo hi"),
            command_fingerprint("echo ho")
        );
    }

    #[test]
    fn every_and_timeout_do_not_change_the_fingerprint() {
        let one = automation("15m", "echo hi", "10m");
        let other = automation("2h", "echo hi", "30s");
        assert_eq!(one.fingerprint(), other.fingerprint());
        assert_eq!(one.fingerprint(), command_fingerprint("echo hi"));
    }
}
