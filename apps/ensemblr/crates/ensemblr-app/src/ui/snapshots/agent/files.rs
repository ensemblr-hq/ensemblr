//! Builder C's scenes (phase 11): at every size, light and dark, both
//! chromes, from fixtures alone: the checkpoint picker, the restore dialog
//! with and without HEAD moved, chips of every kind with the tray and the
//! linked row, the linked row pending with the recents menu open, and the
//! offer to link a folder the Workspace doesn't hold.
//!
//! Each is the Main window on the crowded fixtures with the selected
//! Workspace's chat open, B's rows of every kind above its composer; the
//! dialogs open over it once the window's root exists.

#[cfg(test)]
use std::path::Path;
use std::path::PathBuf;

use ensemblr_client::{
    CheckpointInfo, CheckpointPreview, FileChange, FileStatus, SessionDetail, SessionState,
    SessionSummary, WorkspacesEvent,
};
use ensemblr_core::attachment::{Attachment, AttachmentKind};
use ensemblr_core::checkpoint::TurnId;
use ensemblr_core::message::{Message, Token};
use ensemblr_core::{HarnessId, SessionId, ThinkingLevel};
use ensemblr_ui::snapshots::SIZES;
use ensemblr_ui::title_bar::Chrome;
use gpui::{AnyView, App, AppContext as _, Entity, Window};

use super::super::chat::fixtures::{NOW, kinds, session};
use super::super::fixtures::{self, SELECTED};
use super::super::{Chromes, Scene};
use crate::model::chat::TabKey;
use crate::model::chat::draft::Draft;
use crate::model::workspaces::testing::workspace_id;
use crate::state::agent::files::{Load, Picker, Restore, offer_link, set_recents};
use crate::state::app::{AppState, Feed};
use crate::state::chat::composer::ComposerState;
use crate::state::chat::timeline::SessionTimeline;
use crate::state::layout::Layout;
use crate::ui::agent::files::{open_menu, show_picker, show_restore};
use crate::ui::main_window::MainWindow;

/// Every scene of checkpoints, attachments and linked directories.
pub(super) fn scenes() -> Vec<Scene> {
    let scene = |name, build| Scene {
        name,
        sizes: &SIZES,
        chromes: Chromes::Both,
        build,
    };
    vec![
        scene("checkpoint-picker", picker),
        scene("restore-dialog", restore),
        scene("restore-dialog-head-moved", restore_head_moved),
        scene("composer-every-kind", every_kind),
        scene("composer-linked-recents", linked_recents),
        scene("composer-link-offer", link_offer),
    ]
}

/// A folder under the home folder, so it shows as `~/…` on any machine.
fn home(path: &str) -> PathBuf {
    std::env::var_os("HOME")
        .map_or_else(|| PathBuf::from("/home/you"), PathBuf::from)
        .join(path)
}

/// The open chat's name.
const CHAT: &str = "Restore the dock's height";

/// The prompt of the turn the dialogs restore to before.
const RESTORED: &str = "Make the dock 40% of the window and remember it";

/// The Main window on the crowded fixtures with the selected Workspace's
/// chat open, its draft `draft` and its detail `detail`, B's rows of
/// every kind above the composer; `then` sets the composer up.
fn chat_window(
    draft: Option<Draft>,
    detail: SessionDetail,
    chrome: Chrome,
    window: &mut Window,
    cx: &mut App,
    then: impl FnOnce(&Entity<AppState>, &Entity<ComposerState>, &mut Window, &mut App),
) -> AnyView {
    let mut state = fixtures::crowded();
    let ours = SessionSummary {
        name: Some(CHAT.to_owned()),
        rank: "0001".to_owned(),
        thinking: Some(ThinkingLevel::High),
        ..SessionSummary::new(
            session(),
            workspace_id(SELECTED),
            HarnessId::ClaudeCode,
            Some("claude-opus-4-1".to_owned()),
            SessionState::Idle,
        )
    };
    state.fold(Feed::Event(WorkspacesEvent::SessionsChanged(vec![ours])));
    let open = TabKey::Session(session());
    let chat = state.chat_mut();
    chat.workspaces
        .entry(workspace_id(SELECTED))
        .or_default()
        .active = Some(open);
    if let Some(draft) = draft {
        chat.drafts.insert(open, draft);
    }
    let app = cx.new(|_| state);
    let layout = cx.new(|_| Layout::in_memory());
    let main = cx.new(|cx| MainWindow::new(app.clone(), layout, chrome, window, cx));
    let chat = main.read(cx).chat().clone();
    if let Some(tabs) = chat.read(cx).current().cloned() {
        let timeline =
            cx.new(|_| SessionTimeline::with_rows(session(), kinds(), Vec::new(), Some(detail)));
        tabs.update(cx, |tabs, cx| tabs.show_timeline(timeline, cx));
    }
    chat.update(cx, |chat, cx| chat.build_views(window, cx));
    let composer = chat
        .read(cx)
        .current()
        .and_then(|tabs| tabs.read(cx).composer().cloned());
    if let Some(composer) = composer {
        // The model picker names the model as the other chat scenes do.
        composer.update(cx, |state, _| {
            state.set_catalogue(super::modes::catalogue());
        });
        then(&app, &composer, window, cx);
    }
    main.into()
}

