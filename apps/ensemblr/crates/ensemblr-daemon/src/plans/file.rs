//! A plan's file: `<worktree>/.context/plans/<YYYYMMDD-HHmm>-<slug>.md`,
//! Ensemblr 0.2's frontmatter keys (ADR 0107) above the Markdown. The
//! first submission names it from its local time and title; each revision
//! rewrites the same file through `files::write_atomic`, so a failed write
//! leaves the last plan whole (Q18).

use std::io;
use std::path::Path;

use ensemblr_core::plan::{PLAN_DIR, PLAN_MAX, PlanRecord, plan_file_name};
use ensemblr_core::{SessionId, WorkspaceId};

use crate::context_files::{dir_inside, read_capped};
use crate::files::{read_small_text, write_atomic};

/// The line that opens and closes the frontmatter.
const FENCE: &str = "---";
/// The frontmatter key the first submission's time is under.
const CREATED: &str = "createdAt: ";
/// The frontmatter key the plan's revision is under.
const REVISION: &str = "revision: ";

/// The most a plan's file may hold: `PLAN_MAX` characters at four bytes
/// each, and room for the frontmatter.
const FILE_MAX: u64 = (PLAN_MAX as u64) * 4 + 8192;

/// A plan to save.
pub(super) struct Saved<'a> {
    /// Its title.
    pub(super) title: &'a str,
    /// The Session that submitted it.
    pub(super) session: SessionId,
    /// Its Workspace.
    pub(super) workspace: WorkspaceId,
    /// The plan it revises, if any: its file is rewritten.
    pub(super) previous: Option<&'a PlanRecord>,
    /// Its revision: the Session's count goes on across its plans, so a
    /// revision names one plan.
    pub(super) revision: u32,
    /// The plan.
    pub(super) markdown: &'a str,
}

/// Writes `saved` under `worktree`. Its path, relative to the worktree, and
/// its revision.
///
/// `.context/` is the agent's to write, so the file is reached only by its
/// name inside the plans folder `dir_inside` checked, never through a link
/// or a recorded path that points elsewhere: a revision keeps only its
/// previous file's name. The title is written as a JSON string, which is a
/// YAML one, so its quotes and colons stay its own.
///
/// # Errors
///
/// What checking the folder or writing fails with, or `invalid_input` for
/// a previous path that names no file.
pub(super) fn write(worktree: &Path, saved: &Saved<'_>) -> io::Result<(String, u32)> {
    let directory = dir_inside(worktree, Path::new(PLAN_DIR), 0o755)?;
    let now = chrono::Local::now();
    let revision = saved.revision;
    let name = if let Some(previous) = saved.previous {
        let name = Path::new(&previous.path)
            .file_name()
            .and_then(|name| name.to_str())
            .ok_or_else(|| {
                io::Error::new(io::ErrorKind::InvalidInput, "a plan's path names no file")
            })?;
        name.to_owned()
    } else {
        let stamp = now.format("%Y%m%d-%H%M").to_string();
        plan_file_name(&stamp, saved.title, |name| directory.join(name).exists())
    };
    let path = format!("{PLAN_DIR}/{name}");
    let file = directory.join(&name);
    let updated = now.to_rfc3339();
    let created = read_small_text(&file, FILE_MAX)
        .and_then(|text| created_at(&text))
        .unwrap_or_else(|| updated.clone());
    let text = format!(
        "{FENCE}\ntitle: {title}\nagentSessionId: {session}\nworkspaceId: {workspace}\n\
         {CREATED}{created}\nupdatedAt: {updated}\nrevision: {revision}\n{FENCE}\n\n{markdown}\n",
        title = serde_json::Value::from(saved.title),
        session = saved.session,
        workspace = saved.workspace,
        markdown = saved.markdown.trim_end(),
    );
    write_atomic(&file, text.as_bytes())?;
    Ok((path, revision))
}

