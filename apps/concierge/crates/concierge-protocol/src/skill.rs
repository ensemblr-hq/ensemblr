//! Concierge Skills and each Harness's own, as the daemon lists them
//! (ADR 0090).

use std::path::PathBuf;

use concierge_core::{AccountChoice, Harness};
use serde::{Deserialize, Serialize};

use crate::wire;

/// What a client can ask the daemon about Concierge Skills.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum SkillRequest {
    /// Concierge Skills and each installed Harness's own. Answered with
    /// [`Response::Skills`](crate::Response::Skills).
    #[serde(rename = "list_skills")]
    List,
    /// The whole `SKILL.md` of a Concierge Skill. Answered with
    /// [`Response::SkillText`](crate::Response::SkillText).
    #[serde(rename = "read_skill")]
    Read {
        /// The Skill's name.
        name: String,
    },
    /// Keeps a Concierge Skill, named by the `name:` in its front matter:
    /// a new one starts on. With `previous` naming another Skill, it
    /// replaces that one, renamed. Answered with
    /// [`Response::Skills`](crate::Response::Skills).
    #[serde(rename = "save_skill")]
    Save {
        /// The Skill this edits: its own name to save it again, another to
        /// rename it. `None` makes a new Skill, refused when one is already
        /// called what `text` names.
        #[serde(default)]
        previous: Option<String>,
        /// The whole `SKILL.md`.
        text: String,
        /// A new Skill's Account, or `None` for the Default Account.
        #[serde(default, with = "wire::optional_account_choice")]
        account: Option<AccountChoice>,
    },
    /// Turns a Concierge Skill on or off for new Tasks. Answered with
    /// [`Response::Skills`](crate::Response::Skills).
    #[serde(rename = "set_skill_enabled")]
    SetEnabled {
        /// The Skill's name.
        name: String,
        /// Whether new Tasks get it.
        enabled: bool,
    },
    /// Deletes a Concierge Skill on every Machine. Answered with
    /// [`Response::Skills`](crate::Response::Skills).
    #[serde(rename = "delete_skill")]
    Delete {
        /// The Skill's name.
        name: String,
    },
}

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
    #[serde(with = "wire::account_choice")]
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
    pub description: Option<String>,
    /// Its `SKILL.md`.
    pub path: PathBuf,
}
