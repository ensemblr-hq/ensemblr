//! What the shared timeline's presses do in a chat tab: the callbacks of
//! its `Column` (ADR 0131). A line's source says what it stands for
//! (`lines::Source`), so a callback finds it again on the timeline and
//! acts through the timeline, the composer's commands or `AppState`; the
//! components never reach the client themselves.

use std::path::Path;
use std::rc::Rc;
use std::time::Duration;

use ensemblr_core::RepoPath;
use ensemblr_core::attachment::AttachmentKind;
use ensemblr_core::review::DiffSource;
use ensemblr_core::timeline::{EntryKind, TimelineSeq};
use ensemblr_ui::probe::Probe as _;
use ensemblr_ui::timeline::actions::{
    FilePlace, FilesPress, OnChoice, OnFile, OnFiles, OnLine, WrapFile,
};
use ensemblr_ui::timeline::{Actions, Changes, Column, Entry, FileAction, Id, Preset, fold_lift};
use gpui::{
    AnyElement, App, ClipboardItem, InteractiveElement as _, IntoElement as _, ParentElement as _,
    SharedString, StatefulInteractiveElement as _, Styled as _, WeakEntity, Window, div, px,
};
use gpui_component::ActiveTheme as _;

use super::{TimelineView, chip_menu, file_menu, menu, open_tab, row, text};
use crate::command::chat::Recover;
use crate::model::chat::failure::{Recovery, mode_of_id};
use crate::model::chat::timeline::lines::Source;
use crate::state::chat::timeline::SessionTimeline;
use crate::state::review::Preview;
use crate::state::toast;
use crate::ui::agent::files::{self, RestorePoint};
use crate::ui::chat::view::{ChatTabsView, send_recover};

/// How long a copied answer's Copy shows its check.
const COPIED_FOR: Duration = Duration::from_secs(2);

/// The column of `timeline`, shown in `view`.
pub(super) fn column(
    timeline: &WeakEntity<SessionTimeline>,
    view: &WeakEntity<TimelineView>,
) -> Column {
    let tool_timeline = timeline.clone();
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
        recovery_paused: Some(Rc::new(|_, choice, cx| {
            matches!(
                choice.and_then(Recovery::of_id),
                Some(Recovery::Retry | Recovery::Continue)
            ) && row::app(cx).is_some_and(|app| app.read(cx).update_restart_pending(cx))
        })),
        to_background: Some(on(timeline, to_background)),
        act: Some(open_connectors(view)),
        file: Some(file(timeline)),
        open_tab: Some(Rc::new(move |_, path, shown, window, cx| {
            if let Some(timeline) = tool_timeline.upgrade() {
                open_tab::open_tool_file(&timeline, path, shown, window, cx);
            }
        })),
        files: Some(toggle_changes(timeline, view)),
        text: Some(text::drawing(timeline.clone(), view.clone())),
        slot: Some(text::slot(timeline.clone())),
        wrap_file: Some(wrap_file(timeline, view)),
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
/// `cx` reads the view.
fn chat_of(view: &WeakEntity<TimelineView>, cx: &App) -> Option<WeakEntity<ChatTabsView>> {
    view.upgrade().and_then(|view| view.read(cx).chat.clone())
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

/// Moves the command of the call at `id` to the background. A refusal shows as
/// a toast in `window`.
fn to_background(
    timeline: &gpui::Entity<SessionTimeline>,
    id: &Id,
    window: &mut Window,
    cx: &mut App,
) {
    let Some(Source::Entry(seq)) = Source::of(id) else {
        return;
    };
    let call = row::call_of(timeline.read(cx), seq).and_then(|entry| match &entry.kind {
        EntryKind::ToolCall { call, .. } => Some(call.clone()),
        _ => None,
    });
    let asked = call.and_then(|call| {
        timeline.update(cx, |timeline, cx| timeline.move_to_background(&call, cx))
    });
    let Some(asked) = asked else {
        return;
    };
    let window = window.window_handle();
    cx.spawn(async move |cx| {
        if let Some(error) = asked.await {
            cx.update(|cx| toast::push(window, toast::refusal(&error), cx));
        }
    })
    .detach();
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
/// (`ui::chat::attachment`) and its file's right click menu (`chip_menu`);
/// and a tool line's or an opened picture's file, with a menu of its own
/// (`file_menu`). The shared chip and card draw the pointer, the hover and its
/// path's tooltip. `timeline` is the Session's and `view` shows it.
fn wrap_file(timeline: &WeakEntity<SessionTimeline>, view: &WeakEntity<TimelineView>) -> WrapFile {
    let (timeline, view) = (timeline.clone(), view.clone());
    Rc::new(
        move |id: &Id, path: &Path, place: FilePlace, element: AnyElement, cx: &mut App| {
            let Some(timeline) = timeline.upgrade() else {
                return element;
            };
            if place != FilePlace::Attachment {
                return file_menu::wrap((&timeline, &view), id, path, place, element);
            }
            if row::workspace(timeline.read(cx), cx).is_none() {
                return element;
            }
            let path = path.to_path_buf();
            let loading = row::app(cx).is_some_and(|app| {
                let kind = timeline.read(cx).attachment_kind(&path);
                let kind = kind.unwrap_or(AttachmentKind::File);
                crate::ui::chat::attachment::loading(app.read(cx), kind, &path)
            });
            let over = loading.then(|| loading_over(cx));
            let chip = div()
                .id(SharedString::from(format!(
                    "open-{}-{}",
                    id.key,
                    path.display()
                )))
                .flex_none()
                .max_w_full()
                .relative()
                .child(element)
                .children(over)
                .probe("prompt-file-chip");
            let chip = chip_menu::on(chip, (&timeline, &view), (&path, None), cx);
            let timeline = timeline.downgrade();
            chip.on_click(move |_, window, cx| {
                if let Some(timeline) = timeline.upgrade() {
                    open_attachment(&timeline, &path, window, cx);
                }
            })
            .into_any_element()
        },
    )
}

/// The mark laid over a prompt's chip while the issue its click asked for is
/// read, so nothing around it moves.
fn loading_over(cx: &App) -> AnyElement {
    div()
        .absolute()
        .inset_0()
        .flex()
        .items_center()
        .justify_center()
        .rounded_full()
        .bg(cx.theme().background.opacity(0.75))
        .child(ensemblr_ui::timeline::chips::loading_mark(
            px(ensemblr_ui::icon_size::META),
            cx,
        ))
        .into_any_element()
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
        let chip = (workspace, kind);
        let session = Some(read.session());
        crate::ui::chat::attachment::click(&app, chip, session, path, window, cx);
    }
}

/// A file of a turn's diff summary: its diff opens in a preview tab.
/// `timeline` is the Session's.
fn file(timeline: &WeakEntity<SessionTimeline>) -> OnFile {
    let timeline = timeline.clone();
    Rc::new(
        move |_: &Id, path: &Path, action: FileAction, window: &mut Window, cx: &mut App| {
            let Some(timeline) = timeline.upgrade() else {
                return;
            };
            let workspace = row::workspace(timeline.read(cx), cx);
            let session = timeline.read(cx).session();
            let worktree = row::app(cx)
                .and_then(|app| crate::ui::chat::attachment::worktree_of(app.read(cx), session));
            let path = RepoPath::parse(&path.to_string_lossy()).ok();
            let (FileAction::Open, Some(workspace), Some(path)) = (action, workspace, path) else {
                return;
            };
            let preview = Preview::Diff {
                workspace,
                source: DiffSource::default(),
                worktree,
                path,
            };
            crate::ui::chat::attachment::show(preview, window.window_handle(), cx);
        },
    )
}
