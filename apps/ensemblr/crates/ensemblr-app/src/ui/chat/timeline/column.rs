//! What the shared timeline's presses do in a chat tab: the callbacks of
//! its `Column` (ADR 0131). A line's source says what it stands for
//! (`lines::Source`), so a callback finds it again on the timeline and
//! acts through the timeline, the composer's commands or `AppState`; the
//! components never reach the client themselves.

use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::time::Duration;

use ensemblr_client::{ChangesProblem, FileRef};
use ensemblr_core::attachment::AttachmentKind;
use ensemblr_core::review::{ChangedFile, DiffSource};
use ensemblr_core::timeline::{EntryKind, TimelineSeq};
use ensemblr_core::{RepoPath, WorkspaceId};
use ensemblr_ui::probe::Probe as _;
use ensemblr_ui::timeline::actions::{
    FilePlace, FilesPress, OnChoice, OnFile, OnFiles, OnLine, OpenTab, TabShown, WrapFile,
};
use ensemblr_ui::timeline::{Actions, Changes, Column, Entry, FileAction, Id, Preset, fold_lift};
use gpui::{
    AnyElement, App, ClipboardItem, InteractiveElement as _, IntoElement as _, ParentElement as _,
    SharedString, StatefulInteractiveElement as _, Styled as _, WeakEntity, Window, div,
};

use super::{TimelineView, ignored::repo_path, menu, row, text};
use crate::command::chat::Recover;
use crate::model::chat::failure::{Recovery, mode_of_id};
use crate::model::chat::timeline::lines::Source;
use crate::state::chat::timeline::SessionTimeline;
use crate::state::review::{Preview, ReviewState};
use crate::ui::agent::files::{self, RestorePoint};
use crate::ui::chat::attachment::review_of;
use crate::ui::chat::view::{ChatTabsView, send_recover};
use crate::ui::main_window::MainWindow;

/// How long a copied answer's Copy shows its check.
const COPIED_FOR: Duration = Duration::from_secs(2);

/// The column of `timeline`, shown in `view`.
pub(super) fn column(
    timeline: &WeakEntity<SessionTimeline>,
    view: &WeakEntity<TimelineView>,
) -> Column {
    let actions = Actions {
        toggle: Some(on(timeline, toggle)),
        focus_chat_tab: Some(Rc::new(|id, _, cx| {
            if let Some(app) = row::app(cx) {
                crate::ui::chat::attachment::show_chat(&app, id, cx);
            }
        })),
        details: Some(read_details(view)),
        copy: Some(copy(timeline, view, false)),
        copy_plain: Some(copy(timeline, view, true)),
        branch: Some(on(timeline, |timeline, id, window, cx| {
            if let Some(Source::Entry(seq)) = Source::of(id) {
                menu::branch(timeline, seq, window, cx);
            }
        })),
        restore: Some(on(timeline, restore)),
        recover: Some(recover(timeline, view)),
        act: Some(open_connectors(view)),
        file: Some(file(timeline)),
        open_tab: Some(open_tab(timeline)),
        files: Some(toggle_changes(timeline, view)),
        text: Some(text::drawing(timeline.clone())),
        slot: Some(text::slot(timeline.clone())),
        wrap_file: Some(wrap_file(timeline)),
        ..Actions::default()
    };
    Column::new(Preset::ensemblr(), actions)
}

/// A notice's Open Connectors: opens the Connectors panel of the chat tabs
/// showing `view`.
fn open_connectors(view: &WeakEntity<TimelineView>) -> OnLine {
    let view = view.clone();
    Rc::new(move |_: &Id, window: &mut Window, cx: &mut App| {
        let recover = Recover {
            recovery: Recovery::OpenConnectors,
            turn: 0,
            echo: None,
        };
        send_recover(chat_of(&view, cx).as_ref(), recover, window, cx);
    })
}

/// The chat tabs showing `view`, while both are there.
fn chat_of(view: &WeakEntity<TimelineView>, cx: &App) -> Option<WeakEntity<ChatTabsView>> {
    view.upgrade()
        .and_then(|view| view.read(cx).chat().cloned())
}

