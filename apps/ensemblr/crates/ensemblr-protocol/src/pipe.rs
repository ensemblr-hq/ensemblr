//! The first line `ensemblr daemon pipe` writes (ADR 0193), before it
//! splices the daemon's socket to its stdin and stdout. The app reaches an
//! Environment on another Machine by running that command over `ssh`, and
//! this line tells it a wrong install from a protocol error: it is wire, read
//! before the handshake, so it lives in the protocol and the client
//! re-exports it.
//!
//! The login shell may print before it (a message of the day, a profile's
//! `echo`), so the app discards bytes until it sees the banner, for at most
//! [`BANNER_SEARCH_MAX`] of them.

use ensemblr_core::product::Channel;
use serde::{Deserialize, Serialize};

/// What the line starts with when a daemon is there.
pub const PIPE_BANNER: &str = "ENSEMBLR-PIPE";

/// What the line starts with when none could be made to answer.
pub const PIPE_FAILED: &str = "ENSEMBLR-PIPE-FAILED";

/// The banner's own version, raised only if the line's shape changes.
pub const PIPE_VERSION: u16 = 1;

/// The app reads at most this many bytes looking for the banner.
pub const BANNER_SEARCH_MAX: usize = 64 * 1024;

/// The line `ensemblr daemon pipe` writes: `ENSEMBLR-PIPE 1 <channel>` on
/// success, then the socket's bytes; `ENSEMBLR-PIPE-FAILED <json
/// PipeFailure>` and exit status 1 when no daemon could be made to answer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Banner {
    /// A daemon answers; the protocol follows.
    Ready {
        /// The banner's version, [`PIPE_VERSION`].
        version: u16,
        /// The Channel of the `ensemblr` that wrote it.
        channel: Channel,
    },
    /// None does.
    Failed(PipeFailure),
}

impl Banner {
    /// The line, without its newline.
    #[must_use]
    pub fn line(&self) -> String {
        match self {
            Self::Ready { version, channel } => format!("{PIPE_BANNER} {version} {channel}"),
            // A `PipeFailure` is strings and a list of strings: it always
            // writes.
            Self::Failed(failure) => format!(
                "{PIPE_FAILED} {}",
                serde_json::to_string(failure).unwrap_or_default()
            ),
        }
    }

    /// The banner in `line`, a trailing newline or carriage return allowed;
    /// `None` for anything else, including noise the login shell printed.
    #[must_use]
    pub fn parse(line: &str) -> Option<Self> {
        let line = line.trim_end_matches(['\n', '\r']);
        let (word, rest) = line.split_once(' ')?;
        match word {
            PIPE_BANNER => {
                let (version, channel) = rest.split_once(' ')?;
                let channel = match channel {
                    "release" => Channel::Release,
                    "dev" => Channel::Dev,
                    _ => return None,
                };
                Some(Self::Ready {
                    version: version.parse().ok()?,
                    channel,
                })
            }
            PIPE_FAILED => serde_json::from_str(rest).ok().map(Self::Failed),
            _ => None,
        }
    }
}

/// Why the other Machine's daemon isn't there: what the app's daemon-down
/// screen shows, read on that Machine.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, thiserror::Error)]
#[error("{message}")]
pub struct PipeFailure {
    /// `not_ready`, `daemon_failed`, `refused`, `places` or `spawn`.
    pub kind: String,
    /// The CLI's own error message.
    pub message: String,
    /// The daemon log's last lines on that Machine, redacted as the
    /// diagnostics bundle redacts them.
    pub log_tail: Vec<String>,
}

#[cfg(test)]
mod tests {
    use ensemblr_core::product::Channel;

    use super::{Banner, PipeFailure};

    #[test]
    fn the_ready_banner_is_one_line_of_three_words() {
        let ready = Banner::Ready {
            version: 1,
            channel: Channel::Dev,
        };

        assert_eq!(ready.line(), "ENSEMBLR-PIPE 1 dev");
        assert_eq!(Banner::parse("ENSEMBLR-PIPE 1 dev\n"), Some(ready));
        assert_eq!(
            Banner::parse("ENSEMBLR-PIPE 1 release\r\n"),
            Some(Banner::Ready {
                version: 1,
                channel: Channel::Release
            })
        );
    }

    #[test]
    fn a_failure_carries_what_the_other_machine_saw() {
        let failed = Banner::Failed(PipeFailure {
            kind: "daemon_failed".to_owned(),
            message: "the daemon stopped as it started".to_owned(),
            log_tail: vec!["error: no space left on device".to_owned()],
        });

        assert_eq!(Banner::parse(&failed.line()), Some(failed));
    }

    #[test]
    fn noise_and_other_channels_are_not_a_banner() {
        for line in [
            "",
            "Last login: Sat Nov 14 on ttys001",
            "ENSEMBLR-PIPE",
            "ENSEMBLR-PIPE x dev",
            "ENSEMBLR-PIPE 1 canary",
            "ENSEMBLR-PIPE-FAILED not json",
            "ENSEMBLR-PIPES 1 dev",
        ] {
            assert_eq!(Banner::parse(line), None, "{line:?}");
        }
    }
}
