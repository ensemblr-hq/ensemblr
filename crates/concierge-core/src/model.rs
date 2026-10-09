//! The model a Task runs on, when the user picked one.

use std::error::Error;
use std::fmt;

/// The longest model name taken, in bytes. Claude Code's aliases and full
/// model ids are far shorter.
pub const MAX_MODEL_LENGTH: usize = 128;

/// A model the user picked for a Task, as Claude Code names it: an alias
/// such as `opus`, or a full model id.
///
/// A Task without one runs on Claude Code's default. The name reaches
/// `claude`'s command line, so it can't be empty, can't start with `-`, and
/// holds no whitespace or control characters.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Model(String);

impl Model {
    /// Checks `name` and keeps it.
    ///
    /// # Errors
    ///
    /// [`InvalidModel`] when `name` is empty, longer than
    /// [`MAX_MODEL_LENGTH`], starts with `-`, or holds whitespace or control
    /// characters.
    pub fn new(name: impl Into<String>) -> Result<Self, InvalidModel> {
        let name = name.into();
        let valid = !name.is_empty()
            && name.len() <= MAX_MODEL_LENGTH
            && !name.starts_with('-')
            && !name
                .chars()
                .any(|character| character.is_whitespace() || character.is_control());
        if valid {
            Ok(Self(name))
        } else {
            Err(InvalidModel(name))
        }
    }

    /// The name as text.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for Model {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl AsRef<str> for Model {
    fn as_ref(&self) -> &str {
        &self.0
    }
}

/// A name that can't be a model.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InvalidModel(pub String);

impl fmt::Display for InvalidModel {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{:?} isn't a model name: it must be 1 to {MAX_MODEL_LENGTH} characters, not start \
             with -, and have no spaces or control characters",
            self.0
        )
    }
}

impl Error for InvalidModel {}

#[cfg(test)]
mod tests {
    use super::{InvalidModel, MAX_MODEL_LENGTH, Model};

    #[test]
    fn aliases_and_full_model_ids_are_models() {
        for name in [
            "opus",
            "default",
            "claude-opus-5-5",
            "claude-haiku-4-5-20251001",
        ] {
            assert_eq!(Model::new(name).unwrap().as_str(), name);
        }
    }

    #[test]
    fn an_empty_name_is_refused() {
        assert_eq!(Model::new(""), Err(InvalidModel(String::new())));
    }

    #[test]
    fn whitespace_and_control_characters_are_refused() {
        for name in [
            " opus",
            "opus ",
            "op us",
            "opus\n",
            "opus\u{0}",
            "a\tb",
            "x\u{2028}",
        ] {
            assert!(Model::new(name).is_err(), "{name:?}");
        }
    }

    #[test]
    fn a_name_that_looks_like_a_flag_is_refused() {
        assert!(Model::new("--bare").is_err());
        assert!(Model::new("-p").is_err());
    }

    #[test]
    fn a_name_longer_than_the_limit_is_refused() {
        assert!(Model::new("a".repeat(MAX_MODEL_LENGTH)).is_ok());
        assert!(Model::new("a".repeat(MAX_MODEL_LENGTH + 1)).is_err());
    }
}
