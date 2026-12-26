//! The declaration of one `[automations.<name>]` block (ADR 0250).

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

#[cfg(test)]
mod tests {
    use super::*;

    const ECHO_HI: [u8; 32] = [
        0x56, 0xa7, 0x9f, 0x3b, 0x11, 0x54, 0x48, 0x07, 0x23, 0x87, 0xc2, 0x48, 0x00, 0x44, 0xbf,
        0xa2, 0xcf, 0x8f, 0x90, 0xe4, 0xf5, 0xfd, 0xdd, 0x8c, 0x94, 0x3b, 0x4e, 0x05, 0x1b, 0x81,
        0xf8, 0x0b,
    ];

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
        assert_eq!(command_fingerprint("echo hi"), ECHO_HI);
    }

    #[test]
    fn every_and_timeout_do_not_change_the_fingerprint() {
        let one = automation("15m", "echo hi", "10m");
        let other = automation("2h", "echo hi", "30s");
        assert_eq!(one.fingerprint(), other.fingerprint());
        assert_eq!(one.fingerprint(), command_fingerprint("echo hi"));
    }
}