/// Checkpoint `n`'s turn.
fn turn(n: u128) -> TurnId {
    TurnId::from_uuid(uuid::Uuid::from_u128(
        0x0196_0000_0000_7000_8000_0000_0000_0000 + n,
    ))
}

/// A checkpoint of `chat`'s turn, `minutes` ago.
fn checkpoint(
    n: u128,
    chat: Option<SessionId>,
    prompt: &str,
    minutes: i64,
    files: u32,
) -> CheckpointInfo {
    CheckpointInfo {
        turn: turn(n),
        session: chat,
        prompt: prompt.to_owned(),
        at: NOW - minutes * 60_000,
        files: Some(files),
    }
}

/// The Workspace's checkpoints, newest first: the open chat's turns, a
/// backup a restore took, and a closed chat's.
fn checkpoints() -> Vec<CheckpointInfo> {
    let ours = Some(session());
    let closed = Some(SessionId::from_uuid(uuid::Uuid::from_u128(0x0197 << 112)));
    vec![
        checkpoint(
            9,
            ours,
            "Now keep the composer's height when the dock is open too",
            2,
            3,
        ),
        checkpoint(
            8,
            None,
            "Make the dock 40% of the window and remember it",
            9,
            7,
        ),
        checkpoint(7, ours, RESTORED, 14, 4),
        checkpoint(6, ours, "Why does the strip overflow at 960?", 31, 1),
        checkpoint(
            5,
            closed,
            "Rename the layout file's keys to the design note's",
            95,
            12,
        ),
        checkpoint(
            4,
            closed,
            "Add a test that the saved layout survives a restart",
            180,
            2,
        ),
        checkpoint(
            3,
            ours,
            "Start with the dock: it jumps when a terminal opens",
            1_500,
            0,
        ),
        checkpoint(
            2,
            closed,
            "Read docs/gpui.md first and list what applies here",
            4_400,
            0,
        ),
    ]
}

/// The picker over the Workspace's checkpoints.
fn picker(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    chat_window(
        None,
        SessionDetail::default(),
        chrome,
        window,
        cx,
        |app, _, window, cx| {
            let rows = Load::Ready(checkpoints());
            let picker = cx.new(|_| Picker::shown(app.clone(), workspace_id(SELECTED), None, rows));
            // The dialog lives in the window's root, which exists once this returns.
            window.defer(cx, move |window, cx| show_picker(picker, window, cx));
        },
    )
}

/// A file a restore changes.
fn change(path: &str, status: FileStatus) -> FileChange {
    FileChange {
        path: path.to_owned(),
        status,
        lines: None,
    }
}

/// The restore dialog over `preview`.
fn restore_dialog(
    preview: CheckpointPreview,
    can_branch: bool,
    chrome: Chrome,
    window: &mut Window,
    cx: &mut App,
) -> AnyView {
    let prompt = RESTORED.to_owned();
    chat_window(
        None,
        SessionDetail::default(),
        chrome,
        window,
        cx,
        move |app, _, window, cx| {
            let point = (workspace_id(SELECTED), turn(7));
            let restore = cx.new(|_| {
                let mut restore = Restore::shown(
                    app.clone(),
                    point,
                    Some(prompt),
                    can_branch,
                    Load::Ready(preview),
                );
                restore.branch = can_branch;
                restore
            });
            window.defer(cx, move |window, cx| show_restore(restore, window, cx));
        },
    )
}

