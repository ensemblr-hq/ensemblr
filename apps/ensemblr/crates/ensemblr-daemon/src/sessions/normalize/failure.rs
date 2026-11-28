//! Classified turn failures, with fallback for older driver events.

use ensemblr_core::failure::{CancelledBy, DetailSource, FailureDetail, Limit};
use ensemblr_core::terminal::Redactor;
use ensemblr_core::timeline::TurnFailure;
use ensemblr_harness::{
    AssistantError, ContentBlock, FailureKind, HarnessFailure, LimitKind, TurnResult,
};

use crate::integrations::redact_with;

/// The stop reason of a model that refused.
pub(super) const REFUSAL: &str = "refusal";

/// A failure row and the detail it keeps.
pub(super) type Failed = (TurnFailure, Option<FailureDetail>);

/// What the main thread came to before its result.
#[derive(Debug, Default)]
pub(super) struct Turn {
    pub(super) worked: bool,
    pub(super) refused: bool,
    classified: Option<Stop>,
    legacy: Option<Failed>,
    answered_limit: bool,
    late_limit: Option<String>,
}

/// The failure and whether the turn had already done work when it landed.
#[derive(Debug)]
struct Stop {
    failed: Failed,
    after_work: bool,
}

impl Turn {
    /// Keeps the first classified failure `error`, redacting its provider text.
    pub(super) fn classify(&mut self, error: &HarnessFailure, redactor: &Redactor) {
        let failure = mapped(error.kind);
        if let Some(stop) = &mut self.classified {
            stop.fill_status(error.http_status);
            return;
        }
        let detail = detail(
            redactor,
            DetailSource::Provider,
            error.text.as_deref(),
            error.http_status,
        );
        self.classified = Some(Stop {
            failed: (failure, detail),
            after_work: self.worked && account_limit(failure),
        });
    }

    /// Records a legacy `error` and the text from its synthetic answer
    /// `content`, masking values with the Workspace `redactor`.
    pub(super) fn legacy(
        &mut self,
        error: &AssistantError,
        content: &[ContentBlock],
        redactor: &Redactor,
    ) {
        let failure = legacy_code(error);
        let after_work = self.worked && account_limit(failure);
        if after_work && self.late_limit.is_some() || !after_work && self.legacy.is_some() {
            return;
        }
        let text = content
            .iter()
            .filter_map(|block| match block {
                ContentBlock::Text { text, .. } => Some(text.as_str()),
                _ => None,
            })
            .collect::<Vec<_>>()
            .join("\n");
        let detail = detail(redactor, DetailSource::Provider, Some(&text), None);
        if after_work {
            self.answered_limit = true;
            self.late_limit = detail.map(|detail| detail.text);
        } else {
            self.legacy = Some((failure, detail));
        }
    }

    /// Settles this turn from `result`, using `reset` for a rate limit and
    /// redacting fallback result text. Returns its failure or late limit text.
    pub(super) fn finish(
        self,
        result: &TurnResult,
        reset: Option<i64>,
        redactor: &Redactor,
    ) -> (Option<Failed>, Option<String>) {
        let failed = if let Some(stop) = self.classified {
            if stop.after_work {
                let text = stop
                    .failed
                    .1
                    .map(|detail| detail.text)
                    .filter(|text| !text.is_empty())
                    .or(self.late_limit);
                return (None, text);
            }
            Some(stop.failed)
        } else {
            self.legacy
        };
        if let Some((failure, detail)) = failed {
            let failure = if matches!(failure, TurnFailure::RateLimit { .. }) {
                TurnFailure::RateLimit { resets_at: reset }
            } else {
                failure
            };
            return (Some((failure, detail)), self.late_limit);
        }
        if self.answered_limit {
            return (None, self.late_limit);
        }
        if self.refused || result.stop_reason.as_deref() == Some(REFUSAL) {
            return (Some((TurnFailure::Refusal, None)), None);
        }
        let failure = (result.is_error || result.subtype.is_error()).then(|| {
            let errors = result.errors.join("\n");
            let text = if errors.trim().is_empty() {
                result.result.as_deref()
            } else {
                Some(errors.as_str())
            };
            (
                TurnFailure::Other,
                detail(redactor, DetailSource::Harness, text, None),
            )
        });
        (failure, None)
    }
}

impl Stop {
    /// Keeps the first failure's text and fills its HTTP `status` when missing.
    fn fill_status(&mut self, status: Option<u16>) {
        if let Some(status) = status {
            let detail = self
                .failed
                .1
                .get_or_insert_with(|| status_only(DetailSource::Provider, status));
            detail.http_status.get_or_insert(status);
        }
    }
}

/// Returns the bounded detail from `source` after masking Workspace values
/// in `text`. A reported `http_status` is kept even without provider text.
pub(super) fn detail(
    redactor: &Redactor,
    source: DetailSource,
    text: Option<&str>,
    http_status: Option<u16>,
) -> Option<FailureDetail> {
    let (text, _) = redact_with(redactor, text.unwrap_or_default());
    FailureDetail::new(source, &text, http_status)
        .or_else(|| http_status.map(|status| status_only(source, status)))
}

/// Makes a detail when `source` supplied an HTTP `status` without any text.
const fn status_only(source: DetailSource, status: u16) -> FailureDetail {
    FailureDetail {
        source,
        text: String::new(),
        http_status: Some(status),
        cut: false,
    }
}

/// Whether `failure` is an account limit that permits preserving completed work.
const fn account_limit(failure: TurnFailure) -> bool {
    matches!(
        failure,
        TurnFailure::Billing | TurnFailure::RateLimit { .. }
    )
}

/// Maps the driver classification `kind` to its timeline code.
const fn mapped(kind: FailureKind) -> TurnFailure {
    match kind {
        FailureKind::NotSignedIn => TurnFailure::NotSignedIn,
        FailureKind::AccountBlocked => TurnFailure::AccountBlocked,
        FailureKind::Billing => TurnFailure::Billing,
        FailureKind::RateLimit => TurnFailure::RateLimit { resets_at: None },
        FailureKind::ProviderUnavailable => TurnFailure::ProviderUnavailable,
        FailureKind::Disconnected => TurnFailure::Disconnected,
        FailureKind::InvalidRequest => TurnFailure::InvalidRequest,
        FailureKind::ModelUnavailable => TurnFailure::ModelUnavailable,
        FailureKind::ContextFull => TurnFailure::ContextFull,
        FailureKind::Refusal => TurnFailure::Refusal,
        FailureKind::Other => TurnFailure::Other,
        FailureKind::Limit(limit) => TurnFailure::LimitReached {
            limit: match limit {
                LimitKind::Output => Limit::Output,
                LimitKind::Turns => Limit::Turns,
                LimitKind::Spend => Limit::Spend,
                LimitKind::Attempts => Limit::Attempts,
            },
        },
        FailureKind::Cancelled { by_hook } => TurnFailure::Cancelled {
            by: if by_hook {
                CancelledBy::Hook
            } else {
                CancelledBy::Harness
            },
        },
    }
}

/// Maps an unclassified assistant `error` using the earlier turn codes.
const fn legacy_code(error: &AssistantError) -> TurnFailure {
    match error {
        AssistantError::AuthenticationFailed => TurnFailure::NotSignedIn,
        AssistantError::RateLimit => TurnFailure::RateLimit { resets_at: None },
        AssistantError::BillingError => TurnFailure::Billing,
        AssistantError::Disconnected => TurnFailure::Disconnected,
        _ => TurnFailure::Other,
    }
}