/// Opens or folds an opened image read's raw Details, in `view`.
fn read_details(view: &WeakEntity<TimelineView>) -> OnLine {
    let view = view.clone();
    Rc::new(move |id: &Id, _: &mut Window, cx: &mut App| {
        // The view is gone only with its column.
        let _gone = view.update(cx, |view, cx| view.toggle_read_details(id, cx));
    })
}

type Act = fn(&gpui::Entity<SessionTimeline>, &Id, &mut Window, &mut App);

/// A line's action, on `timeline` while it is there.
fn on(timeline: &WeakEntity<SessionTimeline>, act: Act) -> OnLine {
    let timeline = timeline.clone();
    Rc::new(move |id: &Id, window: &mut Window, cx: &mut App| {
        if let Some(timeline) = timeline.upgrade() {
            act(&timeline, id, window, cx);
        }
    })
}

/// Opens or folds what the line shows: an entry, or a settled turn's work.
fn toggle(timeline: &gpui::Entity<SessionTimeline>, id: &Id, _: &mut Window, cx: &mut App) {
    match Source::of(id) {
        Some(Source::Entry(seq)) => timeline.update(cx, |timeline, cx| timeline.toggle(seq, cx)),
        Some(Source::Turn(turn)) => {
            timeline.update(cx, |timeline, cx| timeline.toggle_turn(turn, cx));
        }
        _ => {}
    }
}

/// Returns the handler for a Turn's diff summary in `timeline`. When the
/// user folds it from the end without following, `view` supplies the file
/// count so the list scrolls up and the head lands under the pointer.
fn toggle_changes(
    timeline: &WeakEntity<SessionTimeline>,
    view: &WeakEntity<TimelineView>,
) -> OnFiles {
    let (timeline, view) = (timeline.clone(), view.clone());
    Rc::new(move |id, press, _, cx| {
        let (Some(timeline), Some(Source::Turn(turn))) = (timeline.upgrade(), Source::of(id))
        else {
            return;
        };
        let state = timeline.read(cx);
        let lift = if press == FilesPress::End
            && !state.following()
            && state.shown_changes().contains(&turn)
        {
            view.upgrade().and_then(|view| {
                view.read(cx)
                    .built
                    .lines
                    .iter()
                    .find_map(|line| match &line.entry {
                        Entry::Changes(Changes::Diff { files, .. }) if line.id == *id => {
                            Some(fold_lift(files.len()))
                        }
                        _ => None,
                    })
            })
        } else {
            None
        };
        timeline.update(cx, |timeline, cx| {
            if let Some(lift) = lift {
                timeline.list().scroll_by(-lift);
            }
            timeline.toggle_changes(turn, cx);
        });
    })
}

/// Copies an answer, as its Markdown or as plain text.
fn copy(
    timeline: &WeakEntity<SessionTimeline>,
    view: &WeakEntity<TimelineView>,
    plain: bool,
) -> OnLine {
    let (timeline, view) = (timeline.clone(), view.clone());
    Rc::new(move |id: &Id, _: &mut Window, cx: &mut App| {
        let (Some(timeline), Some(Source::Entry(seq))) = (timeline.upgrade(), Source::of(id))
        else {
            return;
        };
        let Some(text) = answer_of(&timeline, seq, cx) else {
            return;
        };
        let text = if plain {
            ensemblr_ui::timeline::words::plain_text(&text)
        } else {
            text
        };
        cx.write_to_clipboard(ClipboardItem::new_string(text));
        let _gone = view.update(cx, |view, cx| view.copied(seq, COPIED_FOR, cx));
    })
}

/// The Markdown of the answer `seq`.
fn answer_of(
    timeline: &gpui::Entity<SessionTimeline>,
    seq: TimelineSeq,
    cx: &App,
) -> Option<String> {
    let entry = row::entry_of(timeline.read(cx), seq)?;
    match &entry.entry.kind {
        EntryKind::Text { text, .. } => Some(text.clone()),
        _ => None,
    }
}

/// Restores the Checkpoint a settled turn started with.
fn restore(timeline: &gpui::Entity<SessionTimeline>, id: &Id, window: &mut Window, cx: &mut App) {
    let Some(Source::Turn(turn)) = Source::of(id) else {
        return;
    };
    let read = timeline.read(cx);
    let checkpoint = row::prompt_of(read, turn).and_then(|prompt| match &prompt.entry.kind {
        EntryKind::UserPrompt { checkpoint, .. } => *checkpoint,
        _ => None,
    });
    if let (Some(turn), Some(workspace)) = (checkpoint, row::workspace(read, cx)) {
        files::restore_to(RestorePoint { workspace, turn }, window, cx);
    }
}

