//! A path inside a Workspace's worktree, as review, the file tree and
//! attachments name files (phase 10; phase 8's attachments use the same
//! type). This is the one validator: the daemon checks every path a client
//! or an agent sends against it before it touches the disk.

use std::fmt;

use serde::{Deserialize, Deserializer, Serialize, Serializer};

/// A worktree-relative path: `/`-separated, never empty, never absolute,
/// no `.` or `..` component, no `.git` component, no component that starts
/// with `-` (so it can't be read as a flag after `--`), no backslash and
/// no NUL.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct RepoPath(String);

/// Why a path isn't a [`RepoPath`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, thiserror::Error)]
#[serde(rename_all = "snake_case")]
pub enum PathProblem {
    /// It is empty, or has an empty component (`a//b`, a trailing `/`).
    #[error("the path is empty or has an empty part")]
    Empty,
    /// It starts at the root.
    #[error("the path is absolute")]
    Absolute,
    /// It has a `.` or `..` component.
    #[error("the path has a . or .. part")]
    Relative,
    /// It reaches into `.git`.
    #[error("the path reaches into .git")]
    GitDir,
    /// A component starts with `-`.
    #[error("a part of the path starts with -")]
    Dash,
    /// It holds a backslash or a NUL.
    #[error("the path holds a backslash or a NUL")]
    Character,
    /// It is longer than [`RepoPath::MAX_LEN`] bytes.
    #[error("the path is too long")]
    TooLong,
}

impl RepoPath {
    /// The longest path accepted, in bytes: well past any real one, short
    /// of what a filesystem refuses.
    pub const MAX_LEN: usize = 4096;

    /// `text` as a path, if it is one.
    ///
    /// # Errors
    ///
    /// The first [`PathProblem`] found.
    pub fn parse(text: &str) -> Result<Self, PathProblem> {
        if text.len() > Self::MAX_LEN {
            return Err(PathProblem::TooLong);
        }
        if text.starts_with('/') {
            return Err(PathProblem::Absolute);
        }
        if text.contains(['\\', '\0']) {
            return Err(PathProblem::Character);
        }
        for part in text.split('/') {
            match part {
                "" => return Err(PathProblem::Empty),
                "." | ".." => return Err(PathProblem::Relative),
                ".git" => return Err(PathProblem::GitDir),
                part if part.starts_with('-') => return Err(PathProblem::Dash),
                _ => {}
            }
        }
        Ok(Self(text.to_owned()))
    }

    /// The path as text.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// Its last component.
    #[must_use]
    pub fn file_name(&self) -> &str {
        self.0.rsplit('/').next().unwrap_or(&self.0)
    }

    /// The directory it is in; `None` at the worktree's root.
    #[must_use]
    pub fn parent(&self) -> Option<Self> {
        self.0
            .rsplit_once('/')
            .map(|(parent, _)| Self(parent.to_owned()))
    }

    /// `name` inside this directory.
    ///
    /// # Errors
    ///
    /// What [`RepoPath::parse`] finds wrong with the result.
    pub fn join(&self, name: &str) -> Result<Self, PathProblem> {
        Self::parse(&format!("{}/{name}", self.0))
    }
}

impl fmt::Display for RepoPath {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::str::FromStr for RepoPath {
    type Err = PathProblem;

    fn from_str(text: &str) -> Result<Self, Self::Err> {
        Self::parse(text)
    }
}

impl Serialize for RepoPath {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(&self.0)
    }
}

impl<'de> Deserialize<'de> for RepoPath {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let text = String::deserialize(deserializer)?;
        Self::parse(&text).map_err(serde::de::Error::custom)
    }
}

#[cfg(test)]
mod tests {
    use super::{PathProblem, RepoPath};

    #[test]
    fn a_relative_path_is_taken_as_it_is() {
        let path = RepoPath::parse("src/lib.rs").unwrap();

        assert_eq!(path.as_str(), "src/lib.rs");
        assert_eq!(path.file_name(), "lib.rs");
        assert_eq!(path.parent().unwrap().as_str(), "src");
        assert_eq!(RepoPath::parse("a").unwrap().parent(), None);
    }

    #[test]
    fn every_way_out_of_the_worktree_is_refused() {
        let refused = [
            ("", PathProblem::Empty),
            ("a//b", PathProblem::Empty),
            ("a/", PathProblem::Empty),
            ("/etc/passwd", PathProblem::Absolute),
            ("../x", PathProblem::Relative),
            ("a/./b", PathProblem::Relative),
            (".git/config", PathProblem::GitDir),
            ("sub/.git/HEAD", PathProblem::GitDir),
            ("-rf", PathProblem::Dash),
            ("a/--x", PathProblem::Dash),
            ("a\\b", PathProblem::Character),
            ("a\0b", PathProblem::Character),
        ];
        for (text, problem) in refused {
            assert_eq!(RepoPath::parse(text), Err(problem), "{text:?}");
        }
        assert_eq!(
            RepoPath::parse(&"a".repeat(RepoPath::MAX_LEN + 1)),
            Err(PathProblem::TooLong)
        );
    }

    #[test]
    fn dotfiles_and_gitignore_are_paths() {
        for text in [
            ".env",
            ".github/workflows/ci.yml",
            "a/.gitignore",
            ".gitx",
            "C:x",
        ] {
            assert!(RepoPath::parse(text).is_ok(), "{text}");
        }
    }

    #[test]
    fn it_is_written_as_its_text_and_checked_when_read() {
        let path = RepoPath::parse("a b/c.md").unwrap();

        assert_eq!(serde_json::to_string(&path).unwrap(), "\"a b/c.md\"");
        assert!(serde_json::from_str::<RepoPath>("\"../x\"").is_err());
    }
}
