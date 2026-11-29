//! Machine-wide update coordination over the existing same-version Bridge.

use std::path::{Path, PathBuf};

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

/// Readiness and the number of turns a restart would interrupt.
#[derive(Debug, Default, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct UpdateStatus {
    pub enabled: bool,
    pub ready: Option<String>,
    pub turns_running: usize,
}

/// The version reviewed and the choice made by either app's user.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct UpdateIntent {
    pub version: String,
    pub force: bool,
    pub defer: bool,
}

/// A restart or quit request agreed by the coordinator.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdatePlan {
    pub id: String,
    pub intent: UpdateIntent,
}

/// Concierge's result for an accepted plan.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct UpdateReport {
    pub id: String,
    pub applied: bool,
}

/// Machine-wide poll. A version hint names a release, with no authority to install it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct ExchangeUpdates {
    /// Concierge's local update preference, staged version and active turns.
    pub status: UpdateStatus,
    /// A restart or deferred install chosen in Concierge.
    pub request: Option<UpdateIntent>,
    /// The result of the coordinator's most recent plan.
    pub report: Option<UpdateReport>,
}

impl ExchangeUpdates {
    /// Validates untrusted version and operation identifiers before any work is scheduled.
    ///
    /// # Errors
    ///
    /// A field is malformed, or a deferred request attempts to bypass the turn guard.
    pub fn check(&self) -> Result<(), &'static str> {
        if self
            .status
            .ready
            .as_deref()
            .is_some_and(|version| !valid_version(version))
            || self.request.as_ref().is_some_and(|request| {
                !valid_version(&request.version) || request.defer && request.force
            })
        {
            return Err("Update versions must be semver, and a deferred update cannot be forced.");
        }
        if self
            .report
            .as_ref()
            .is_some_and(|report| !crate::file::is_token(&report.id))
        {
            return Err("The update operation id must be 32 lowercase hex digits.");
        }
        Ok(())
    }
}

/// Coordinator's disposition of a request. A poll without a request has no disposition.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "result", rename_all = "snake_case")]
pub enum UpdateDecision {
    Accepted,
    TurnsRunning { count: usize },
    Waiting,
    Stale,
}

/// The current Ensemblr hint, any plan Concierge should apply, and its request disposition.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateExchange {
    pub status: UpdateStatus,
    pub plan: Option<UpdatePlan>,
    pub decision: Option<UpdateDecision>,
}

/// A durable receipt can still be read after Ensemblr rotates its Bridge token during restart.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct UpdateReceipt {
    pub id: String,
    pub phase: UpdateReceiptPhase,
    pub ensemblr_started: bool,
    pub concierge_started: bool,
}

/// Whether both swaps are authorized or the shared confirmation window closed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum UpdateReceiptPhase {
    Prepared,
    Committed,
    Failed,
}

impl UpdateReceipt {
    /// Creates the uncommitted receipt for the agreed operation id.
    #[must_use]
    pub const fn pending(id: String) -> Self {
        Self {
            id,
            phase: UpdateReceiptPhase::Prepared,
            ensemblr_started: false,
            concierge_started: false,
        }
    }

    /// Whether both replacement daemons have listened successfully.
    #[must_use]
    pub const fn started(&self) -> bool {
        matches!(self.phase, UpdateReceiptPhase::Committed)
            && self.ensemblr_started
            && self.concierge_started
    }
}

/// The receipt shared by the two daemons in durable Ensemblr data, for a valid operation id.
#[must_use]
pub fn receipt_path(data: &Path, id: &str) -> Option<PathBuf> {
    crate::file::is_token(id).then(|| data.join(format!("update-receipt-{id}.json")))
}

/// Whether a release version is short enough for a wire field and parses as strict semver.
fn valid_version(version: &str) -> bool {
    version.len() <= 128 && semver::Version::parse(version).is_ok()
}

#[cfg(test)]
mod tests {
    use super::{ExchangeUpdates, UpdateIntent, UpdateStatus};
    use crate::ops::{EXCHANGE_UPDATES, invoke_body};

    #[test]
    fn update_exchange_has_only_version_hints_and_validated_intent() {
        let request = ExchangeUpdates {
            status: UpdateStatus {
                enabled: true,
                ready: Some("0.3.1".into()),
                turns_running: 0,
            },
            request: Some(UpdateIntent {
                version: "0.3.1".into(),
                force: false,
                defer: true,
            }),
            report: None,
        };
        let wire = invoke_body(EXCHANGE_UPDATES, &request);
        let parsed: ExchangeUpdates = serde_json::from_value(wire["args"].clone()).unwrap();
        assert_eq!(parsed, request);
        assert!(parsed.check().is_ok());
        let bad = ExchangeUpdates {
            status: UpdateStatus {
                enabled: true,
                ready: Some("https://elsewhere.example/update".into()),
                turns_running: 0,
            },
            ..request
        };
        assert!(bad.check().is_err());
    }
}
