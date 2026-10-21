//! A Project's Memory: Markdown files every Harness reads and adds to, one
//! per thing remembered, with an index beside them (ADR 0090).

use std::error::Error;
use std::fmt;

/// The index of a Memory: one line per file, which every Task in the
/// Project reads first.
pub const MEMORY_INDEX: &str = "MEMORY.md";

/// The most bytes a Memory file's name has.
pub const MAX_MEMORY_FILE_NAME: usize = 255;

/// The name of a file in a Memory, such as `MEMORY.md` or `tone.md`: one
/// file name, never a path, that ends in `.md` and doesn't start with a
/// dot.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct MemoryFileName(String);

impl MemoryFileName {
    /// Checks `name` and keeps it.
    ///
    /// # Errors
    ///
    /// [`InvalidMemoryFileName`] when `name` is a path, is hidden, has no
    /// `.md` ending, or is over [`MAX_MEMORY_FILE_NAME`].
    pub fn new(name: impl Into<String>) -> Result<Self, InvalidMemoryFileName> {
        let name = name.into();
        let stem = name.len().checked_sub(3).and_then(|end| {
            let ending = name.get(end..)?;
            ending
                .eq_ignore_ascii_case(".md")
                .then(|| name.get(..end))
                .flatten()
        });
        let fits = stem.is_some_and(|stem| !stem.is_empty())
            && name.len() <= MAX_MEMORY_FILE_NAME
            && !name.starts_with('.')
            && !name
                .chars()
                .any(|c| matches!(c, '/' | '\\' | '\0') || c.is_control());
        if fits {
            Ok(Self(name))
        } else {
            Err(InvalidMemoryFileName)
        }
    }

    /// The name as text.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// Whether this is the index, [`MEMORY_INDEX`].
    #[must_use]
    pub fn is_index(&self) -> bool {
        self.0 == MEMORY_INDEX
    }
}

impl fmt::Display for MemoryFileName {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl AsRef<str> for MemoryFileName {
    fn as_ref(&self) -> &str {
        &self.0
    }
}

/// A name that isn't a Memory file's.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct InvalidMemoryFileName;

impl fmt::Display for InvalidMemoryFileName {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(
            "a Memory file is named like `tone.md`: one file name ending in `.md`, not starting \
             with a dot",
        )
    }
}

impl Error for InvalidMemoryFileName {}

/// `index`, the text of a [`MEMORY_INDEX`], without the lines that link to
/// `file`, as `[Title](file)` or `[Title](./file)`, or `None` when no line
/// does. A file that is gone shouldn't stay listed for the next Task.
#[must_use]
pub fn index_without(index: &str, file: &MemoryFileName) -> Option<String> {
    let targets = [format!("]({file})"), format!("](./{file})")];
    let links = |line: &str| targets.iter().any(|target| line.contains(target.as_str()));
    if !index.lines().any(links) {
        return None;
    }
    Some(
        index
            .split_inclusive('\n')
            .filter(|line| !links(line))
            .collect(),
    )
}

#[cfg(test)]
mod tests {
    use super::{InvalidMemoryFileName, MemoryFileName, index_without};

    #[test]
    fn a_memory_file_is_one_markdown_file_name() {
        for good in ["MEMORY.md", "tone.md", "Notes 2026.MD", "é.md"] {
            assert!(MemoryFileName::new(good).is_ok(), "{good}");
        }
        for bad in [
            "",
            ".md",
            ".hidden.md",
            "notes.txt",
            "../up.md",
            "sub/dir.md",
            "back\\slash.md",
            "nul\0.md",
            "line\nbreak.md",
            &format!("{}.md", "x".repeat(253)),
        ] {
            assert_eq!(
                MemoryFileName::new(bad),
                Err(InvalidMemoryFileName),
                "{bad:?}"
            );
        }
        assert!(MemoryFileName::new("MEMORY.md").unwrap().is_index());
        assert!(!MemoryFileName::new("tone.md").unwrap().is_index());
    }

    #[test]
    fn removing_a_file_drops_the_lines_that_link_it() {
        let file = MemoryFileName::new("tone.md").unwrap();
        let index = "# Memory\n- [Tone](tone.md) — keep it short\n- [Units](units.md)\n- [Again](./tone.md)";
        assert_eq!(
            index_without(index, &file).as_deref(),
            Some("# Memory\n- [Units](units.md)\n")
        );
        assert_eq!(index_without("- [Units](units.md)\n", &file), None);
    }

    #[test]
    fn a_file_whose_name_ends_another_is_kept() {
        let file = MemoryFileName::new("tone.md").unwrap();
        assert_eq!(index_without("- [Old tone](old-tone.md)\n", &file), None);
    }
}
