//! Each setting's value and where it comes from (phase 15 §1.3): the
//! managed layer, then `config.json`'s `app` (or `environment`,
//! `security`, `repositoryDefaults`), then `ui.theme` for the theme only,
//! then the built-in value. A field that doesn't validate falls back on its
//! own, with its diagnostic (ADR 0107).

use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::Loaded;
use super::spec::SettingId;

/// Where a setting's value comes from, highest first.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Source {
    /// `managed.values`, or `app`'s value under a `managed.locked` lock.
    Managed,
    /// `config.json`.
    Config,
    /// `ui.theme`, Ensemblr 0.2's older place for the theme.
    LegacyUi,
    /// The built-in value: the schema's default.
    BuiltIn,
}

/// One setting as it is now.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Resolved {
    /// Which.
    pub id: SettingId,
    /// Its value, as `config.json` writes it.
    pub value: Value,
    /// Where it comes from.
    pub source: Source,
    /// `managed.locked` locks it: nothing may change it.
    pub locked: bool,
}

/// Every setting in [`SettingId::ALL`]'s order, from `loaded`: the built-in
/// value wherever the file sets nothing usable.
#[must_use]
#[expect(
    clippy::unimplemented,
    reason = "phase 15 step 0: Builder A writes the layering"
)]
pub fn resolve(loaded: &Loaded) -> Vec<Resolved> {
    let _ = loaded;
    unimplemented!("phase 15, Builder A")
}
