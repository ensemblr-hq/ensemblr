//! Session summaries saved in the Workspace: what an agent records with
//! `set_summary`, written to `<worktree>/.context/summaries/<session>.md`
//! so a later chat can attach it, and read back for the composer's
//! "Attach summary" list (`ChatTabRequest::ListSummaries`).
//!
//! One file per Session, overwritten on each `set_summary`. It is named
//! after the Session's id alone: a tab's title changes, and a name built
//! from it would leave the old file behind. Its first lines say what it is:
//!
//! ```text
//! # <title>
//!
//! - Chat tab: <the tab's name>
//! - Session: <id>
//! - Captured: <RFC 3339, UTC>
//!
//! <the summary>
//! ```
//!
//! A file is written to a temporary name beside it and renamed into place,
//! so a reader sees the old summary or the new one. `.context/` is
//! git-ignored (phase 4).

use std::fmt::Write as _;
use std::fs;
use std::io::{self, Read as _};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use chrono::{DateTime, SecondsFormat, Utc};
use ensemblr_core::{SessionId, WorkspaceId};
use ensemblr_protocol::{Failure, SavedSummary};

use crate::context_files::{dir_inside, open_plain};
use crate::files::write_atomic;
use crate::shared::Shared;

/// The most of a file [`read`] looks at: its header is all it needs.
const HEAD_BYTES: u64 = 16 * 1024;

const SESSION_FIELD: &str = "- Session: ";
const CAPTURED_FIELD: &str = "- Captured: ";

/// Where summaries live, relative to the worktree.
fn directory() -> PathBuf {
    Path::new(".context").join("summaries")
}

/// Where `session`'s summary is saved, relative to the worktree.
pub(crate) fn relative_path(session: SessionId) -> PathBuf {
    directory().join(format!("{session}.md"))
}

/// What one saved summary holds.
#[derive(Debug, Clone)]
pub(crate) struct Capture<'a> {
    pub(crate) session: SessionId,
    /// Its chat tab's name, when it has one.
    pub(crate) tab: Option<&'a str>,
    pub(crate) title: &'a str,
    pub(crate) text: &'a str,
    pub(crate) at: DateTime<Utc>,
}

/// `capture` as the file's Markdown.
fn render(capture: &Capture<'_>) -> String {
    let title = one_line(capture.title);
    let title = if title.is_empty() {
        "Summary".to_owned()
    } else {
        title
    };
    let tab = capture.tab.map(one_line).filter(|tab| !tab.is_empty());
    let mut out = format!("# {title}\n\n");
    if let Some(tab) = tab {
        let _ = writeln!(out, "- Chat tab: {tab}");
    }
    let _ = writeln!(out, "{SESSION_FIELD}{}", capture.session);
    let _ = writeln!(
        out,
        "{CAPTURED_FIELD}{}\n",
        capture.at.to_rfc3339_opts(SecondsFormat::Secs, true)
    );
    out.push_str(capture.text.trim());
    out.push('\n');
    out
}

