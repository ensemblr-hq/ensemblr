//! What a file chip does on a click: the composer's attachment tokens and
//! the files a sent or pending prompt carries open their file in a preview
//! tab of the Main window, or bring that tab to the front when it is open
//! (`Previews::open` keeps one tab per preview). A stored paste is a file
//! under the worktree's store, so it opens too. A folder has nothing a
//! preview tab can show: it shows in the file manager instead.

use std::path::{Path, PathBuf};

use ensemblr_client::FileRef;
use ensemblr_core::attachment::AttachmentKind;
use ensemblr_core::{RepoPath, WorkspaceId};
use gpui::{AnyWindowHandle, App, Entity};

use crate::state::app::AppState;
use crate::state::review::{Preview, ReviewState};
use crate::strings::chat::composer as words;
use crate::ui::main_window::MainWindow;

/// What a click on a chip does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ChipClick {
    /// Opens its file in a preview tab.
    Preview,
    /// Shows its folder in the file manager.
    Reveal,
}

impl ChipClick {
    /// What a click on a chip of `kind` does.
    pub(crate) const fn of(kind: AttachmentKind) -> Self {
        match kind {
            AttachmentKind::Folder => Self::Reveal,
            AttachmentKind::File
            | AttachmentKind::Image
            | AttachmentKind::Text
            | AttachmentKind::TerminalSelection
            | AttachmentKind::Diff
            | AttachmentKind::ReviewThreads
            | AttachmentKind::Issue => Self::Preview,
        }
    }

    /// The chip's tooltip: what a click does, naming the file.
    pub(crate) fn tip_text(self, name: &str) -> String {
        match self {
            Self::Preview => words::open_attachment(name),
            Self::Reveal => words::reveal_attachment(name),
        }
    }
}

/// The preview of the file at `path`, as an attachment names it: relative
/// to `workspace`'s worktree, or absolute outside it.
pub(crate) fn preview_of(workspace: WorkspaceId, path: &Path) -> Option<Preview> {
    let file = if path.is_absolute() {
        FileRef::External {
            path: path.to_path_buf(),
        }
    } else {
        FileRef::Workspace {
            path: RepoPath::parse(&path.to_string_lossy()).ok()?,
        }
    };
    Some(Preview::File { workspace, file })
}

/// Does what a click on the chip of `kind` at `path` of `workspace` does,
/// in `window`.
pub(crate) fn click(
    app: &Entity<AppState>,
    (workspace, kind): (WorkspaceId, AttachmentKind),
    path: &Path,
    window: AnyWindowHandle,
    cx: &mut App,
) {
    match ChipClick::of(kind) {
        ChipClick::Preview => open(workspace, path, window, cx),
        ChipClick::Reveal => {
            if let Some(folder) = absolute(app, workspace, path, cx) {
                cx.reveal_path(&folder);
            }
        }
    }
}

/// `path` on disk: as it is when absolute, else under `workspace`'s
/// worktree once its detail came.
fn absolute(
    app: &Entity<AppState>,
    workspace: WorkspaceId,
    path: &Path,
    cx: &App,
) -> Option<PathBuf> {
    if path.is_absolute() {
        return Some(path.to_path_buf());
    }
    let model = app.read(cx).model(workspace)?.clone();
    let root = model.read(cx).detail()?.path.clone();
    Some(root.join(path))
}

/// Opens the file at `path` of `workspace` in a preview tab of `window`'s
/// Main window, or brings its tab to the front.
pub(crate) fn open(workspace: WorkspaceId, path: &Path, window: AnyWindowHandle, cx: &mut App) {
    let Some(preview) = preview_of(workspace, path) else {
        return;
    };
    // Deferred: a click's window is out of reach until its handler returns.
    cx.defer(move |cx| {
        if let Some(review) = review_of(window, cx) {
            review.update(cx, |review, cx| review.open(preview, cx));
        }
    });
}

/// The review state of `window`'s Main window, if it is one.
pub(crate) fn review_of(window: AnyWindowHandle, cx: &mut App) -> Option<Entity<ReviewState>> {
    window
        .update(cx, |root, _, cx| {
            let main = root
                .downcast::<gpui::base::Root>()
                .ok()?
                .read(cx)
                .view()
                .clone();
            Some(
                main.downcast::<MainWindow>()
                    .ok()?
                    .read(cx)
                    .review()
                    .clone(),
            )
        })
        .ok()
        .flatten()
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use ensemblr_client::FileRef;
    use ensemblr_core::WorkspaceId;
    use ensemblr_core::attachment::AttachmentKind;

    use super::{ChipClick, preview_of};
    use crate::state::review::Preview;

    #[test]
    fn a_chip_opens_a_worktree_file_or_one_outside_it() {
        let workspace = WorkspaceId::from_uuid(uuid::Uuid::from_u128(1));
        let stored = preview_of(
            workspace,
            Path::new(".context/attachments/ab/issue-TSC-333.md"),
        );
        assert!(matches!(
            stored,
            Some(Preview::File { file: FileRef::Workspace { path }, .. })
                if path.as_str() == ".context/attachments/ab/issue-TSC-333.md"
        ));
        let outside = preview_of(workspace, Path::new("/tmp/notes.txt"));
        assert!(matches!(
            outside,
            Some(Preview::File { file: FileRef::External { path }, .. })
                if path == Path::new("/tmp/notes.txt")
        ));
    }

    #[test]
    fn a_folder_chip_shows_its_folder_and_every_other_chip_its_file() {
        assert_eq!(ChipClick::of(AttachmentKind::Folder), ChipClick::Reveal);
        for kind in [
            AttachmentKind::File,
            AttachmentKind::Image,
            AttachmentKind::Text,
            AttachmentKind::TerminalSelection,
            AttachmentKind::Diff,
            AttachmentKind::ReviewThreads,
            AttachmentKind::Issue,
        ] {
            assert_eq!(ChipClick::of(kind), ChipClick::Preview, "{kind:?}");
        }
        assert_eq!(
            ChipClick::Preview.tip_text("issue-TSC-333.md"),
            "Open issue-TSC-333.md"
        );
    }
}