/// A failure's recovery in `timeline`, shown in `view`: Continue, Retry and
/// Edit prompt go to the composer as `Recover`, through the chat tabs
/// showing `view`; a Permission mode picked from the menu is set through
/// `AppState`.
fn recover(timeline: &WeakEntity<SessionTimeline>, view: &WeakEntity<TimelineView>) -> OnChoice {
    let (timeline, view) = (timeline.clone(), view.clone());
    Rc::new(
        move |id: &Id, choice: &SharedString, window: &mut Window, cx: &mut App| {
            if let (Some(Source::Pending(echo)), Some(recovery)) =
                (Source::of(id), Recovery::of_id(choice))
            {
                let echo = Some(echo);
                let recover = Recover {
                    recovery,
                    turn: 0,
                    echo,
                };
                send_recover(chat_of(&view, cx).as_ref(), recover, window, cx);
                return;
            }
            let (Some(timeline), Some(Source::Entry(seq))) = (timeline.upgrade(), Source::of(id))
            else {
                return;
            };
            if let Some(on) = continue_press(choice) {
                SessionTimeline::set_continue_at_reset(&timeline, on, cx);
                return;
            }
            if let Some(recovery) = Recovery::of_id(choice)
                && super::recover::run(recovery, &timeline, window, cx)
            {
                return;
            }
            if let Some(mode) = mode_of_id(choice) {
                let workspace = row::workspace(timeline.read(cx), cx);
                if let (Some(app), Some(workspace)) = (row::app(cx), workspace) {
                    let window = window.window_handle();
                    app.update(cx, |app, cx| {
                        app.set_permission_mode(workspace, Some(mode), Some(window), cx)
                            .detach();
                    });
                }
                return;
            }
            let turn = row::entry_of(timeline.read(cx), seq).map(|entry| entry.entry.turn);
            if let (Some(recovery), Some(turn)) = (Recovery::of_id(choice), turn) {
                let recover = Recover {
                    recovery,
                    turn,
                    echo: None,
                };
                send_recover(chat_of(&view, cx).as_ref(), recover, window, cx);
            }
        },
    )
}

/// Whether `choice` is the Continue at reset switch turned on, off, or
/// neither.
fn continue_press(choice: &SharedString) -> Option<bool> {
    match choice.as_ref() {
        ensemblr_ui::timeline::CONTINUE_AT_RESET_ON => Some(true),
        ensemblr_ui::timeline::CONTINUE_AT_RESET_OFF => Some(false),
        _ => None,
    }
}

/// A prompt's file chip or stored text's card, sent or on its way, with a
/// click that opens its file in a preview tab, or shows its folder
/// (`ui::chat::attachment`). The shared chip and card draw the pointer, the
/// hover and its path's tooltip.
fn wrap_file(timeline: &WeakEntity<SessionTimeline>) -> WrapFile {
    let timeline = timeline.clone();
    Rc::new(
        move |id: &Id, path: &Path, place: FilePlace, element: AnyElement, cx: &mut App| {
            let Some(timeline) = timeline
                .upgrade()
                .filter(|_| place == FilePlace::Attachment)
            else {
                return element;
            };
            if row::workspace(timeline.read(cx), cx).is_none() {
                return element;
            }
            let path = path.to_path_buf();
            let timeline = timeline.downgrade();
            div()
                .id(SharedString::from(format!(
                    "open-{}-{}",
                    id.key,
                    path.display()
                )))
                .flex_none()
                .max_w_full()
                .child(element)
                .probe("prompt-file-chip")
                .on_click(move |_, window, cx| {
                    if let Some(timeline) = timeline.upgrade() {
                        open_attachment(&timeline, &path, window, cx);
                    }
                })
                .into_any_element()
        },
    )
}