/// `text` on one line, its line breaks spaces.
fn one_line(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Saves `capture` in `worktree`, replacing the Session's last; the
/// path written, relative to the worktree.
///
/// # Errors
///
/// The I/O error that stopped it; nothing half-written stays in place.
pub(crate) fn save(worktree: &Path, capture: &Capture<'_>) -> io::Result<PathBuf> {
    let relative = relative_path(capture.session);
    let path = worktree.join(&relative);
    // `.context/` is the agent's to write: never enter it through a link.
    dir_inside(worktree, &directory(), 0o755)?;
    write_atomic(&path, render(capture).as_bytes())?;
    Ok(relative)
}

/// What a summary file's header says.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
struct Header {
    title: Option<String>,
    session: Option<SessionId>,
    /// Milliseconds since the Unix epoch.
    captured: Option<i64>,
}

/// Reads the header of a summary file's `text`: its first `# ` line, and
/// the first `- Session:` and `- Captured:` lines.
fn parse(text: &str) -> Header {
    let mut header = Header::default();
    for line in text.lines() {
        let line = line.trim_end();
        if header.title.is_none()
            && let Some(title) = line.strip_prefix("# ")
        {
            let title = title.trim();
            if !title.is_empty() {
                header.title = Some(title.to_owned());
            }
        } else if header.session.is_none()
            && let Some(id) = line.strip_prefix(SESSION_FIELD)
        {
            header.session = id.trim().trim_matches('`').parse().ok();
        } else if header.captured.is_none()
            && let Some(at) = line.strip_prefix(CAPTURED_FIELD)
        {
            header.captured = DateTime::parse_from_rfc3339(at.trim())
                .ok()
                .map(|at| at.timestamp_millis());
        }
    }
    header
}

/// Every summary saved in `worktree`, newest first; none when the folder
/// isn't there. A file that can't be read is left out.
pub(crate) fn read_all(worktree: &Path) -> Vec<SavedSummary> {
    // The agent can make the folder, or `.context/`, a link out of the worktree.
    let inside = |folder: PathBuf| {
        if folder.starts_with(fs::canonicalize(worktree)?) {
            fs::read_dir(folder)
        } else {
            Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "the summaries folder leads out of the worktree",
            ))
        }
    };
    let entries = match fs::canonicalize(worktree.join(directory())).and_then(inside) {
        Ok(entries) => entries,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Vec::new(),
        Err(error) => {
            tracing::warn!(%error, worktree = %worktree.display(), "couldn't list saved summaries");
            return Vec::new();
        }
    };
    let mut summaries: Vec<SavedSummary> = entries
        .filter_map(Result::ok)
        .filter_map(|entry| read(&entry.path()))
        .collect();
    summaries.sort_by(|a, b| {
        b.captured_at
            .cmp(&a.captured_at)
            .then_with(|| a.path.cmp(&b.path))
    });
    summaries
}

/// The summary in the file at `path`, if it is a readable `.md` file.
fn read(path: &Path) -> Option<SavedSummary> {
    if path.extension().is_none_or(|extension| extension != "md") {
        return None;
    }
    // The agent writes in this folder: a planted pipe or link reads as nothing.
    let file = open_plain(path).ok()?;
    let metadata = file.metadata().ok()?;
    let mut head = Vec::new();
    file.take(HEAD_BYTES).read_to_end(&mut head).ok()?;
    let header = parse(&String::from_utf8_lossy(&head));
    let name = path.file_name()?;
    let captured_at = header.captured.unwrap_or_else(|| {
        metadata.modified().map_or(0, |modified| {
            DateTime::<Utc>::from(modified).timestamp_millis()
        })
    });
    let title = header.title.unwrap_or_else(|| {
        Path::new(name)
            .file_stem()
            .map(|stem| stem.to_string_lossy().into_owned())
            .unwrap_or_default()
    });
    Some(SavedSummary {
        session: header.session,
        title,
        captured_at,
        path: directory().join(name),
    })
}