/// Five files back, HEAD where it was.
fn restore(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    let preview = CheckpointPreview {
        files: vec![
            change(
                "apps/ensemblr/crates/ensemblr-app/src/ui/dock.rs",
                FileStatus::Modified,
            ),
            change(
                "apps/ensemblr/crates/ensemblr-app/src/state/layout.rs",
                FileStatus::Modified,
            ),
            change(
                "apps/ensemblr/crates/ensemblr-app/src/ui/dock/height.rs",
                FileStatus::Untracked,
            ),
            change("docs/plan/ensemblr/design/dock.md", FileStatus::Added),
            change(
                "apps/ensemblr/crates/ensemblr-app/src/ui/dock/old_strip.rs",
                FileStatus::Deleted,
            ),
        ],
        commits_since: 0,
    };
    restore_dialog(preview, false, chrome, window, cx)
}

/// Fourteen files, three commits since, and the branch offered.
fn restore_head_moved(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    let modified = [
        "apps/ensemblr/crates/ensemblr-app/src/ui/dock.rs",
        "apps/ensemblr/crates/ensemblr-app/src/ui/dock/tabs.rs",
        "apps/ensemblr/crates/ensemblr-app/src/ui/dock/terminal.rs",
        "apps/ensemblr/crates/ensemblr-app/src/state/layout.rs",
        "apps/ensemblr/crates/ensemblr-app/src/model/layout.rs",
        "apps/ensemblr/crates/ensemblr-app/src/ui/main_window.rs",
        "apps/ensemblr/crates/ensemblr-app/src/ui/main_window/regions.rs",
        "apps/ensemblr/crates/ensemblr-app/src/ui/snapshots/shell.rs",
        "apps/ensemblr/crates/ensemblr-app/src/strings/dock.rs",
        "docs/plan/ensemblr/design/dock.md",
        "docs/gpui.md",
    ];
    let mut files: Vec<FileChange> = modified
        .into_iter()
        .map(|path| change(path, FileStatus::Modified))
        .collect();
    files.push(change(
        "apps/ensemblr/crates/ensemblr-app/src/ui/dock/height.rs",
        FileStatus::Untracked,
    ));
    files.push(change(
        "apps/ensemblr/crates/ensemblr-app/src/ui/dock/resize.rs",
        FileStatus::Added,
    ));
    files.push(change(
        "apps/ensemblr/crates/ensemblr-app/src/ui/dock/old_strip.rs",
        FileStatus::Deleted,
    ));
    let preview = CheckpointPreview {
        files,
        commits_since: 3,
    };
    restore_dialog(preview, true, chrome, window, cx)
}

/// An attachment `bytes` long at `path`.
fn attachment(kind: AttachmentKind, name: &str, path: &str, preview: Option<&str>) -> Attachment {
    Attachment {
        kind,
        name: name.to_owned(),
        path: PathBuf::from(path),
        bytes: 18_400,
        preview: preview.map(str::to_owned),
    }
}

/// The token over `word` in `text`.
fn token(text: &str, word: &str, attachment: Attachment) -> Token {
    let start = text.find(word).unwrap_or(0);
    let end = start + word.len();
    Token {
        range: u32::try_from(start).unwrap_or(0)..u32::try_from(end).unwrap_or(0),
        attachment,
    }
}

