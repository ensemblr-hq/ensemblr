//! Concierge Skills: what a Task knows how to do, given to every Harness
//! (ADR 0090).

use std::error::Error;
use std::fmt;
use std::str::FromStr;

use crate::front_matter::front_matter_value;

/// The most characters a Skill's name has, as the Agent Skills format
/// every Harness reads allows.
pub const MAX_SKILL_NAME: usize = 64;

/// The most characters a Skill's description has, as the Agent Skills
/// format allows.
pub const MAX_SKILL_DESCRIPTION: usize = 1024;

/// The most bytes a Skill's `SKILL.md` holds. It travels in the log, so it
/// stays small; a skill that needs more keeps it in a Folder it names.
pub const MAX_SKILL_TEXT: usize = 64 * 1024;

/// What a Skill is called: its `name:` and the name of its directory.
///
/// Lowercase ASCII letters, digits and hyphens, at most
/// [`MAX_SKILL_NAME`], with no hyphen at either end and no two in a row,
/// as the Agent Skills format says.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct SkillName(String);

impl SkillName {
    /// Checks `name` and keeps it.
    ///
    /// # Errors
    ///
    /// [`InvalidSkillName`] when `name` breaks one of the rules above.
    pub fn new(name: impl Into<String>) -> Result<Self, InvalidSkillName> {
        let name = name.into();
        let fits = !name.is_empty()
            && name.chars().count() <= MAX_SKILL_NAME
            && name
                .chars()
                .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
            && !name.starts_with('-')
            && !name.ends_with('-')
            && !name.contains("--");
        if fits {
            Ok(Self(name))
        } else {
            Err(InvalidSkillName)
        }
    }

    /// The name as text.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for SkillName {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl AsRef<str> for SkillName {
    fn as_ref(&self) -> &str {
        &self.0
    }
}

impl FromStr for SkillName {
    type Err = InvalidSkillName;

    fn from_str(name: &str) -> Result<Self, Self::Err> {
        Self::new(name)
    }
}

/// A name that isn't a Skill's.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct InvalidSkillName;

impl fmt::Display for InvalidSkillName {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "a Skill's name is up to {MAX_SKILL_NAME} lowercase letters, digits and single \
             hyphens, with no hyphen at either end"
        )
    }
}

impl Error for InvalidSkillName {}

/// A Concierge Skill: the `SKILL.md` every Harness reads, whose front
/// matter names it and says when to use it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Skill {
    name: SkillName,
    description: String,
    text: String,
}

impl Skill {
    /// The Skill `text` is: a `SKILL.md` that starts with front matter
    /// holding its `name:` and `description:`.
    ///
    /// # Errors
    ///
    /// [`InvalidSkill`] says which part is missing or wrong.
    pub fn parse(text: impl Into<String>) -> Result<Self, InvalidSkill> {
        let text = text.into();
        if text.len() > MAX_SKILL_TEXT {
            return Err(InvalidSkill::TooLong);
        }
        let name = front_matter_value(&text, "name").ok_or(InvalidSkill::NoName)?;
        let name = SkillName::new(name).map_err(InvalidSkill::Name)?;
        let description =
            front_matter_value(&text, "description").ok_or(InvalidSkill::NoDescription)?;
        if description.chars().count() > MAX_SKILL_DESCRIPTION {
            return Err(InvalidSkill::DescriptionTooLong);
        }
        Ok(Self {
            name,
            description,
            text,
        })
    }

    /// What the Skill is called.
    #[must_use]
    pub const fn name(&self) -> &SkillName {
        &self.name
    }

    /// When to use it, as its front matter says.
    #[must_use]
    pub fn description(&self) -> &str {
        &self.description
    }

    /// The whole `SKILL.md`.
    #[must_use]
    pub fn text(&self) -> &str {
        &self.text
    }
}

/// Why a text isn't a Skill.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InvalidSkill {
    /// It is over [`MAX_SKILL_TEXT`].
    TooLong,
    /// Its front matter has no `name:`, or it has no front matter.
    NoName,
    /// Its `name:` breaks the rules of [`SkillName`].
    Name(InvalidSkillName),
    /// Its front matter has no `description:`.
    NoDescription,
    /// Its description is over [`MAX_SKILL_DESCRIPTION`].
    DescriptionTooLong,
}

impl fmt::Display for InvalidSkill {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::TooLong => write!(f, "a Skill is at most {} KiB", MAX_SKILL_TEXT / 1024),
            Self::NoName => f.write_str(
                "a Skill starts with front matter between two `---` lines, with a `name:`",
            ),
            Self::Name(error) => error.fmt(f),
            Self::NoDescription => {
                f.write_str("a Skill's front matter needs a `description:` saying when to use it")
            }
            Self::DescriptionTooLong => write!(
                f,
                "a Skill's description is at most {MAX_SKILL_DESCRIPTION} characters"
            ),
        }
    }
}

impl Error for InvalidSkill {}

#[cfg(test)]
mod tests {
    use super::{InvalidSkill, InvalidSkillName, MAX_SKILL_TEXT, Skill, SkillName};

    #[test]
    fn a_name_follows_the_agent_skills_rules() {
        for good in ["pdf", "write-tests", "a1-b2", &"x".repeat(64)] {
            assert!(SkillName::new(good).is_ok(), "{good}");
        }
        for bad in [
            "",
            "Upper",
            "under_score",
            "-lead",
            "trail-",
            "two--hyphens",
            "spa ce",
            "dot.name",
            &"x".repeat(65),
        ] {
            assert_eq!(SkillName::new(bad), Err(InvalidSkillName), "{bad}");
        }
    }

    #[test]
    fn a_skill_is_named_and_described_by_its_front_matter() {
        let text = "---\nname: weekly-report\ndescription: Writes the weekly report\n---\nSteps\n";
        let skill = Skill::parse(text).unwrap();
        assert_eq!(skill.name().as_str(), "weekly-report");
        assert_eq!(skill.description(), "Writes the weekly report");
        assert_eq!(skill.text(), text);
    }

    #[test]
    fn a_skill_without_a_valid_front_matter_is_refused() {
        assert_eq!(Skill::parse("# Steps\n"), Err(InvalidSkill::NoName));
        assert_eq!(
            Skill::parse("---\nname: Bad Name\ndescription: x\n---\n"),
            Err(InvalidSkill::Name(InvalidSkillName))
        );
        assert_eq!(
            Skill::parse("---\nname: ok\n---\n"),
            Err(InvalidSkill::NoDescription)
        );
        let long = format!("---\nname: ok\ndescription: {}\n---\n", "d".repeat(1025));
        assert_eq!(Skill::parse(long), Err(InvalidSkill::DescriptionTooLong));
        let big = format!(
            "---\nname: ok\ndescription: d\n---\n{}",
            "x".repeat(MAX_SKILL_TEXT)
        );
        assert_eq!(Skill::parse(big), Err(InvalidSkill::TooLong));
    }
}
