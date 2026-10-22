//! Concierge Skills and each Harness's own, as the daemon lists them
//! (ADR 0090).

use std::path::PathBuf;

use concierge_core::{AccountChoice, Harness};
use serde::{Deserialize, Serialize};

use crate::wire;

/// Every Skill a new Task gets: Concierge's own, then each installed
/// Harness's.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SkillsList {
    /// Concierge Skills, by name, on or off.
    pub concierge: Vec<ConciergeSkill>,
    /// The directory the enabled ones are written to for every Harness.
    /// Below Full access a Task reads it and can't change it.
    pub directory: PathBuf,
    /// Each installed Harness's own skills, which the daemon only reads.
    pub harnesses: Vec<HarnessSkills>,
}

/// One Concierge Skill.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ConciergeSkill {
    /// Its name, which is its `name:` and its directory's name.
    pub name: String,
    /// When to use it, from its front matter.
    pub description: String,
    /// Whether new Tasks get it.
    pub enabled: bool,
    /// Where it lives (ADR 0097): its Account, or This Machine only.
    #[serde(
        default = "wire::account_choice::this_machine_only",
        with = "wire::account_choice"
    )]
    pub account: AccountChoice,
}

/// The skills a Harness keeps itself.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HarnessSkills {
    /// The Harness.
    #[serde(with = "wire::harness")]
    pub harness: Harness,
    /// Where it keeps them, as the daemon looked.
    pub directories: Vec<PathBuf>,
    /// What it found there, by name.
    pub skills: Vec<HarnessSkill>,
}

/// One skill a Harness keeps itself.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HarnessSkill {
    /// Its name.
    pub name: String,
    /// When to use it, from its front matter, if it says.
    #[serde(default)]
    pub description: Option<String>,
    /// Its `SKILL.md`.
    pub path: PathBuf,
}
