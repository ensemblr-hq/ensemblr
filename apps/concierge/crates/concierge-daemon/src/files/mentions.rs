//! The files a user's message mentions with "@", read back from its text
//! the way the composer writes them (ADR 0059).
//!
//! The composer inserts a file's path after "@" at the start of the text or
//! after whitespace: relative to the Task's working directory when inside
//! it, absolute otherwise, in double quotes when it has whitespace
//! or starts with one (`search::mention`), where `\\` is a backslash and
//! `\"` a quote the name holds. Reading one back takes the quoted text
//! whole, or
//! the word up to the next whitespace; a word that names no file is tried
//! again without the punctuation that ends it, so "@notes.md," finds
//! `notes.md`. An "@" inside a word, as in an email address, mentions
//! nothing.

use std::borrow::Cow;
use std::fs;
use std::path::{Path, PathBuf};

/// The most mentions one message keeps; the rest aren't looked for.
const MAX_MENTIONS: usize = 32;

/// What can end a mention without being part of it.
const TRAILING: [char; 11] = [',', '.', ';', ':', '!', '?', ')', ']', '}', '\'', '"'];

/// A mention as written: the text after "@", without its quotes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Written<'a> {
    text: &'a str,
    quoted: bool,
}

impl<'a> Written<'a> {
    /// The paths it may mean, most likely first: the text, [`unescaped`] in
    /// one that was quoted, then, for one not in quotes, the
    /// text without the punctuation that ends it.
    fn candidates(self) -> impl Iterator<Item = Cow<'a, str>> {
        let text = if self.quoted {
            unescaped(self.text)
        } else {
            Cow::Borrowed(self.text)
        };
        let trimmed = (!self.quoted)
            .then(|| self.text.trim_end_matches(TRAILING))
            .filter(|trimmed| !trimmed.is_empty() && *trimmed != self.text);
        std::iter::once(text).chain(trimmed.map(Cow::Borrowed))
    }
}

/// `text` from inside quotes with `\\` read as a backslash and `\"` as a
/// quote; a `\` before anything else stays.
fn unescaped(text: &str) -> Cow<'_, str> {
    if !text.contains('\\') {
        return Cow::Borrowed(text);
    }
    let mut read = String::with_capacity(text.len());
    let mut characters = text.chars().peekable();
    while let Some(character) = characters.next() {
        let escaped = (character == '\\')
            .then(|| characters.next_if(|next| matches!(next, '\\' | '"')))
            .flatten();
        read.push(escaped.unwrap_or(character));
    }
    Cow::Owned(read)
}

/// Where the quote that closes `quoted` is: the first `"` with an even run
/// of `\` before it, or `None` when there is none.
fn closing_quote(quoted: &str) -> Option<usize> {
    quoted.match_indices('"').map(|(at, _)| at).find(|&at| {
        let before = quoted.get(..at).unwrap_or_default();
        (before.len() - before.trim_end_matches('\\').len()).is_multiple_of(2)
    })
}

/// The mentions in `text`, in order.
///
/// Every index below is just past an "@", a quote or a mention, so each
/// `get` finds a character boundary.
///
/// What a mention took isn't looked through for another.
pub(crate) fn written(text: &str) -> Vec<Written<'_>> {
    let mut found = Vec::new();
    let mut from = 0;
    while let Some(offset) = text.get(from..).and_then(|rest| rest.find('@')) {
        let at = from + offset;
        from = at + 1;
        if !text
            .get(..at)
            .unwrap_or_default()
            .chars()
            .next_back()
            .is_none_or(char::is_whitespace)
        {
            continue;
        }
        let rest = text.get(from..).unwrap_or_default();
        let mention = if let Some(quoted) = rest.strip_prefix('"') {
            closing_quote(quoted)
                .filter(|&end| end > 0)
                .and_then(|end| quoted.get(..end).map(|text| (text, end + 2)))
                .map(|(text, length)| (Written { text, quoted: true }, length))
        } else {
            let end = rest.find(char::is_whitespace).unwrap_or(rest.len());
            rest.get(..end).filter(|text| !text.is_empty()).map(|text| {
                (
                    Written {
                        text,
                        quoted: false,
                    },
                    end,
                )
            })
        };
        if let Some((mention, length)) = mention {
            found.push(mention);
            from += length;
        }
    }
    found
}

