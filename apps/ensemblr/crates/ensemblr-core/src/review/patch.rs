//! A diff as patch text: what an agent reads through phase 12's
//! `ensemblr_get_workspace_diff`, and what "Attach diff to chat" stores
//! (Builder A). Every read is capped at [`AGENT_BUDGET`] characters: a
//! whole-workspace read cuts on whole-file boundaries only and names the
//! files it left out, a one-file read cuts at a hunk boundary (Ensemblr 0.2
//! `agent-control.md` §Reviewing the diff).

use std::fmt::Write as _;

use super::ChangeStatus;
use super::hunks::HunkSpan;
use super::rows::{self, CONTEXT, Expanded, Row};
use crate::RepoPath;

/// The most characters one read gives an agent.
pub const AGENT_BUDGET: usize = 32_000;

/// One file's patch text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FilePatch {
    /// `diff --git` headers, then its hunks.
    pub text: String,
    /// Whether hunks were left off to fit the budget.
    pub cut: bool,
}

/// `path`'s patch from its `old` and `new` texts and their `hunks`, with
/// [`super::rows::CONTEXT`] lines of context, cut at a hunk boundary to fit
/// in `budget` characters.
#[must_use]
pub fn file_patch(
    path: &RepoPath,
    status: &ChangeStatus,
    hunks: &[HunkSpan],
    (old, new): (&str, &str),
    budget: usize,
) -> FilePatch {
    let mut text = header(path, status, !hunks.is_empty());
    let open = (unterminated(old), unterminated(new));
    // Split on `\n` alone: a `\r` before it is the file's, and git's.
    let (old, new): (Vec<&str>, Vec<&str>) = (
        old.split_terminator('\n').collect(),
        new.split_terminator('\n').collect(),
    );
    let len = |lines: &[&str]| u32::try_from(lines.len()).unwrap_or(u32::MAX);
    let rows = rows::unified(hunks, len(&old), len(&new), CONTEXT, &Expanded::default());
    let mut used = text.chars().count();
    for group in rows
        .split(|row| matches!(row, Row::Gap { .. }))
        .filter(|group| !group.is_empty())
    {
        let hunk = hunk_text(group, (&old, &new), open);
        used += hunk.chars().count();
        if used > budget {
            return FilePatch { text, cut: true };
        }
        text.push_str(&hunk);
    }
    FilePatch { text, cut: false }
}

/// The `diff --git` lines, and `---`/`+++` when there are hunks.
fn header(path: &RepoPath, status: &ChangeStatus, hunks: bool) -> String {
    let from = match status {
        ChangeStatus::Renamed { from } => from,
        _ => path,
    };
    let (from, path) = (from.as_str(), path.as_str());
    let mut text = format!(
        "diff --git {} {}\n",
        git_name("a/", from),
        git_name("b/", path)
    );
    match status {
        // `git apply` needs a mode here, and an empty file has nothing else.
        // shortcut: the mode isn't known here, so an executable applies as a
        // plain file; carry the file's mode to the patch to keep it.
        ChangeStatus::Added | ChangeStatus::Untracked => text.push_str("new file mode 100644\n"),
        ChangeStatus::Deleted => text.push_str("deleted file mode 100644\n"),
        ChangeStatus::Renamed { .. } => {
            let _ = write!(
                text,
                "rename from {}\nrename to {}\n",
                git_name("", from),
                git_name("", path)
            );
        }
        ChangeStatus::Modified | ChangeStatus::Conflicted => {}
    }
    if hunks {
        let old = match status {
            ChangeStatus::Added | ChangeStatus::Untracked => "/dev/null".to_owned(),
            _ => git_name("a/", from),
        };
        let new = match status {
            ChangeStatus::Deleted => "/dev/null".to_owned(),
            _ => git_name("b/", path),
        };
        let _ = write!(text, "--- {old}\n+++ {new}\n");
    }
    text
}

