//! Why a Harness's turn failed, for both apps: the codes, sorted by what the
//! user can do about them (ADR 0211), and the Harness's own words beside
//! one, plain and bounded.

/// The most of a failure's detail either app keeps, in bytes (4 KiB).
pub const DETAIL_MAX: usize = 4 * 1024;

/// Why a turn failed: a code with its arguments (ADR 0115).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "serde", serde(tag = "code", rename_all = "snake_case"))]
pub enum TurnFailure {
    /// The Harness hit its provider's rate limit.
    RateLimit {
        /// When it resets, in milliseconds since the Unix epoch, once
        /// known.
        resets_at: Option<i64>,
    },
    /// The model refused.
    Refusal,
    /// The Harness's process exited without ending the turn.
    Crash {
        /// Its exit code, or `None` if a signal ended it.
        exit: Option<i32>,
    },
    /// The Harness lost its connection to its provider.
    Disconnected,
    /// The provider account can't pay for it.
    Billing,
    /// The user stopped the turn.
    Interrupted,
    /// The Harness isn't signed in.
    NotSignedIn,
    /// Something else.
    Other,
    /// The account cannot make the request.
    AccountBlocked,
    /// The provider could not serve the request.
    ProviderUnavailable,
    /// The provider rejected the request.
    InvalidRequest,
    /// The chosen model could not be used.
    ModelUnavailable,
    /// The prompt no longer fits the context window.
    ContextFull,
    /// The turn reached a run or output limit.
    LimitReached {
        /// Which limit it reached.
        limit: Limit,
    },
    /// The Harness or a hook stopped the turn.
    Cancelled {
        /// What stopped it.
        by: CancelledBy,
    },
}

/// The limit that ended a turn.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "snake_case"))]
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
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "snake_case"))]
pub enum CancelledBy {
    /// The Harness.
    Harness,
    /// A hook.
    Hook,
}

/// Why a turn, or the work of an agent, failed: the code and what the Harness
/// said (ADR 0327).
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct FailureCause {
    /// What went wrong, as a code.
    pub failure: TurnFailure,
    /// The Harness's or the provider's own words, within [`DETAIL_MAX`] bytes
    /// and without control sequences. `None` when it said nothing.
    #[cfg_attr(
        feature = "serde",
        serde(default, skip_serializing_if = "Option::is_none")
    )]
    pub detail: Option<String>,
    /// The HTTP status that came with them, when one did.
    #[cfg_attr(
        feature = "serde",
        serde(default, skip_serializing_if = "Option::is_none")
    )]
    pub http_status: Option<u16>,
}

impl FailureCause {
    /// A failure with nothing said about it.
    #[must_use]
    pub const fn bare(failure: TurnFailure) -> Self {
        Self {
            failure,
            detail: None,
            http_status: None,
        }
    }

    /// `failure` with the start of `text`, what the Harness said, as its
    /// detail.
    #[must_use]
    pub fn said(failure: TurnFailure, text: &str) -> Self {
        Self::with_detail(failure, text, false)
    }

    /// `failure` with the end of `text`, where a process that crashed says
    /// why, as its detail.
    #[must_use]
    pub fn said_last(failure: TurnFailure, text: &str) -> Self {
        Self::with_detail(failure, text, true)
    }

    /// `failure` with what [`bounded`] keeps of `text`, its end when
    /// `keep_tail`, as its detail.
    fn with_detail(failure: TurnFailure, text: &str, keep_tail: bool) -> Self {
        let plain = without_controls(text);
        let (kept, _) = bounded(&plain, keep_tail);
        Self {
            detail: (!kept.is_empty()).then(|| kept.to_owned()),
            ..Self::bare(failure)
        }
    }

    /// The same failure with the HTTP status `status`, when there is one.
    #[must_use]
    pub fn with_status(self, status: Option<u16>) -> Self {
        Self {
            http_status: status,
            ..self
        }
    }
}

/// The part of `text` a detail keeps, trimmed: at most [`DETAIL_MAX`] bytes on
/// a character boundary, its end when `keep_tail` and else its start. Returns
/// it and whether it was cut.
#[must_use]
pub fn bounded(text: &str, keep_tail: bool) -> (&str, bool) {
    let text = text.trim();
    let kept = if keep_tail {
        let start = text.ceil_char_boundary(text.len().saturating_sub(DETAIL_MAX));
        text.get(start..)
    } else {
        text.get(..text.floor_char_boundary(DETAIL_MAX))
    }
    .unwrap_or_default();
    (kept, kept.len() < text.len())
}

/// Returns `text` without terminal control sequences or control characters
/// other than the newlines and tabs used to format the detail.
#[must_use]
pub fn without_controls(text: &str) -> String {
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

#[cfg(test)]
mod tests {
    use super::{DETAIL_MAX, FailureCause, TurnFailure};

    #[test]
    fn what_the_harness_said_is_kept_plain_and_bounded() {
        let long = format!("\u{1b}[31m{}\u{1b}[0m", "é".repeat(DETAIL_MAX));

        let cause = FailureCause::said(TurnFailure::Other, &long).with_status(Some(400));

        let detail = cause.detail.unwrap();
        assert!(detail.len() <= DETAIL_MAX);
        assert!(detail.chars().all(|c| c == 'é'));
        assert_eq!(cause.http_status, Some(400));
        assert_eq!(
            FailureCause::said(TurnFailure::Other, " \u{1b}[2K\r\n "),
            FailureCause::bare(TurnFailure::Other)
        );
    }

    #[test]
    fn a_crash_keeps_the_end_of_what_it_printed() {
        let printed = format!("{}\nthread panicked", "x".repeat(DETAIL_MAX));

        let cause = FailureCause::said_last(TurnFailure::Crash { exit: Some(101) }, &printed);

        assert!(cause.detail.unwrap().ends_with("thread panicked"));
    }

    #[cfg(feature = "serde")]
    #[test]
    fn a_cause_is_written_without_what_it_lacks() {
        let wire = serde_json::json!({"failure": {"code": "not_signed_in"}});
        let cause = FailureCause::bare(TurnFailure::NotSignedIn);

        assert_eq!(serde_json::to_value(&cause).unwrap(), wire);
        assert_eq!(serde_json::from_value::<FailureCause>(wire).unwrap(), cause);
    }
}