/// The Markdown of the plan at `path`, relative to `worktree`, without its
/// frontmatter, which must name `revision` when it names one: a revision
/// written just before the daemon stopped, and never recorded, isn't the
/// plan the record and the user's review stand for. `.context/` is the
/// agent's to write, so the file is never read through a link.
///
/// # Errors
///
/// What reading fails with, `file_too_large`, or `invalid_data` for text
/// that isn't UTF-8 or a file of another revision.
pub(super) fn read(worktree: &Path, path: &str, revision: u32) -> io::Result<String> {
    let name = Path::new(path).file_name().ok_or_else(|| {
        io::Error::new(io::ErrorKind::InvalidInput, "a plan's path names no file")
    })?;
    let file = dir_inside(worktree, Path::new(PLAN_DIR), 0o755)?.join(name);
    let bytes = read_capped(&file, FILE_MAX.saturating_add(1))?;
    if u64::try_from(bytes.len()).unwrap_or(u64::MAX) > FILE_MAX {
        return Err(io::Error::new(
            io::ErrorKind::FileTooLarge,
            format!("{} holds more than {FILE_MAX} bytes", file.display()),
        ));
    }
    let text = String::from_utf8(bytes)
        .map_err(|error| io::Error::new(io::ErrorKind::InvalidData, error))?;
    let held = frontmatter(&text, REVISION).and_then(|value| value.parse::<u32>().ok());
    if held.is_some_and(|held| held != revision) {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            format!("{} holds another revision than {revision}", file.display()),
        ));
    }
    Ok(body(&text).to_owned())
}

/// `text` without its frontmatter.
fn body(text: &str) -> &str {
    text.strip_prefix(FENCE)
        .and_then(|rest| rest.strip_prefix('\n'))
        .and_then(|rest| rest.split_once(&format!("\n{FENCE}\n")))
        .map_or(text, |(_, body)| body.trim_start_matches('\n'))
        .trim_end_matches('\n')
}

/// The `createdAt` a plan's file holds.
fn created_at(text: &str) -> Option<String> {
    frontmatter(text, CREATED).map(str::to_owned)
}

/// The value after `key` (`revision: `, say) in `text`'s frontmatter.
fn frontmatter<'a>(text: &'a str, key: &str) -> Option<&'a str> {
    let mut lines = text.lines();
    if lines.next()? != FENCE {
        return None;
    }
    lines
        .take_while(|line| *line != FENCE)
        .find_map(|line| line.strip_prefix(key))
}

#[cfg(test)]
mod tests {
    use std::fs;

    use ensemblr_core::plan::{PlanRecord, PlanState};
    use ensemblr_core::{SessionId, WorkspaceId};

    use super::{Saved, read, write};

    #[test]
    fn a_revision_rewrites_the_same_file_and_keeps_when_it_began() {
        /// A save of `markdown` that revises `previous`, if any.
        fn saved<'a>(previous: Option<&'a PlanRecord>, markdown: &'a str) -> Saved<'a> {
            Saved {
                title: "Sort: the \"receipts\"",
                session: SessionId::from_uuid(uuid::Uuid::from_u128(1)),
                workspace: WorkspaceId::from_uuid(uuid::Uuid::from_u128(2)),
                previous,
                revision: previous.map_or(1, |previous| previous.revision + 1),
                markdown,
            }
        }

        let worktree = tempfile::tempdir().unwrap();

        let (path, revision) =
            write(worktree.path(), &saved(None, "# Plan\n\n1. Read.\n")).unwrap();
        let file = worktree.path().join(&path);
        let first = fs::read_to_string(&file).unwrap();
        let previous = PlanRecord {
            path: path.clone(),
            title: "Sort".to_owned(),
            revision,
            state: PlanState::Refining,
        };
        let (again, revised) = write(
            worktree.path(),
            &saved(Some(&previous), "# Plan\n\n2. Group."),
        )
        .unwrap();
        let second = fs::read_to_string(&file).unwrap();

        assert!(path.starts_with(".context/plans/") && path.ends_with("-sort-the-receipts.md"));
        assert_eq!((again.as_str(), revision, revised), (path.as_str(), 1, 2));
        assert!(first.contains("title: \"Sort: the \\\"receipts\\\"\"\n"));
        assert!(second.contains("revision: 2\n"));
        let created = |text: &str| {
            text.lines()
                .find(|line| line.starts_with("createdAt"))
                .map(str::to_owned)
        };
        assert_eq!(created(&first), created(&second));
        assert_eq!(
            read(worktree.path(), &again, 2).unwrap(),
            "# Plan\n\n2. Group."
        );
        assert_eq!(
            read(worktree.path(), &again, 1).unwrap_err().kind(),
            std::io::ErrorKind::InvalidData,
            "a revision the record doesn't stand for"
        );
    }