/// `prefix` and `path` as git writes a name in a patch header: in C-style
/// quotes when it holds a `"`, a `\` or a control character, which
/// `git apply` would read as a quoted name, a line's end or a name's end.
fn git_name(prefix: &str, path: &str) -> String {
    let name = format!("{prefix}{path}");
    if !name
        .chars()
        .any(|c| matches!(c, '"' | '\\') || c.is_ascii_control())
    {
        return name;
    }
    let mut quoted = String::with_capacity(name.len() + 2);
    quoted.push('"');
    for c in name.chars() {
        match c {
            '"' | '\\' => {
                quoted.push('\\');
                quoted.push(c);
            }
            '\t' => quoted.push_str("\\t"),
            '\n' => quoted.push_str("\\n"),
            '\r' => quoted.push_str("\\r"),
            c if c.is_ascii_control() => {
                let _ = write!(quoted, "\\{:03o}", u32::from(c));
            }
            c => quoted.push(c),
        }
    }
    quoted.push('"');
    quoted
}

/// Whether `text`'s last line has no newline, which git marks.
fn unterminated(text: &str) -> bool {
    !text.is_empty() && !text.ends_with('\n')
}

/// What git writes after a side's last line when it has no newline.
const NO_NEWLINE: &str = "\\ No newline at end of file\n";

/// One `@@` hunk from a run of rows between gaps. A side with no line in
/// it starts at 0, as git writes an empty side. A side's last line without
/// a newline (`open`) is marked as git marks it.
fn hunk_text(rows: &[Row], (old, new): (&[&str], &[&str]), open: (bool, bool)) -> String {
    let last = |lines: &[&str], at: u32, open: bool| {
        open && usize::try_from(at).is_ok_and(|at| at + 1 == lines.len())
    };
    let line = |lines: &[&str], at: u32| -> String {
        usize::try_from(at)
            .ok()
            .and_then(|at| lines.get(at))
            .map_or_else(String::new, |text| (*text).to_owned())
    };
    let (mut body, mut olds, mut news) = (String::new(), Vec::new(), Vec::new());
    for row in rows {
        let (sign, text, marked) = match *row {
            Row::Context { old: at, new: to } => {
                olds.push(at);
                news.push(to);
                (' ', line(old, at), last(old, at, open.0))
            }
            Row::Removed { old: at } => {
                olds.push(at);
                ('-', line(old, at), last(old, at, open.0))
            }
            Row::Added { new: at } => {
                news.push(at);
                ('+', line(new, at), last(new, at, open.1))
            }
            Row::Gap { .. } => continue,
        };
        let _ = writeln!(body, "{sign}{text}");
        if marked {
            body.push_str(NO_NEWLINE);
        }
    }
    let start = |lines: &[u32]| lines.first().map_or(0, |first| first + 1);
    format!(
        "@@ -{},{} +{},{} @@\n{body}",
        start(&olds),
        olds.len(),
        start(&news),
        news.len()
    )
}

#[cfg(test)]
mod tests {
    use super::{FilePatch, file_patch};
    use crate::RepoPath;
    use crate::review::ChangeStatus;
    use crate::review::hunks::HunkSpan;

    fn path(text: &str) -> RepoPath {
        RepoPath::parse(text).unwrap()
    }

    #[test]
    fn a_patch_has_git_headers_and_hunks_with_three_lines_of_context() {
        let old = "1\n2\n3\n4\n5\n6\n7\n8\n";
        let new = "1\n2\n3\n4\nfive\n6\n7\n8\n";
        let hunks = [HunkSpan {
            old: 4..5,
            new: 4..5,
        }];

        let patch = file_patch(
            &path("src/a.rs"),
            &ChangeStatus::Modified,
            &hunks,
            (old, new),
            usize::MAX,
        );

        assert_eq!(
            patch,
            FilePatch {
                text: "diff --git a/src/a.rs b/src/a.rs\n--- a/src/a.rs\n+++ b/src/a.rs\n\
                       @@ -2,7 +2,7 @@\n 2\n 3\n 4\n-5\n+five\n 6\n 7\n 8\n"
                    .to_owned(),
                cut: false,
            }
        );
    }