/// Opens the file at `path` a prompt of `timeline` carries in a preview
/// tab, or shows its folder (`ui::chat::attachment`): a click on its chip,
/// under the prompt or in its words.
pub(super) fn open_attachment(
    timeline: &gpui::Entity<SessionTimeline>,
    path: &Path,
    window: &Window,
    cx: &mut App,
) {
    let read = timeline.read(cx);
    let Some(workspace) = row::workspace(read, cx) else {
        return;
    };
    let kind = read.attachment_kind(path).unwrap_or(AttachmentKind::File);
    if let Some(app) = row::app(cx) {
        let window = window.window_handle();
        crate::ui::chat::attachment::click(&app, (workspace, kind), path, window, cx);
    }
}

/// A file of a turn's diff summary: its diff opens in a preview tab.
fn file(timeline: &WeakEntity<SessionTimeline>) -> OnFile {
    let timeline = timeline.clone();
    Rc::new(
        move |_: &Id, path: &Path, action: FileAction, window: &mut Window, cx: &mut App| {
            let Some(timeline) = timeline.upgrade() else {
                return;
            };
            let workspace = row::workspace(timeline.read(cx), cx);
            let path = RepoPath::parse(&path.to_string_lossy()).ok();
            let (FileAction::Open, Some(workspace), Some(path)) = (action, workspace, path) else {
                return;
            };
            let window = window.window_handle();
            // Deferred: a click's window is out of reach until its handler
            // returns.
            cx.defer(move |cx| {
                let review = window.update(cx, |root, _, cx| {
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
                });
                if let Ok(Some(review)) = review {
                    review.update(cx, |review, cx| {
                        review.open(
                            Preview::Diff {
                                workspace,
                                source: DiffSource::default(),
                                path,
                            },
                            cx,
                        );
                    });
                }
            });
        },
    )
}

/// Returns the handler that opens a tool file from `timeline` in the clicked window.
fn open_tab(timeline: &WeakEntity<SessionTimeline>) -> OpenTab {
    let timeline = timeline.clone();
    Rc::new(move |_, path, shown, window, cx| {
        let Some(timeline) = timeline.upgrade() else {
            return;
        };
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
            let changed = (shown == TabShown::Change)
                .then(|| changed_file(review.read(cx), workspace, &path, &root))
                .flatten();
            let preview =
                tool_tab_preview(workspace, &path, shown, &root, child.as_deref(), changed);
            review.update(cx, |review, cx| review.open(preview, cx));
        });
    })
}

/// Returns the root diff source for `path` under `root` in `workspace` if the
/// list shown by `review` confirms the file changed.
fn changed_file(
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
fn tool_path(path: &Path, worktree: &Path) -> PathBuf {
    if path.starts_with("~") {
        path.to_owned()
    } else {
        ensemblr_core::links::lexical(&worktree.join(path))
    }
}

/// Chooses what `shown` opens for the anchored `path` in `workspace`, with
/// its `root`, the Session's `child` folder, and the confirmed diff source `changed`.
fn tool_tab_preview(
    workspace: WorkspaceId,
    path: &Path,
    shown: TabShown,
    root: &Path,
    child: Option<&Path>,
    changed: Option<DiffSource>,
) -> Preview {
    let inside = !path.starts_with("~") && !child.is_some_and(|child| path.starts_with(child));
    let file = if inside && let Some(path) = repo_path(path, root) {
        if shown == TabShown::Change
            && let Some(source) = changed
        {
            return Preview::Diff {
                workspace,
                source,
                path,
            };
        }
        FileRef::Workspace { path }
    } else {
        FileRef::External {
            path: path.to_owned(),
        }
    };
    Preview::File { workspace, file }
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
                tool_tab_preview(workspace, &path, TabShown::Change, root, None, changed),
                Preview::Diff {
                    workspace,
                    source,
                    path: file.path.clone()
                }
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
            (TabShown::Change, Some(DiffSource::AllChanges), &diff),
            (TabShown::Change, None, &file),
            (TabShown::File, Some(DiffSource::AllChanges), &file),
        ] {
            for clicked in ["src/a.rs", "/work/root/src/a.rs"] {
                let path = tool_path(Path::new(clicked), root);
                assert_eq!(
                    tool_tab_preview(workspace, &path, shown, root, None, changed),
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
                    TabShown::Change,
                    root,
                    child,
                    Some(DiffSource::AllChanges)
                ),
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
                tool_tab_preview(workspace, &path, TabShown::Change, root, None, changed),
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
