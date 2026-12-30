//! The shared memory: a note agents keep for every Harness and Machine,
//! the place it belongs to, and the limits it is saved within.

use std::str::FromStr;

use serde::{Deserialize, Serialize};

use crate::id::{ProjectId, as_string};
use crate::session::HarnessId;

ensemblr_base::id! {
    /// Identifies a memory: a v7 UUID for a save, a v8 one (a hash of its
    /// content) for an import, so a save never lands on an import's id.
    MemoryId
}

as_string!(MemoryId);

/// Where a memory belongs.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "scope", rename_all = "snake_case")]
pub enum MemoryPlace {
    /// Every repository.
    All,
    /// One repository, on every Machine.
    Repository {
        /// Its `origin`, as [`crate::project_key::normalize`] spells it.
        origin: String,
    },
    /// A clone without `origin`, on this Machine alone.
    Project {
        /// The local Project.
        project: ProjectId,
    },
    /// An imported memory whose folder fits no one repository.
    Unfiled {
        /// The folder's name.
        folder: String,
    },
}

impl MemoryPlace {
    /// Whether it crosses the Fleet: every place but a Project of this
    /// Machine.
    #[must_use]
    pub const fn shared(&self) -> bool {
        !matches!(self, Self::Project { .. })
    }
}

/// What a memory is about.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MemoryKind {
    /// Who the user is.
    User,
    /// How the user wants work done.
    Feedback,
    /// Work and constraints the repository doesn't record.
    Project,
    /// Where something is kept.
    Reference,
}

impl MemoryKind {
    /// Its word, as stored, sent and shown to agents.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::User => "user",
            Self::Feedback => "feedback",
            Self::Project => "project",
            Self::Reference => "reference",
        }
    }
}

/// Reads [`MemoryKind::as_str`]'s words.
impl FromStr for MemoryKind {
    type Err = ();

    fn from_str(word: &str) -> Result<Self, ()> {
        [Self::User, Self::Feedback, Self::Project, Self::Reference]
            .into_iter()
            .find(|kind| kind.as_str() == word)
            .ok_or(())
    }
}

/// A memory's content.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MemoryDraft {
    /// Its name.
    pub name: String,
    /// Its type.
    pub kind: MemoryKind,
    /// One line about it.
    pub description: String,
    /// Its text.
    pub text: String,
}

impl MemoryDraft {
    /// Holds the draft to the limits of whoever saves it: an agent's are
    /// narrower than the user's, an import's and another Machine's.
    ///
    /// Takes who saves it.
    ///
    /// # Errors
    ///
    /// The first field over its limits.
    pub fn check(&self, by: &SavedBy) -> Result<(), DraftProblem> {
        let agent = matches!(by, SavedBy::Agent { .. });
        let (name, description, text) = if agent {
            (64, 200, 8_192)
        } else {
            (255, 1_000, 16_384)
        };
        let name_fits = if agent {
            self.name
                .bytes()
                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || matches!(b, b'-' | b'_'))
        } else {
            one_line(&self.name)
        };
        if !name_fits || !(1..=name).contains(&self.name.chars().count()) {
            return Err(DraftProblem::Name);
        }
        if !one_line(&self.description)
            || self.description.chars().count() > description
            || (agent && self.description.trim().is_empty())
        {
            return Err(DraftProblem::Description);
        }
        if !(1..=text).contains(&self.text.len()) {
            return Err(DraftProblem::Text);
        }
        Ok(())
    }
}

/// Whether `value` holds no newline or other control character.
fn one_line(value: &str) -> bool {
    !value.chars().any(char::is_control)
}

/// Which field of a [`MemoryDraft`] is over its limits.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DraftProblem {
    /// The name.
    Name,
    /// The description.
    Description,
    /// The text.
    Text,
}

/// Who saved a memory, and when, in milliseconds since the epoch. A Machine
/// is its name and not its key, so it still reads right after it has left.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "by", rename_all = "snake_case")]
pub enum SavedBy {
    /// An agent's Session.
    Agent {
        /// The Machine it ran on.
        machine: String,
        /// Its Harness.
        harness: HarnessId,
        /// When.
        at: i64,
    },
    /// The user, in Settings.
    User {
        /// The Machine they were on.
        machine: String,
        /// When.
        at: i64,
    },
    /// Imported from a Harness's own memory.
    Imported,
}

/// A memory.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Memory {
    /// Its id.
    pub id: MemoryId,
    /// Where it belongs.
    pub place: MemoryPlace,
    /// Its content.
    pub draft: MemoryDraft,
    /// Who saved it.
    pub by: SavedBy,
}

/// A row as it crosses the Fleet.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MemoryRow {
    /// Its id.
    pub id: MemoryId,
    /// The memory; `None` is a tombstone.
    pub memory: Option<Memory>,
}

#[cfg(test)]
mod tests {
    use super::{DraftProblem, MemoryDraft, MemoryKind, MemoryPlace, SavedBy};
    use crate::id::ProjectId;
    use crate::session::HarnessId;

    /// A draft of the given name, description and text length.
    fn draft(name: &str, description: &str, text: usize) -> MemoryDraft {
        MemoryDraft {
            name: name.to_owned(),
            kind: MemoryKind::Feedback,
            description: description.to_owned(),
            text: "x".repeat(text),
        }
    }

    #[test]
    fn an_agents_limits_are_narrower_than_the_users() {
        let agent = SavedBy::Agent {
            machine: "den".to_owned(),
            harness: HarnessId::Pi,
            at: 0,
        };
        let user = SavedBy::Imported;
        assert_eq!(draft("tea_time-2", "d", 8_192).check(&agent), Ok(()));
        for (bad, problem) in [
            (draft("Tea", "d", 1), DraftProblem::Name),
            (draft("", "d", 1), DraftProblem::Name),
            (draft(&"a".repeat(65), "d", 1), DraftProblem::Name),
            (draft("tea", " ", 1), DraftProblem::Description),
            (draft("tea", "a\nb", 1), DraftProblem::Description),
            (draft("tea", &"é".repeat(201), 1), DraftProblem::Description),
            (draft("tea", "d", 0), DraftProblem::Text),
            (draft("tea", "d", 8_193), DraftProblem::Text),
        ] {
            assert_eq!(bad.check(&agent), Err(problem), "{}", bad.name);
        }
        assert_eq!(
            draft("Tea time", &"é".repeat(1_000), 16_384).check(&user),
            Ok(())
        );
        assert_eq!(draft("a\nb", "", 1).check(&user), Err(DraftProblem::Name));
        assert_eq!(draft("a", "", 16_385).check(&user), Err(DraftProblem::Text));
    }

    #[test]
    fn a_type_reads_back_from_its_word_and_only_a_project_stays_home() {
        for kind in [MemoryKind::User, MemoryKind::Reference] {
            assert_eq!(kind.as_str().parse(), Ok(kind));
        }
        assert_eq!("note".parse::<MemoryKind>(), Err(()));
        assert!(MemoryPlace::All.shared());
        assert!(
            !MemoryPlace::Project {
                project: ProjectId::default()
            }
            .shared()
        );
    }
}