    #[test]
    fn a_new_file_starts_its_old_side_at_zero_and_a_rename_says_so() {
        let added = file_patch(
            &path("n.txt"),
            &ChangeStatus::Untracked,
            &[HunkSpan {
                old: 0..0,
                new: 0..1,
            }],
            ("", "hi\n"),
            usize::MAX,
        );
        assert_eq!(
            added.text,
            "diff --git a/n.txt b/n.txt\nnew file mode 100644\n--- /dev/null\n+++ b/n.txt\n@@ -0,0 +1,1 @@\n+hi\n"
        );

        let renamed = file_patch(
            &path("b.txt"),
            &ChangeStatus::Renamed {
                from: path("a.txt"),
            },
            &[],
            ("same\n", "same\n"),
            usize::MAX,
        );
        assert_eq!(
            renamed.text,
            "diff --git a/a.txt b/b.txt\nrename from a.txt\nrename to b.txt\n"
        );
    }

    #[test]
    fn a_path_with_a_quote_or_control_character_is_quoted_as_git_quotes_it() {
        let modified = file_patch(
            &path("a\"b\tc\nd\u{1}"),
            &ChangeStatus::Modified,
            &[HunkSpan {
                old: 0..1,
                new: 0..1,
            }],
            ("x\n", "y\n"),
            usize::MAX,
        );
        let name = |prefix: &str| format!("\"{prefix}a\\\"b\\tc\\nd\\001\"");
        assert_eq!(
            modified.text,
            format!(
                "diff --git {} {}\n--- {}\n+++ {}\n@@ -1,1 +1,1 @@\n-x\n+y\n",
                name("a/"),
                name("b/"),
                name("a/"),
                name("b/")
            )
        );

        let renamed = file_patch(
            &path("plain é"),
            &ChangeStatus::Renamed {
                from: path("old\nname"),
            },
            &[],
            ("", ""),
            usize::MAX,
        );
        assert_eq!(
            renamed.text,
            "diff --git \"a/old\\nname\" b/plain é\nrename from \"old\\nname\"\nrename to plain é\n"
        );
    }

    #[test]
    fn an_empty_file_added_or_deleted_is_its_header_with_a_mode() {
        let patch = |status| file_patch(&path("e"), &status, &[], ("", ""), usize::MAX).text;

        assert_eq!(
            patch(ChangeStatus::Added),
            "diff --git a/e b/e\nnew file mode 100644\n"
        );
        assert_eq!(
            patch(ChangeStatus::Deleted),
            "diff --git a/e b/e\ndeleted file mode 100644\n"
        );
    }

    #[test]
    fn a_last_line_without_a_newline_is_marked_and_a_carriage_return_kept() {
        let patch = file_patch(
            &path("a.json"),
            &ChangeStatus::Modified,
            &[HunkSpan {
                old: 1..2,
                new: 1..2,
            }],
            ("a\r\nb", "a\r\nc\n"),
            usize::MAX,
        );

        assert!(
            patch
                .text
                .ends_with("@@ -1,2 +1,2 @@\n a\r\n-b\n\\ No newline at end of file\n+c\n"),
            "{}",
            patch.text
        );
    }

    #[test]
    fn a_patch_over_its_budget_is_cut_at_a_hunk() {
        let old: String = (0..100).map(|line| line.to_string() + "\n").collect();
        let new = old.replace("10\n", "ten\n").replace("80\n", "eighty\n");
        let hunks = [
            HunkSpan {
                old: 10..11,
                new: 10..11,
            },
            HunkSpan {
                old: 80..81,
                new: 80..81,
            },
        ];
        let whole = file_patch(
            &path("n"),
            &ChangeStatus::Modified,
            &hunks,
            (&old, &new),
            usize::MAX,
        );
        let first_hunk = whole.text.find("@@ -78").unwrap();

        let cut = file_patch(
            &path("n"),
            &ChangeStatus::Modified,
            &hunks,
            (&old, &new),
            first_hunk + 5,
        );

        assert!(!whole.cut);
        assert!(cut.cut);
        assert_eq!(cut.text, whole.text[..first_hunk]);
        assert!(cut.text.ends_with("+ten\n 11\n 12\n 13\n"));
    }
}