/// `workspace`'s saved summaries, newest first, off the async runtime's
/// threads. A Workspace whose worktree is gone has none.
///
/// # Errors
///
/// `unknown_workspace`.
pub(crate) async fn list(
    shared: &Arc<Shared>,
    workspace: WorkspaceId,
) -> Result<Vec<SavedSummary>, Failure> {
    let worktree = shared
        .state
        .records()
        .workspaces
        .get(&workspace)
        .map(|entry| entry.place.path.clone())
        .ok_or(Failure::UnknownWorkspace { workspace })?;
    tokio::task::spawn_blocking(move || read_all(&worktree))
        .await
        .map_err(|error| {
            tracing::warn!(%error, "reading saved summaries failed");
            Failure::Internal
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn session(n: u8) -> SessionId {
        format!("00000000-0000-0000-0000-0000000000{n:02x}")
            .parse()
            .unwrap()
    }

    fn at(text: &str) -> DateTime<Utc> {
        DateTime::parse_from_rfc3339(text).unwrap().to_utc()
    }

    #[test]
    fn a_saved_summary_reads_back_with_its_title_session_and_time() {
        let temp = tempfile::tempdir().unwrap();
        let capture = Capture {
            session: session(1),
            tab: Some("Fix\nthe parser"),
            title: "Parser fixed",
            text: "Rewrote the lexer.\n",
            at: at("2026-11-11T17:00:00Z"),
        };
        let path = save(temp.path(), &capture).unwrap();
        assert_eq!(path, relative_path(session(1)));
        let written = fs::read_to_string(temp.path().join(&path)).unwrap();
        assert!(written.starts_with("# Parser fixed\n\n- Chat tab: Fix the parser\n"));
        assert!(written.ends_with("Rewrote the lexer.\n"));
        let summaries = read_all(temp.path());
        assert_eq!(
            summaries,
            vec![SavedSummary {
                session: Some(session(1)),
                title: "Parser fixed".to_owned(),
                captured_at: at("2026-11-11T17:00:00Z").timestamp_millis(),
                path,
            }]
        );
    }

    #[test]
    fn a_summaries_folder_that_is_a_link_leaves_the_folder_it_points_at_unchanged() {
        let temp = tempfile::tempdir().unwrap();
        let outside = tempfile::tempdir().unwrap();
        fs::create_dir_all(temp.path().join(".context")).unwrap();
        std::os::unix::fs::symlink(outside.path(), temp.path().join(directory())).unwrap();
        let capture = Capture {
            session: session(1),
            tab: None,
            title: "First",
            text: "one",
            at: at("2026-11-11T17:00:00Z"),
        };

        assert!(save(temp.path(), &capture).is_err());

        assert_eq!(fs::read_dir(outside.path()).unwrap().count(), 0);
    }

    #[test]
    fn saving_again_replaces_the_sessions_summary() {
        let temp = tempfile::tempdir().unwrap();
        let mut capture = Capture {
            session: session(1),
            tab: None,
            title: "First",
            text: "one",
            at: at("2026-11-11T17:00:00Z"),
        };
        save(temp.path(), &capture).unwrap();
        capture.title = "Second";
        save(temp.path(), &capture).unwrap();
        let summaries = read_all(temp.path());
        assert_eq!(summaries.len(), 1);
        assert_eq!(summaries[0].title, "Second");
    }

    #[test]
    fn summaries_list_newest_first_and_skip_other_files() {
        let temp = tempfile::tempdir().unwrap();
        for (n, time) in [(1, "2026-11-10T09:00:00Z"), (2, "2026-11-11T09:00:00Z")] {
            let capture = Capture {
                session: session(n),
                tab: None,
                title: "t",
                text: "x",
                at: at(time),
            };
            save(temp.path(), &capture).unwrap();
        }
        fs::write(temp.path().join(directory()).join("notes.txt"), "no").unwrap();
        let sessions: Vec<_> = read_all(temp.path())
            .into_iter()
            .map(|summary| summary.session)
            .collect();
        assert_eq!(sessions, vec![Some(session(2)), Some(session(1))]);
    }

    #[test]
    fn a_hand_written_file_takes_its_name_as_title() {
        let temp = tempfile::tempdir().unwrap();
        fs::create_dir_all(temp.path().join(directory())).unwrap();
        fs::write(
            temp.path().join(directory()).join("notes.md"),
            "plain text\n",
        )
        .unwrap();
        let summaries = read_all(temp.path());
        assert_eq!(summaries.len(), 1);
        assert_eq!(summaries[0].title, "notes");
        assert_eq!(summaries[0].session, None);
    }

    #[test]
    fn a_planted_pipe_or_link_is_left_out_without_waiting() {
        let temp = tempfile::tempdir().unwrap();
        let outside = tempfile::tempdir().unwrap();
        let folder = temp.path().join(directory());
        fs::create_dir_all(&folder).unwrap();
        let made = std::process::Command::new("mkfifo")
            .arg(folder.join("pipe.md"))
            .status()
            .unwrap();
        assert!(made.success());
        fs::write(outside.path().join("secret.md"), "# Secret\n").unwrap();
        std::os::unix::fs::symlink(outside.path().join("secret.md"), folder.join("link.md"))
            .unwrap();
        assert_eq!(read_all(temp.path()), Vec::new());
    }

    #[test]
    fn a_summaries_folder_that_links_out_of_the_worktree_lists_none() {
        let temp = tempfile::tempdir().unwrap();
        let outside = tempfile::tempdir().unwrap();
        fs::create_dir_all(temp.path().join(".context")).unwrap();
        fs::write(outside.path().join("secret.md"), "# Secret\n").unwrap();
        std::os::unix::fs::symlink(outside.path(), temp.path().join(directory())).unwrap();

        assert_eq!(read_all(temp.path()), Vec::new());
    }

    #[test]
    fn a_worktree_without_summaries_lists_none() {
        let temp = tempfile::tempdir().unwrap();
        assert_eq!(read_all(temp.path()), Vec::new());
    }
}
