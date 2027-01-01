//! Harness failure details and the codes carried by the timeline and protocol.

use ensemblr_base::failure::{bounded, without_controls};
use serde::{Deserialize, Serialize};

use crate::terminal::Redactor;

pub use ensemblr_base::failure::{CancelledBy, DETAIL_MAX, Limit};

/// The bounded text that accompanies a failure or notice.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FailureDetail {
    /// Where the text came from.
    pub source: DetailSource,
    /// The text after removing control sequences.
    pub text: String,
    /// The HTTP status reported by the Harness, when available.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub http_status: Option<u16>,
    /// The text exceeded the byte limit.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub cut: bool,
}

impl FailureDetail {
    /// Trims the text from `source`, strips control sequences and caps it at
    /// `DETAIL_MAX` bytes on a character boundary. Returns no detail when
    /// nothing is left, and otherwise includes the supplied HTTP status.
    #[must_use]
    pub fn new(source: DetailSource, text: &str, http_status: Option<u16>) -> Option<Self> {
        Self::bounded(source, &without_controls(text), http_status, false)
    }

    /// Strips controls and masks known values from `redactor` in the full
    /// `text`, then keeps a bounded detail with its `source` and `http_status`.
    /// Stderr keeps its tail. A known HTTP status survives empty text.
    #[must_use]
    pub fn redacted(
        source: DetailSource,
        text: &str,
        http_status: Option<u16>,
        redactor: &Redactor,
    ) -> Option<Self> {
        let plain = without_controls(text);
        let mut masked = Vec::with_capacity(plain.len());
        redactor.clone().finish(plain.as_bytes(), &mut masked);
        let masked = String::from_utf8_lossy(&masked);
        Self::bounded(source, &masked, http_status, source == DetailSource::Stderr).or_else(|| {
            http_status.map(|_| Self {
                source,
                text: String::new(),
                http_status,
                cut: false,
            })
        })
    }

    /// Caps trimmed `text` from `source` at a character boundary, keeping
    /// its tail when `keep_tail` is set and preserving `http_status`.
    fn bounded(
        source: DetailSource,
        text: &str,
        http_status: Option<u16>,
        keep_tail: bool,
    ) -> Option<Self> {
        let (kept, cut) = bounded(text, keep_tail);
        (!kept.is_empty()).then(|| Self {
            source,
            text: kept.to_owned(),
            http_status,
            cut,
        })
    }
}

/// Where a failure's text originated.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DetailSource {
    /// The model provider.
    Provider,
    /// The Harness protocol.
    Harness,
    /// The Harness process's standard error.
    Stderr,
}

/// Why a Session's Harness did not start.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "code", rename_all = "snake_case")]
pub enum StartCause {
    /// The Harness has no eligible sign-in.
    NotSignedIn,
    /// The working or Session directory could not be prepared.
    Directory,
    /// The Harness program could not be spawned.
    Program,
    /// The process exited or never completed its handshake.
    Unready {
        /// The process exit code, if known.
        #[serde(default)]
        exit: Option<i32>,
    },
    /// No start cause was reported.
    #[default]
    #[serde(other)]
    Unknown,
}

/// Why a Connector is down.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ConnectorTrouble {
    /// The Connector failed to start.
    Failed,
    /// The Connector needs sign-in.
    NeedsSignIn,
}

/// What produced a warning in the Harness.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WarningSource {
    /// A hook.
    Hook,
    /// An extension.
    Extension,
    /// Harness configuration.
    Config,
    /// The Harness itself.
    Harness,
}

/// What a failure row's Continue and a Continue at reset send the Session.
pub const CONTINUE_MESSAGE: &str = "Continue";

/// Who armed a Continue at reset.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ContinueBy {
    /// The user enabled Continue at reset.
    User,
    /// AFK armed the continue.
    Afk,
}

#[cfg(test)]
mod tests {
    use super::{DETAIL_MAX, DetailSource, FailureDetail, Redactor};

    #[test]
    fn detail_strips_control_sequences_and_trims_remaining_text() {
        let detail = FailureDetail::new(
            DetailSource::Provider,
            " \x1b[31mDenied\x1b[0m\n\t\x1b]8;;url\x07help\x1b]8;;\x1b\\\u{9b}1m\x00 ",
            Some(401),
        )
        .unwrap();
        assert_eq!(detail.text, "Denied\n\thelp");
        assert_eq!(detail.http_status, Some(401));
        assert!(!detail.cut);
    }

    #[test]
    fn detail_cuts_before_a_character_that_would_cross_the_byte_cap() {
        let text = format!("{}é", "x".repeat(DETAIL_MAX - 1));
        let detail = FailureDetail::new(DetailSource::Harness, &text, None).unwrap();
        assert_eq!(detail.text.len(), DETAIL_MAX - 1);
        assert!(detail.cut);

        let exact = "é".repeat(DETAIL_MAX / 2);
        let detail = FailureDetail::new(DetailSource::Harness, &exact, None).unwrap();
        assert_eq!(detail.text, exact);
        assert!(!detail.cut);
    }

    /// Checks that stderr keeps the tail after controls and secrets are removed.
    #[test]
    fn redacted_stderr_keeps_the_tail_after_sanitizing() {
        let redactor = Redactor::with(vec![("KEY".to_owned(), b"credential".to_vec())]);
        let text = format!("{}creden\x1b[31mtial", "é".repeat(DETAIL_MAX));
        let detail = FailureDetail::redacted(DetailSource::Stderr, &text, None, &redactor).unwrap();

        assert!(detail.text.ends_with("[redacted:KEY]"));
        assert!(detail.text.len() <= DETAIL_MAX);
        assert!(detail.cut);
    }

    #[test]
    fn control_sequences_and_whitespace_alone_leave_no_detail() {
        assert!(FailureDetail::new(DetailSource::Stderr, " \x1b[2K\r\n ", None).is_none());
    }
}
