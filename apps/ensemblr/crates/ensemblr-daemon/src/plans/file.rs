//! A plan's file: `<worktree>/.context/plans/<YYYYMMDD-HHmm>-<slug>.md`,
//! Ensemblr 0.2's frontmatter keys (ADR 0107) above the Markdown. The
//! first submission names it from its local time and title; each revision
//! rewrites the same file through `files::write_atomic`, so a failed write
//! leaves the last plan whole (Q18).

use std::fs;
use std::io;
use std::path::Path;

use ensemblr_core::plan::{PLAN_DIR, PlanRecord, plan_file_name};
use ensemblr_core::{SessionId, WorkspaceId};

use crate::files::write_atomic;

/// The line that opens and closes the frontmatter.
const FENCE: &str = "---";
/// The frontmatter key the first submission's time is under.
const CREATED: &str = "createdAt: ";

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
    /// The plan.
    pub(super) markdown: &'a str,
}

/// Writes `saved` under `worktree`. Its path, relative to the worktree, and
/// its revision.
pub(super) fn write(worktree: &Path, saved: &Saved<'_>) -> io::Result<(String, u32)> {
    let directory = worktree.join(PLAN_DIR);
    fs::create_dir_all(&directory)?;
    let now = chrono::Local::now();
    let (path, revision) = if let Some(previous) = saved.previous {
        (previous.path.clone(), previous.revision.saturating_add(1))
    } else {
        let stamp = now.format("%Y%m%d-%H%M").to_string();
        let name = plan_file_name(&stamp, saved.title, |name| directory.join(name).exists());
        (format!("{PLAN_DIR}/{name}"), 1)
    };
    let file = worktree.join(&path);
    let updated = now.to_rfc3339();
    let created = fs::read_to_string(&file)
        .ok()
        .and_then(|text| created_at(&text))
        .unwrap_or_else(|| updated.clone());
    let text = format!(
        "{FENCE}\ntitle: {title}\nagentSessionId: {session}\nworkspaceId: {workspace}\n\
         {CREATED}{created}\nupdatedAt: {updated}\nrevision: {revision}\n{FENCE}\n\n{markdown}\n",
        // A JSON string is a YAML one: quotes and colons in a title stay its.
        title = serde_json::Value::from(saved.title),
        session = saved.session,
        workspace = saved.workspace,
        markdown = saved.markdown.trim_end(),
    );
    write_atomic(&file, text.as_bytes())?;
    Ok((path, revision))
}

/// The Markdown of the plan in `file`, without its frontmatter.
pub(super) fn read(file: &Path) -> io::Result<String> {
    let text = fs::read_to_string(file)?;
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
    let mut lines = text.lines();
    if lines.next()? != FENCE {
        return None;
    }
    lines
        .take_while(|line| *line != FENCE)
        .find_map(|line| line.strip_prefix(CREATED))
        .map(str::to_owned)
}

#[cfg(test)]
mod tests {
    use std::fs;

    use ensemblr_core::plan::{PlanRecord, PlanState};
    use ensemblr_core::{SessionId, WorkspaceId};

    use super::{Saved, read, write};

    #[test]
    fn a_revision_rewrites_the_same_file_and_keeps_when_it_began() {
        let worktree = tempfile::tempdir().unwrap();
        let saved = |previous, markdown| Saved {
            title: "Sort: the \"receipts\"",
            session: SessionId::from_uuid(uuid::Uuid::from_u128(1)),
            workspace: WorkspaceId::from_uuid(uuid::Uuid::from_u128(2)),
            previous,
            markdown,
        };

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
        assert_eq!((again, revision, revised), (path, 1, 2));
        assert!(first.contains("title: \"Sort: the \\\"receipts\\\"\"\n"));
        assert!(second.contains("revision: 2\n"));
        let created = |text: &str| {
            text.lines()
                .find(|line| line.starts_with("createdAt"))
                .map(str::to_owned)
        };
        assert_eq!(created(&first), created(&second));
        assert_eq!(read(&file).unwrap(), "# Plan\n\n2. Group.");
    }
}
