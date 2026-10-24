//! Changing `config.json` one key at a time (phase 15 §2.1): a change is
//! checked against its [`super::spec::Spec`], then applied to the file's
//! raw value, so keys this crate doesn't model, and keys it can't read,
//! survive every write.

use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::spec::SettingId;
use crate::diagnostics::DiagnosticCode;

/// One change: a setting's new value, or `None` to remove the key so its
/// default fills in.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ConfigChange {
    /// Which.
    pub id: SettingId,
    /// Its new value; `None` removes it.
    pub value: Option<Value>,
}

/// Why a patch wasn't applied. Nothing is written when one change is
/// refused.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum PatchRefusal {
    /// `managed.locked` locks it.
    #[error("{} is locked", .0.key())]
    Locked(SettingId),
    /// The value isn't one the setting takes.
    #[error("{key}: {code}", key = .0.key(), code = .1)]
    Invalid(SettingId, DiagnosticCode),
    /// Who asked may not change it (phase 12's agents).
    #[error("{} can't be changed from here", .0.key())]
    NotWritable(SettingId),
}

/// Whether `value` is one `id` takes, by its spec's kind.
///
/// # Errors
///
/// The diagnostic the value would get.
#[expect(
    clippy::unimplemented,
    reason = "phase 15 step 0: Builder A writes the checks"
)]
pub fn validate(id: SettingId, value: &Value) -> Result<(), DiagnosticCode> {
    let _ = (id, value);
    unimplemented!("phase 15, Builder A")
}

/// `raw`, the file as it was read, with `changes` applied: each key set or
/// removed at its dotted path, missing objects made on the way, everything
/// else as it was. `locked` says which settings `managed.locked` locks.
///
/// # Errors
///
/// The first change [`validate`] refuses, or one `locked` locks.
#[expect(
    clippy::unimplemented,
    reason = "phase 15 step 0: Builder A writes the patch"
)]
pub fn apply(
    raw: &Value,
    changes: &[ConfigChange],
    locked: &dyn Fn(SettingId) -> bool,
) -> Result<Value, PatchRefusal> {
    let _ = (raw, changes, locked);
    unimplemented!("phase 15, Builder A")
}
