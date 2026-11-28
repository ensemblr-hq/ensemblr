//! Harness failure details and the codes carried by the timeline and protocol.

use serde::{Deserialize, Serialize};

/// The most of a failure's detail an entry keeps, in bytes (4 KiB).
pub const DETAIL_MAX: usize = 4 * 1024;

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
        let text = without_controls(text);
        let text = text.trim();
        let end = text.floor_char_boundary(DETAIL_MAX);
        (!text.is_empty()).then(|| Self {
            source,
            text: text.get(..end).unwrap_or_default().to_owned(),
            http_status,
            cut: end < text.len(),
        })
    }
}

/// Returns `text` without terminal control sequences or control characters
/// other than the newlines and tabs used to format the detail.
fn without_controls(text: &str) -> String {
    let mut chars = text.chars().peekable();
    let mut plain = String::new();
    while let Some(ch) = chars.next() {
        match ch {
            '\x1b' => match chars.peek() {
                Some('[') => {
                    chars.next();
                    skip_parameters(&mut chars, '\x3f');
                }
                Some(']' | 'P' | 'X' | '^' | '_') => {
                    chars.next();
                    skip_control_string(&mut chars);
                }
                _ => skip_parameters(&mut chars, '\x2f'),
            },
            '\u{9b}' => skip_parameters(&mut chars, '\x3f'),
            '\u{90}' | '\u{98}' | '\u{9d}' | '\u{9e}' | '\u{9f}' => {
                skip_control_string(&mut chars);
            }
            '\n' | '\t' => plain.push(ch),
            ch if !ch.is_control() => plain.push(ch),
            _ => {}
        }
    }
    plain
}

/// Advances `chars` over escape intermediates or CSI parameters through
/// `last_parameter`, and consumes the ASCII final byte if present.
fn skip_parameters(chars: &mut std::iter::Peekable<std::str::Chars<'_>>, last_parameter: char) {
    while chars
        .next_if(|ch| (' '..=last_parameter).contains(ch))
        .is_some()
    {}
    chars.next_if(|ch| *ch > last_parameter && *ch <= '~');
}

/// Advances `chars` through a terminal control string and its terminator.
fn skip_control_string(chars: &mut std::iter::Peekable<std::str::Chars<'_>>) {
    while let Some(ch) = chars.next() {
        match ch {
            '\x07' | '\x18' | '\x1a' | '\u{9c}' => break,
            '\x1b' if chars.next_if_eq(&'\\').is_some() => break,
            _ => {}
        }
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

/// The limit that ended a turn.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Limit {
    /// Output tokens.
    Output,
    /// Turns.
    Turns,
    /// Spend.
    Spend,
    /// Attempts.
    Attempts,
}

/// What cancelled a turn without the user's Stop action.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CancelledBy {
    /// The Harness.
    Harness,
    /// A hook.
    Hook,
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
    use super::{DETAIL_MAX, DetailSource, FailureDetail};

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

    #[test]
    fn control_sequences_and_whitespace_alone_leave_no_detail() {
        assert!(FailureDetail::new(DetailSource::Stderr, " \x1b[2K\r\n ", None).is_none());
    }
}
