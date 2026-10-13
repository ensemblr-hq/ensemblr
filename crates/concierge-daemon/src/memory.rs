//! A Project's Memory: the files Claude Code's auto-memory keeps for the
//! Project's directory, in its entry under `~/.claude/projects` (ADR 0006).
//! The daemon only lists them; Claude Code writes them.

use std::ffi::OsStr;
use std::fs::{self, File, Metadata};
use std::io::Read as _;
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

use concierge_protocol::{MemoryFile, ProjectMemory};

/// The directory inside a Project's Claude Code entry that holds its Memory.
pub(crate) const DIRECTORY_NAME: &str = "memory";

/// The index Claude Code keeps beside the Memory's other files.
const INDEX_NAME: &str = "MEMORY.md";

/// How many files a listing carries.
const MAX_FILES: usize = 200;

/// How much of a file is read to find its front matter.
const FRONT_MATTER_LIMIT: u64 = 4 * 1024;

/// The Memory in `directory`. A directory that isn't there, or can't be
/// read, holds nothing: Claude Code makes it when it first saves something.
pub(crate) fn read(directory: &Path) -> ProjectMemory {
    let mut found: Vec<(PathBuf, Metadata)> = fs::read_dir(directory)
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|entry| {
            let name = entry.file_name().to_string_lossy().into_owned();
            let is_memory = !name.starts_with('.')
                && Path::new(&name)
                    .extension()
                    .is_some_and(|extension| extension.eq_ignore_ascii_case("md"));
            // `metadata` follows links, so a link to a directory is skipped
            // with the directories.
            let metadata = entry.path().metadata().ok().filter(Metadata::is_file)?;
            is_memory.then(|| (entry.path(), metadata))
        })
        .collect();
    found.sort_by_cached_key(|(path, _)| {
        let name = path.file_name().map(OsStr::to_os_string);
        (name.as_deref() != Some(INDEX_NAME.as_ref()), name)
    });
    // Only the files that stay are opened for their descriptions.
    found.truncate(MAX_FILES);
    ProjectMemory {
        directory: directory.to_owned(),
        files: found
            .into_iter()
            .map(|(path, metadata)| MemoryFile {
                description: description_of(&path),
                modified: modified_millis(&metadata),
                path,
            })
            .collect(),
    }
}

/// When `metadata` says its file last changed, in milliseconds since the
/// Unix epoch, or `None` when the file system doesn't say or the time is
/// before the epoch.
pub(crate) fn modified_millis(metadata: &Metadata) -> Option<u64> {
    let since = metadata.modified().ok()?.duration_since(UNIX_EPOCH).ok()?;
    u64::try_from(since.as_millis()).ok()
}

/// The `description:` in the front matter at the top of the file at
/// `path`, if it has one.
fn description_of(path: &Path) -> Option<String> {
    let mut bytes = Vec::new();
    File::open(path)
        .ok()?
        .take(FRONT_MATTER_LIMIT)
        .read_to_end(&mut bytes)
        .ok()?;
    description_in(&String::from_utf8_lossy(&bytes))
}

/// The trimmed, unquoted value of `description:` in `text`'s front matter:
/// a `---` line, `key: value` lines, then `---`. A value written as a block
/// (`>`, `|-` and the like) has no text on its own line, so it has none.
fn description_in(text: &str) -> Option<String> {
    let mut lines = text.strip_prefix('\u{feff}').unwrap_or(text).lines();
    if lines.next()?.trim_end() != "---" {
        return None;
    }
    for line in lines {
        if line.trim_end() == "---" {
            return None;
        }
        let Some(value) = line.strip_prefix("description:") else {
            continue;
        };
        let value = unquoted(value.trim());
        return (!value.is_empty() && !is_block_marker(value)).then(|| value.to_owned());
    }
    None
}

/// `value` without the quotes around it. A quote with no partner at the
/// other end is dropped alone.
fn unquoted(value: &str) -> &str {
    let quotes = ['"', '\''];
    quotes
        .into_iter()
        .find_map(|quote| value.strip_prefix(quote)?.strip_suffix(quote))
        .or_else(|| value.strip_prefix(quotes))
        .or_else(|| value.strip_suffix(quotes))
        .unwrap_or(value)
        .trim()
}

