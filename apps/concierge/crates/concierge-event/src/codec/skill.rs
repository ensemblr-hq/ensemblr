//! Concierge Skills as the log writes them down (ADR 0090).

use concierge_core::{Skill, SkillName};
use serde::{Deserialize, Serialize};

use super::{Corrupt, corrupt};
use crate::event::SkillEvent;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum StoredSkillEvent {
    Saved {
        name: String,
        /// The whole `SKILL.md`, whose front matter names the Skill again.
        text: String,
    },
    Enabled {
        name: String,
        enabled: bool,
    },
    Deleted {
        name: String,
    },
    #[serde(other)]
    Unknown,
}

impl StoredSkillEvent {
    pub(super) fn from_event(event: &SkillEvent) -> Self {
        match event {
            SkillEvent::Saved(skill) => Self::Saved {
                name: skill.name().as_str().to_owned(),
                text: skill.text().to_owned(),
            },
            SkillEvent::Enabled { skill, enabled } => Self::Enabled {
                name: skill.as_str().to_owned(),
                enabled: *enabled,
            },
            SkillEvent::Deleted { skill } => Self::Deleted {
                name: skill.as_str().to_owned(),
            },
        }
    }

    pub(super) fn to_event(&self) -> Result<Option<SkillEvent>, Corrupt> {
        Ok(Some(match self {
            Self::Saved { name, text } => {
                let skill = Skill::parse(text.as_str()).map_err(corrupt)?;
                if skill.name().as_str() != name {
                    return Err(Corrupt(format!(
                        "a Skill saved as `{name}` names itself `{}`",
                        skill.name()
                    )));
                }
                SkillEvent::Saved(skill)
            }
            Self::Enabled { name, enabled } => SkillEvent::Enabled {
                skill: to_skill_name(name)?,
                enabled: *enabled,
            },
            Self::Deleted { name } => SkillEvent::Deleted {
                skill: to_skill_name(name)?,
            },
            Self::Unknown => return Ok(None),
        }))
    }
}

fn to_skill_name(name: &str) -> Result<SkillName, Corrupt> {
    SkillName::new(name).map_err(corrupt)
}
