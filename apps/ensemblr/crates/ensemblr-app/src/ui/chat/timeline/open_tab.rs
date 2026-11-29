//! Opens tool paths in the appropriate file or diff preview.

use std::path::{Path, PathBuf};

use ensemblr_client::{ChangesProblem, FileRef};
use ensemblr_core::review::{ChangedFile, DiffSource};
use ensemblr_core::{RepoPath, WorkspaceId};
use ensemblr_ui::timeline::actions::TabShown;
use gpui::{App, Entity, Window};

use super::{ignored::repo_path, row};
use crate::state::chat::timeline::SessionTimeline;
use crate::state::review::{Preview, ReviewState};
use crate::ui::chat::attachment::review_of;

/// Opens `path` from `timeline` in the clicked `window` as requested by
/// `shown`. A file preview reveals the requested line, when present.
pub(super) fn open_tool_file(
    timeline: &Entity<SessionTimeline>,
    path: &Path,
    shown: TabShown,
    window: &mut Window,
    cx: &mut App,
) {
    let timeline = timeline.read(cx);
    let (Some(workspace), Some(root)) = (row::workspace(timeline, cx), row::root(timeline, cx))
    else {
        return;
    };
    let child = row::child_root(timeline, cx);
    let path = tool_path(path, child.as_deref().unwrap_or(&root));
    let window = window.window_handle();
    cx.defer(move |cx| {
        let Some(review) = review_of(window, cx) else {
            return;
        };
        let changed = if matches!(shown, TabShown::Change { .. }) {
            changed_file(review.read(cx), workspace, &path, &root)
        } else {
            None
        };
        let (preview, line) =
            tool_tab_preview(workspace, &path, shown, &root, child.as_deref(), changed);
        review.update(cx, |review, cx| match line {
            Some(line) => review.open_at(preview, line, cx),
            None => review.open(preview, cx),
        });
    });
}

/// Returns the root diff source for `path` under `root` in `workspace` if the
/// list shown by `review` confirms the file changed.
pub(super) fn changed_file(
    review: &ReviewState,
    workspace: WorkspaceId,
    path: &Path,
    root: &Path,
) -> Option<DiffSource> {
    let shown = review.shown();
    if shown.workspace != Some(workspace) || review.view().worktree.is_some() {
        return None;
    }
    let changes = shown.changes.as_ref()?;
    let path = repo_path(path, root)?;
    changed_source(&path, changes.source, changes.degraded, &changes.files)
}

/// Returns the diff `source` if `files` confirms `path` changed and
/// `degraded` still allows the list to be used.
fn changed_source(
    path: &RepoPath,
    source: DiffSource,
    degraded: Option<ChangesProblem>,
    files: &[ChangedFile],
) -> Option<DiffSource> {
    if !matches!(source, DiffSource::AllChanges | DiffSource::Uncommitted)
        || !matches!(degraded, None | Some(ChangesProblem::NoBase))
    {
        return None;
    }
    files
        .iter()
        .any(|file| &file.path == path)
        .then_some(source)
}

/// Returns `path` anchored on the Session's `worktree` and normalized lexically.
/// Home paths are returned verbatim for the daemon.
///
/// The `..` components collapse by their text alone, as the daemon's own
/// anchoring does: a `..` after a symlinked folder names the folder's
/// textual parent, not the link target's, and one past `/` stays at `/`.
pub(super) fn tool_path(path: &Path, worktree: &Path) -> PathBuf {
    if path.starts_with("~") {
        path.to_owned()
    } else {
        ensemblr_core::links::lexical(&worktree.join(path))
    }
}

/// Chooses what `shown` opens for the anchored `path` in `workspace`, with
/// its `root`, the Session's `child` folder, and the confirmed diff source `changed`.
/// Returns the preview and the line to reveal when it opens as a file.
fn tool_tab_preview(
    workspace: WorkspaceId,
    path: &Path,
    shown: TabShown,
    root: &Path,
    child: Option<&Path>,
    changed: Option<DiffSource>,
) -> (Preview, Option<u32>) {
    let inside = !path.starts_with("~") && !child.is_some_and(|child| path.starts_with(child));
    let file = if inside && let Some(path) = repo_path(path, root) {
        if matches!(shown, TabShown::Change { .. })
            && let Some(source) = changed
        {
            return (
                Preview::Diff {
                    workspace,
                    source,
                    path,
                },
                None,
            );
        }
        FileRef::Workspace { path }
    } else {
        FileRef::External {
            path: path.to_owned(),
        }
    };
    let line = match shown {
        TabShown::Change { line } | TabShown::File { line } => line,
    };
    (Preview::File { workspace, file }, line)
}

#[cfg(test)]
mod tests {
    use ensemblr_core::review::{ChangeStatus, CommitId};

    use super::*;
    use crate::model::review::changes::testing::file;
    use crate::model::workspaces::testing::workspace_id;