/// Whether `value` is a YAML block scalar header: `>` or `|`, then an
/// optional chomping sign and indentation digit.
fn is_block_marker(value: &str) -> bool {
    value
        .strip_prefix(['>', '|'])
        .is_some_and(|rest| rest.chars().all(|c| matches!(c, '+' | '-' | '0'..='9')))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_description_is_read_from_the_front_matter() {
        let text = "---\nname: tone\ndescription: \"Keep replies short\"\n---\nBody\n";
        assert_eq!(description_in(text).as_deref(), Some("Keep replies short"));
        let single = "---\ndescription:   'Use metric'  \n---\n";
        assert_eq!(description_in(single).as_deref(), Some("Use metric"));
    }

    #[test]
    fn a_byte_order_mark_before_the_front_matter_is_skipped() {
        let text = "\u{feff}---\ndescription: Keep replies short\n---\n";
        assert_eq!(description_in(text).as_deref(), Some("Keep replies short"));
    }

    #[test]
    fn a_quote_with_no_partner_is_dropped() {
        let opening = "---\ndescription: \"Keep replies short\n---\n";
        assert_eq!(
            description_in(opening).as_deref(),
            Some("Keep replies short")
        );
        let closing = "---\ndescription: Use metric'\n---\n";
        assert_eq!(description_in(closing).as_deref(), Some("Use metric"));
    }

    #[test]
    fn a_file_without_a_described_front_matter_has_no_description() {
        for text in [
            "",
            "# Notes\ndescription: not front matter\n",
            "---\nname: tone\n---\ndescription: after it\n",
            "---\ndescription:   \n---\n",
            "---\ndescription: \"\"\n---\n",
            "---\ndescription: never closed",
            "---\ndescription: >\n  folded text\n---\n",
            "---\ndescription: |-\n  literal text\n---\n",
            "---\ndescription: >2+\n  text\n---\n",
            "---\ndescription: \"\n---\n",
        ] {
            let found = description_in(text);
            // An unclosed block still counts for a description it did reach.
            if text.ends_with("never closed") {
                assert_eq!(found.as_deref(), Some("never closed"));
            } else {
                assert_eq!(found, None, "{text:?}");
            }
        }
    }

    #[test]
    fn memory_lists_the_index_first_then_files_by_name() {
        let directory = tempfile::tempdir().unwrap();
        for (name, text) in [
            ("zebra.md", "---\ndescription: Last one\n---\n"),
            ("MEMORY.md", "- [zebra](zebra.md)\n"),
            ("apple.md", "no front matter"),
            ("notes.txt", "not memory"),
            (".hidden.md", "hidden"),
        ] {
            fs::write(directory.path().join(name), text).unwrap();
        }
        fs::create_dir(directory.path().join("nested.md")).unwrap();

        let memory = read(directory.path());

        let names: Vec<_> = memory
            .files
            .iter()
            .filter_map(|file| file.path.file_name()?.to_str())
            .collect();
        assert_eq!(names, ["MEMORY.md", "apple.md", "zebra.md"]);
        assert_eq!(memory.files[0].description, None);
        assert_eq!(memory.files[2].description.as_deref(), Some("Last one"));
        assert!(memory.files.iter().all(|file| file.modified.is_some()));
        assert_eq!(memory.directory, directory.path());
    }

    #[test]
    fn a_missing_memory_directory_lists_nothing_and_keeps_its_path() {
        let directory = tempfile::tempdir().unwrap();
        let missing = directory.path().join("memory");

        let memory = read(&missing);

        assert_eq!(memory.files.len(), 0);
        assert_eq!(memory.directory, missing);
    }

    #[test]
    fn a_long_memory_listing_is_capped() {
        let directory = tempfile::tempdir().unwrap();
        for number in 0..MAX_FILES + 5 {
            fs::write(directory.path().join(format!("file-{number:04}.md")), "x").unwrap();
        }

        assert_eq!(read(directory.path()).files.len(), MAX_FILES);
    }
}
