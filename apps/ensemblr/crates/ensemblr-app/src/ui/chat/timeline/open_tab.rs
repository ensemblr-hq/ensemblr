//! Opens tool paths in the appropriate file or diff preview.

use std::path::{Path, PathBuf};

use ensemblr_client::{ChangesProblem, FileRef};
use ensemblr_core::review::{ChangedFile, DiffSource};
use ensemblr_core::{RepoPath, WorkspaceId, WorktreeId};
use ensemblr_ui::timeline::actions::TabShown;
use gpui::{AnyWindowHandle, App, Context, Entity, Window};

use super::{ignored::repo_path, row};
use crate::state::chat::timeline::SessionTimeline;
use crate::state::review::{KeepPreview, Preview, ReviewState};
use crate::ui::chat::attachment::{review_of, worktree_of};

/// Opens `path` from `timeline` in the clicked `window` as requested by
/// `shown`. A file preview reveals the requested line, when present. `cx`
/// reads the timeline and updates the review it opens in.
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
    let session = timeline.session();
    let child = row::child_root(timeline, cx);
    let own = row::app(cx).and_then(|app| worktree_of(app.read(cx), session));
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
        let child = own.zip(child.as_deref());
        let (preview, line) = tool_tab_preview(workspace, &path, shown, &root, child, changed);
        review.update(cx, |review, cx| reveal(review, preview, line, cx));
    });
}

/// Opens `preview` in a tab of `window`'s Main window, showing `line` when
/// there is one: the preview tab, or with `keep` a tab that stays. Deferred
/// past `cx`'s current update, which holds the window.
pub(super) fn show(
    preview: Preview,
    line: Option<u32>,
    keep: bool,
    window: AnyWindowHandle,
    cx: &mut App,
) {
    cx.defer(move |cx| {
        let Some(review) = review_of(window, cx) else {
            return;
        };
        review.update(cx, |review, cx| {
            reveal(review, preview, line, cx);
            if keep {
                cx.emit(KeepPreview);
            }
        });
    });
}

/// Opens `preview` through `review`, showing `line` when there is one. `cx`
/// is the review state's.
fn reveal(
    review: &mut ReviewState,
    preview: Preview,
    line: Option<u32>,
    cx: &mut Context<'_, ReviewState>,
) {
    match line {
        Some(line) => review.open_at(preview, line, cx),
        None => review.open(preview, cx),
    }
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
/// its `root`, the Session's live Child worktree and folder `child`, and the
/// confirmed diff source `changed`, which the root's list alone gives.
/// A file in the child's folder opens in the child, one in the root's in the
/// root, a home path as the Session reads it, and any other outside both as
/// the root's chats open it. Returns the preview and the line to reveal when
/// it opens as a file.
pub(super) fn tool_tab_preview(
    workspace: WorkspaceId,
    path: &Path,
    shown: TabShown,
    root: &Path,
    child: Option<(WorktreeId, &Path)>,
    changed: Option<DiffSource>,
) -> (Preview, Option<u32>) {
    let line = match shown {
        TabShown::Change { line } | TabShown::File { line } => line,
    };
    let own = child.map(|(id, _)| id);
    let in_child = child.and_then(|(_, folder)| repo_path(path, folder));
    let (worktree, file) = if let Some(path) = in_child {
        (own, FileRef::Workspace { path })
    } else if !path.starts_with("~")
        && let Some(path) = repo_path(path, root)
    {
        if matches!(shown, TabShown::Change { .. })
            && let Some(source) = changed
        {
            let worktree = None;
            return (
                Preview::Diff {
                    workspace,
                    source,
                    worktree,
                    path,
                },
                None,
            );
        }
        (None, FileRef::Workspace { path })
    } else {
        let own = own.filter(|_| !path.is_absolute());
        let path = path.to_owned();
        (own, FileRef::External { path })
    };
    let preview = Preview::File {
        workspace,
        worktree,
        file,
    };
    (preview, line)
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
                    worktree: None,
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
                        worktree: None,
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

    /// Checks that a row naming a file outside both worktrees opens the tab the
    /// root's chat opens, and that a home path stays the child's.
    #[test]
    fn only_the_childs_own_paths_open_in_the_child() {
        let workspace = workspace_id(1);
        let root = Path::new("/work/root");
        let id = WorktreeId::from_uuid(uuid::Uuid::from_u128(7));
        let child = Some((id, Path::new("/work/child")));
        let open = |path: &str, child| {
            tool_tab_preview(
                workspace,
                Path::new(path),
                TabShown::File { line: None },
                root,
                child,
                None,
            )
            .0
        };
        assert_eq!(open("/tmp/notes.md", child), open("/tmp/notes.md", None));
        for own in ["/work/child/a.rs", "~/notes.md"] {
            assert!(
                matches!(open(own, child), Preview::File { worktree, .. } if worktree == Some(id)),
                "{own}"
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
            worktree: None,
            workspace,
            file: FileRef::Workspace { path: path.clone() },
        };
        let diff = Preview::Diff {
            worktree: None,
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

        let own = WorktreeId::from_uuid(uuid::Uuid::from_u128(7));
        let outside = |path: &str| FileRef::External { path: path.into() };
        let in_child = FileRef::Workspace {
            path: RepoPath::parse("src/a.rs").unwrap(),
        };
        for (clicked, child, worktree, file) in [
            ("src/a.rs", Some(child), Some(own), in_child.clone()),
            (
                "/work/root/.context/child/src/a.rs",
                Some(child),
                Some(own),
                in_child,
            ),
            ("/other/a.rs", None, None, outside("/other/a.rs")),
            ("../a.rs", None, None, outside("/work/a.rs")),
            ("../../../a.rs", None, None, outside("/a.rs")),
            (
                "~/src/../a.rs",
                Some(child),
                Some(own),
                outside("~/src/../a.rs"),
            ),
        ] {
            let path = tool_path(Path::new(clicked), child.unwrap_or(root));
            assert_eq!(
                tool_tab_preview(
                    workspace,
                    &path,
                    TabShown::Change { line: None },
                    root,
                    child.map(|folder| (own, folder)),
                    Some(DiffSource::AllChanges)
                )
                .0,
                Preview::File {
                    workspace,
                    worktree,
                    file,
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
                    worktree: None,
                    workspace,
                    source,
                    path: file.path,
                },
                "{behavior}"
            );
        }
    }
}