/// A draft with every inline kind in its text and every stored kind in
/// the tray.
fn every_kind_draft() -> Draft {
    let text =
        "Compare layout.rs and shot.png against the docs folder, then fix what the tray shows. ";
    let stored = ".context/attachments/3f9a";
    let message = Message {
        text: text.to_owned(),
        tokens: vec![
            token(
                text,
                "layout.rs",
                attachment(
                    AttachmentKind::File,
                    "layout.rs",
                    "apps/ensemblr/crates/ensemblr-app/src/state/layout.rs",
                    None,
                ),
            ),
            token(
                text,
                "shot.png",
                attachment(
                    AttachmentKind::Image,
                    "shot.png",
                    ".context/attachments/9c1e/shot.png",
                    None,
                ),
            ),
            token(
                text,
                "docs",
                attachment(AttachmentKind::Folder, "docs", "docs", None),
            ),
        ],
        tray: vec![
            attachment(
                AttachmentKind::Text,
                "Pasted text.txt",
                &format!("{stored}/Pasted text.txt"),
                Some(
                    "thread 'main' panicked at src/ui/dock.rs:88:13:\nthe dock's height went below its minimum",
                ),
            ),
            attachment(
                AttachmentKind::TerminalSelection,
                "Run · dev-server",
                &format!("{stored}/Run · dev-server.txt"),
                Some("error[E0599]: no method named `height` found\n  --> src/ui/dock.rs:88:26"),
            ),
            attachment(
                AttachmentKind::Diff,
                "ui-dock.diff.md",
                &format!("{stored}/ui-dock.diff.md"),
                Some("diff --git a/src/ui/dock.rs b/src/ui/dock.rs\n@@ -80,7 +80,9 @@ impl Dock"),
            ),
            attachment(
                AttachmentKind::ReviewThreads,
                "review-threads.md",
                &format!("{stored}/review-threads.md"),
                Some(
                    "3 threads on src/ui/dock.rs\nKeep the height in the layout file, not in the view.",
                ),
            ),
            attachment(
                AttachmentKind::Issue,
                "TSC-341.md",
                &format!("{stored}/TSC-341.md"),
                Some(
                    "TSC-341 The dock jumps when a terminal opens\nSteps: open a Shell, then a run script.",
                ),
            ),
        ],
    };
    Draft {
        cursor: text.len(),
        message,
        ..Draft::default()
    }
}

/// The open chat's linked directories.
fn linked(pending: bool) -> SessionDetail {
    SessionDetail {
        linked: vec![home("code/concierge"), home("notes/ensemblr")],
        links_pending: pending,
        ..SessionDetail::default()
    }
}

/// Chips of every kind, the tray of every stored kind, and the linked row.
fn every_kind(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    chat_window(
        Some(every_kind_draft()),
        linked(false),
        chrome,
        window,
        cx,
        |_, _, _, _| {},
    )
}

/// The linked row waiting for the next send, and the attach menu open
/// with the recent directories, the linked ones ticked.
fn linked_recents(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    chat_window(
        None,
        linked(true),
        chrome,
        window,
        cx,
        |_, composer, window, cx| {
            set_recents(
                vec![
                    home("code/concierge"),
                    home("code/ensemblr-docs"),
                    PathBuf::from("/srv/datasets/checkpoints-q3"),
                    home("notes/ensemblr"),
                    home("Downloads/design-review"),
                ],
                cx,
            );
            open_menu(composer, window, cx);
        },
    )
}

/// A folder outside the Workspace, offered to link.
fn link_offer(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    chat_window(
        None,
        SessionDetail::default(),
        chrome,
        window,
        cx,
        |_, composer, _, cx| {
            offer_link(composer, home("code/ensemblr-docs"), cx);
        },
    )
}

/// Renders this file's scenes alone, as `render_the_ensemblr_app` renders
/// every part's: the quick loop while drawing them.
#[test]
#[ignore = "renders on the GPU into target/ui-snapshots; run with just ui-snapshots"]
fn render_the_files_scenes() {
    use ensemblr_ui::snapshots::{Shot, shoot};
    use ensemblr_ui::theme::Look;
    use gpui::{px, size};
    use gpui_component::ThemeMode;

    let dir =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../../target/ui-snapshots/ensemblr");
    for scene in scenes() {
        for &(size_name, width, height) in scene.sizes {
            for (mode_name, mode) in [("light", ThemeMode::Light), ("dark", ThemeMode::Dark)] {
                for (chrome_name, chrome) in scene.chromes.each() {
                    let name = format!("{}-{size_name}-{mode_name}-{chrome_name}", scene.name);
                    let shot = Shot {
                        name: &name,
                        size: size(px(width), px(height)),
                        mode,
                        chrome,
                    };
                    shoot(&dir, &shot, Look::Ensemblr, |window, cx| {
                        super::super::keys_follow(chrome, cx);
                        let view = (scene.build)(chrome, window, cx);
                        cx.new(|_| super::super::Shown(view))
                    });
                }
            }
        }
    }
}