/// The files `text` mentions, resolved against `working_directory`: each
/// an existing regular file that `reaches` lets through, by its path
/// without links, once, in the order mentioned. Blocks on the file system.
pub(crate) fn resolve(
    text: &str,
    working_directory: &Path,
    reaches: impl Fn(&Path) -> bool,
) -> Vec<PathBuf> {
    let mut files: Vec<PathBuf> = Vec::new();
    for mention in written(text).into_iter().take(MAX_MENTIONS) {
        let file = mention.candidates().find_map(|candidate| {
            let path = fs::canonicalize(working_directory.join(candidate.as_ref())).ok()?;
            let is_file = fs::symlink_metadata(&path).is_ok_and(|metadata| metadata.is_file());
            (is_file && reaches(&path)).then_some(path)
        });
        if let Some(file) = file
            && !files.contains(&file)
        {
            files.push(file);
        }
    }
    files
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::{Path, PathBuf};

    use super::{Written, resolve, written};
    use crate::files::search::mention;

    fn texts(text: &str) -> Vec<&str> {
        written(text)
            .into_iter()
            .map(|mention| mention.text)
            .collect()
    }

    fn everything(_: &Path) -> bool {
        true
    }

    #[test]
    fn a_mention_starts_the_text_or_follows_whitespace() {
        assert_eq!(
            texts("@a.md then\t@b.md\nand @c/d.md"),
            ["a.md", "b.md", "c/d.md"]
        );
    }

    #[test]
    fn an_at_sign_inside_a_word_mentions_nothing() {
        assert_eq!(texts("write to me@example.com or a@b"), Vec::<&str>::new());
        assert_eq!(texts("@ alone, and @"), Vec::<&str>::new());
    }

    #[test]
    fn a_quoted_mention_is_taken_whole_with_its_spaces() {
        assert_eq!(
            texts("see @\"My Notes.md\", and @\"Q3 report.pdf\"."),
            ["My Notes.md", "Q3 report.pdf"]
        );
    }

    #[test]
    fn a_quote_left_open_or_empty_mentions_nothing() {
        assert_eq!(texts("@\"never closed"), Vec::<&str>::new());
        assert_eq!(texts("@\"\" there"), Vec::<&str>::new());
    }

    #[test]
    fn a_word_ending_in_punctuation_is_tried_without_it_too() {
        let mention = Written {
            text: "notes.md,",
            quoted: false,
        };
        assert_eq!(
            mention.candidates().collect::<Vec<_>>(),
            ["notes.md,", "notes.md"]
        );
        let quoted = Written {
            text: "a b.md,",
            quoted: true,
        };
        assert_eq!(quoted.candidates().collect::<Vec<_>>(), ["a b.md,"]);
    }

    #[test]
    fn what_the_composer_inserts_reads_back_as_the_same_file() {
        let root = tempfile::tempdir().unwrap();
        let working = fs::canonicalize(root.path()).unwrap().join("scratch");
        let elsewhere = fs::canonicalize(root.path()).unwrap().join("Taxes");
        let files = [
            working.join("notes.md"),
            working.join("deep/dir/Ünïcode ñame.txt"),
            working.join("My Notes.md"),
            elsewhere.join("receipt 2026.pdf"),
            elsewhere.join("plain.csv"),
            working.join("my \"final\" notes.md"),
            working.join("my notes\\"),
            working.join("a \\\"b\\\\ c"),
            working.join("\"draft\".md"),
            working.join("plain\\"),
        ];
        for file in &files {
            fs::create_dir_all(file.parent().unwrap()).unwrap();
            fs::write(file, "").unwrap();
        }

        for file in &files {
            let text = format!("Look at @{}, please.", mention(file, &working));
            assert_eq!(
                resolve(&text, &working, everything),
                std::slice::from_ref(file),
                "{text}"
            );
        }
        let all = files
            .iter()
            .map(|file| format!("@{}", mention(file, &working)))
            .collect::<Vec<_>>()
            .join(" ");
        assert_eq!(resolve(&all, &working, everything), files, "{all}");
    }

    #[test]
    fn only_existing_files_are_kept_once_in_order() {
        let root = tempfile::tempdir().unwrap();
        let working = fs::canonicalize(root.path()).unwrap();
        fs::write(working.join("b.md"), "").unwrap();
        fs::write(working.join("a.md"), "").unwrap();
        fs::create_dir(working.join("folder")).unwrap();

        let found = resolve(
            "@b.md @missing.md @folder @someone @a.md and @b.md again",
            &working,
            everything,
        );

        assert_eq!(found, [working.join("b.md"), working.join("a.md")]);
    }

    #[test]
    fn a_file_the_task_doesnt_reach_is_left_out() {
        let root = tempfile::tempdir().unwrap();
        let working = fs::canonicalize(root.path()).unwrap();
        fs::write(working.join("shown.md"), "").unwrap();
        fs::write(working.join("hidden.md"), "").unwrap();
        let reaches = |path: &Path| path.file_name().is_some_and(|name| name == "shown.md");

        let found = resolve("@shown.md @hidden.md", &working, reaches);

        assert_eq!(found, [working.join("shown.md")]);
    }

    #[test]
    fn a_link_is_kept_as_the_file_it_leads_to_and_judged_there() {
        let root = tempfile::tempdir().unwrap();
        let base = fs::canonicalize(root.path()).unwrap();
        let working = base.join("scratch");
        fs::create_dir(&working).unwrap();
        fs::write(base.join("secret.txt"), "").unwrap();
        std::os::unix::fs::symlink(base.join("secret.txt"), working.join("link.txt")).unwrap();
        let inside = |path: &Path| path.starts_with(&working);

        assert_eq!(
            resolve("@link.txt", &working, everything),
            [base.join("secret.txt")]
        );
        assert_eq!(
            resolve("@link.txt", &working, inside),
            Vec::<PathBuf>::new()
        );
    }
}