    /// Checks that a changed file opens a diff using the panel's source.
    #[test]
    fn tool_tab_preview_uses_uncommitted_or_no_base_changes() {
        let workspace = workspace_id(1);
        let root = Path::new("/work/root");
        let file = file("src/a.rs", ChangeStatus::Modified, 1, 0);
        for (source, degraded) in [
            (DiffSource::Uncommitted, None),
            (DiffSource::AllChanges, Some(ChangesProblem::NoBase)),
        ] {
            let changed = changed_source(&file.path, source, degraded, std::slice::from_ref(&file));
            let path = root.join("src/a.rs");
            assert_eq!(
                tool_tab_preview(
                    workspace,
                    &path,
                    TabShown::Change { line: None },
                    root,
                    None,
                    changed
                )
                .0,
                Preview::Diff {
                    workspace,
                    source,
                    path: file.path.clone()
                }
            );
        }
    }

    /// Checks that a ranged Read and a diff fallback open the file at the requested line.
    #[test]
    fn a_ranged_read_opens_its_file_preview_at_the_line() {
        let workspace = workspace_id(1);
        let root = Path::new("/work/root");
        let path = root.join("src/a.rs");
        for (shown, changed) in [
            (
                TabShown::File { line: Some(40) },
                Some(DiffSource::AllChanges),
            ),
            (TabShown::Change { line: Some(40) }, None),
        ] {
            assert_eq!(
                tool_tab_preview(workspace, &path, shown, root, None, changed),
                (
                    Preview::File {
                        workspace,
                        file: FileRef::Workspace {
                            path: RepoPath::parse("src/a.rs").unwrap()
                        },
                    },
                    Some(40),
                ),
            );
        }
    }

    /// Checks that historical and unreadable lists cannot confirm a worktree edit.
    #[test]
    fn tool_tab_preview_ignores_commit_and_unreadable_changes() {
        let file = file("src/a.rs", ChangeStatus::Modified, 1, 0);
        for (source, degraded) in [
            (
                DiffSource::Commit {
                    commit: CommitId::from_bytes([1; 20]),
                },
                None,
            ),
            (DiffSource::AllChanges, Some(ChangesProblem::Unreadable)),
        ] {
            assert_eq!(
                changed_source(&file.path, source, degraded, std::slice::from_ref(&file)),
                None
            );
        }
    }

    /// Checks tool-file preview choices for a Workspace and its Child worktree.
    #[test]
    fn tool_tab_preview_follows_the_clicked_path_and_current_changes() {
        let workspace = workspace_id(1);
        let root = Path::new("/work/root");
        let child = Path::new("/work/root/.context/child");
        let path = RepoPath::parse("src/a.rs").unwrap();
        let file = Preview::File {
            workspace,
            file: FileRef::Workspace { path: path.clone() },
        };
        let diff = Preview::Diff {
            workspace,
            source: DiffSource::AllChanges,
            path,
        };
        for (shown, changed, expected) in [
            (
                TabShown::Change { line: None },
                Some(DiffSource::AllChanges),
                &diff,
            ),
            (TabShown::Change { line: None }, None, &file),
            (
                TabShown::File { line: None },
                Some(DiffSource::AllChanges),
                &file,
            ),
        ] {
            for clicked in ["src/a.rs", "/work/root/src/a.rs"] {
                let path = tool_path(Path::new(clicked), root);
                assert_eq!(
                    tool_tab_preview(workspace, &path, shown, root, None, changed).0,
                    *expected
                );
            }
        }

        for (clicked, child, absolute) in [
            (
                "src/a.rs",
                Some(child),
                "/work/root/.context/child/src/a.rs",
            ),
            (
                "/work/root/.context/child/src/a.rs",
                Some(child),
                "/work/root/.context/child/src/a.rs",
            ),
            ("/other/a.rs", None, "/other/a.rs"),
            ("../a.rs", None, "/work/a.rs"),
            ("../../../a.rs", None, "/a.rs"),
            ("~/src/../a.rs", Some(child), "~/src/../a.rs"),
        ] {
            let path = tool_path(Path::new(clicked), child.unwrap_or(root));
            assert_eq!(
                tool_tab_preview(
                    workspace,
                    &path,
                    TabShown::Change { line: None },
                    root,
                    child,
                    Some(DiffSource::AllChanges)
                )
                .0,
                Preview::File {
                    workspace,
                    file: FileRef::External {
                        path: absolute.into()
                    },
                }
            );
        }
    }

    /// Checks that tool paths with dot components open the matching changed file.
    #[test]
    fn tool_tab_preview_matches_changes_after_collapsing_dot_components() {
        let workspace = workspace_id(1);
        let root = Path::new("/work/root");
        let source = DiffSource::AllChanges;
        for (behavior, clicked, expected) in [
            ("relative parent", "src/../README.md", "README.md"),
            (
                "absolute parent",
                "/work/root/src/../README.md",
                "README.md",
            ),
            ("leading current directory", "./src/a.rs", "src/a.rs"),
        ] {
            let file = file(expected, ChangeStatus::Modified, 1, 0);
            let path = tool_path(Path::new(clicked), root);
            assert_eq!(
                path.as_os_str(),
                root.join(expected).as_os_str(),
                "{behavior}"
            );
            let changed = repo_path(&path, root)
                .and_then(|path| changed_source(&path, source, None, std::slice::from_ref(&file)));
            assert_eq!(
                tool_tab_preview(
                    workspace,
                    &path,
                    TabShown::Change { line: None },
                    root,
                    None,
                    changed
                )
                .0,
                Preview::Diff {
                    workspace,
                    source,
                    path: file.path,
                },
                "{behavior}"
            );
        }
    }
}