    #[test]
    fn a_fifo_in_place_of_a_saved_plan_is_refused_at_once() {
        let worktree = tempfile::tempdir().unwrap();
        fs::create_dir_all(worktree.path().join(".context/plans")).unwrap();
        let fifo = worktree.path().join(".context/plans/plan.md");
        let made = std::process::Command::new("mkfifo")
            .arg(&fifo)
            .status()
            .unwrap();
        assert!(made.success());

        let error = read(worktree.path(), ".context/plans/plan.md", 1).unwrap_err();

        assert_eq!(error.kind(), std::io::ErrorKind::InvalidInput);
    }

    #[test]
    fn a_saved_plan_replaced_by_a_huge_file_is_refused() {
        let worktree = tempfile::tempdir().unwrap();
        fs::create_dir_all(worktree.path().join(".context/plans")).unwrap();
        let file = worktree.path().join(".context/plans/plan.md");
        fs::write(
            &file,
            vec![b'a'; usize::try_from(super::FILE_MAX).unwrap() + 1],
        )
        .unwrap();

        assert!(read(worktree.path(), ".context/plans/plan.md", 1).is_err());
    }

    #[test]
    fn a_saved_plan_replaced_by_a_link_out_of_the_worktree_is_refused() {
        let worktree = tempfile::tempdir().unwrap();
        let outside = tempfile::tempdir().unwrap();
        fs::write(outside.path().join("secret.md"), "secret").unwrap();
        fs::create_dir_all(worktree.path().join(".context")).unwrap();
        std::os::unix::fs::symlink(outside.path(), worktree.path().join(".context/plans")).unwrap();
        assert!(read(worktree.path(), ".context/plans/secret.md", 1).is_err());

        fs::remove_file(worktree.path().join(".context/plans")).unwrap();
        fs::create_dir_all(worktree.path().join(".context/plans")).unwrap();
        std::os::unix::fs::symlink(
            outside.path().join("secret.md"),
            worktree.path().join(".context/plans/plan.md"),
        )
        .unwrap();
        assert!(read(worktree.path(), ".context/plans/plan.md", 1).is_err());
    }

    #[test]
    fn a_plans_folder_that_is_a_link_leaves_the_folder_it_points_at_unchanged() {
        let worktree = tempfile::tempdir().unwrap();
        let outside = tempfile::tempdir().unwrap();
        fs::create_dir_all(worktree.path().join(".context")).unwrap();
        std::os::unix::fs::symlink(outside.path(), worktree.path().join(".context/plans")).unwrap();
        let saved = Saved {
            title: "Sort",
            session: SessionId::from_uuid(uuid::Uuid::from_u128(1)),
            workspace: WorkspaceId::from_uuid(uuid::Uuid::from_u128(2)),
            previous: None,
            revision: 1,
            markdown: "# Plan",
        };

        assert!(write(worktree.path(), &saved).is_err());

        assert_eq!(fs::read_dir(outside.path()).unwrap().count(), 0);
    }
}
