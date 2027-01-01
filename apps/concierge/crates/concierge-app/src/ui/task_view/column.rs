//! What the shared timeline's presses do in the Task view: the callbacks
//! of its two columns, the history's and the permission cards' above the
//! composer. A line's source is its row in the history, so a callback
//! finds the row again and acts on what it shows; the components never
//! reach the model themselves (ADR 0131).

use std::path::Path;
use std::rc::Rc;

use concierge_client::{NoticeRemedy, PermissionAnswer};
use ensemblr_ui::timeline::{
    Actions, Column, FileAction, FilePlace, FilesPress, Id, Preset, TextPart, verbatim_style,
};
use gpui::{
    AnyElement, App, Entity, InteractiveElement as _, IntoElement, ParentElement as _,
    SharedString, Styled as _, WeakEntity, Window, div,
};
use gpui_component::ActiveTheme as _;
use gpui_component::message_scroller::MessageScrollerState;
use gpui_component::text::TextView;

use crate::model::previews::PreviewKind;
use crate::model::rows::{Fold, Row};
use crate::model::timeline::Item;
use crate::state::pictures;
use crate::state::transcript::Shown;
use crate::ui::file_menu::{FileTarget, MenuHost, file_element, on_link, open_file, with_menu};
use crate::ui::markdown;
use crate::ui::task_view::TaskView;
use crate::ui::task_view::lines::prompts::{RETRY, TAKE_BACK, WITHOUT_UNMAPPED};
use crate::ui::task_view::lines::{ASKING, CONTINUE, PARTIAL};

/// The answers a permission card offers, by the id its callback gets.
pub(super) const DENY: &str = "deny";
/// See [`DENY`].
pub(super) const ALLOW_FOR_TASK: &str = "allow-for-task";
/// See [`DENY`].
pub(super) const ALLOW: &str = "allow";

/// Builds the history column for `view`, with pictures resolved by `media`.
pub(super) fn history(
    view: WeakEntity<TaskView>,
    media: std::sync::Arc<dyn markdown::Resolver>,
) -> Column {
    let on = |act: fn(&mut TaskView, &Row, &Id, &mut Window, &mut gpui::Context<'_, TaskView>)| {
        let view = view.clone();
        Rc::new(move |id: &Id, window: &mut Window, cx: &mut App| {
            let _gone = view.update(cx, |view, cx| {
                if let Some(row) = view.history.rows().get(id.source).cloned() {
                    act(view, &row, id, window, cx);
                }
            });
        }) as ensemblr_ui::timeline::actions::OnLine
    };
    let actions = Actions {
        toggle: Some(on(toggle)),
        details: Some(on(|view, row, _, _, cx| {
            if let Row::Tool { item, .. } = row
                && let Some(Item::Tool(call)) = view.model.read(cx).timeline().items().get(*item)
            {
                let call = call.call.clone();
                view.toggle(Fold::ReadDetails(call.into()), cx);
            }
        })),
        copy: Some(on(|view, row, _, _, cx| {
            if let Row::Item { item, .. } = row {
                view.copy_answer(*item, false, cx);
            }
        })),
        copy_plain: Some(on(|view, row, _, _, cx| {
            if let Row::Item { item, .. } = row {
                view.copy_answer(*item, true, cx);
            }
        })),
        stop: Some(on(|view, row, _, _, cx| {
            if let Row::Subagent { item, .. } = row
                && let Some(Item::Tool(call)) = view.model.read(cx).timeline().items().get(*item)
            {
                let call = call.call.clone();
                view.model
                    .update(cx, |model, cx| model.stop_subagent(call, cx));
            }
        })),
        act: Some(on(|view, row, _, _, cx| {
            if let Row::Item { item, .. } = row {
                view.follow_remedy(*item, cx);
            }
        })),
        recover: Some(recover(view.clone())),
        recovery_paused: Some(recovery_paused(view.clone())),
        file: Some(file(view.clone())),
        files: Some(files(view.clone())),
        wrap_file: Some(wrap_file(view.clone())),
        text: Some(text(view.clone())),
        slot: Some(slot(view)),
        media: Some(media),
        ..Actions::default()
    };
    Column::new(Preset::concierge(), actions)
}

/// Pauses Retry, Send without it, and Continue while this app is asking to restart.
fn recovery_paused(view: WeakEntity<TaskView>) -> ensemblr_ui::timeline::actions::RecoveryPaused {
    Rc::new(move |id, choice, cx| {
        let Some(view) = view.upgrade() else {
            return false;
        };
        let view = view.read(cx);
        let model = view.model.read(cx);
        if !model.app().read(cx).update_restart_pending(cx) {
            return false;
        }
        match choice {
            Some(RETRY | WITHOUT_UNMAPPED) => true,
            None => match view.history.rows().get(id.source) {
                Some(Row::Item { item, .. }) => matches!(
                    model.timeline().items().get(*item),
                    Some(Item::Notice {
                        remedy: Some(NoticeRemedy::Continue),
                        ..
                    })
                ),
                _ => false,
            },
            _ => false,
        }
    })
}

/// Opens or folds what the row shows.
fn toggle(
    view: &mut TaskView,
    row: &Row,
    id: &Id,
    _: &mut Window,
    cx: &mut gpui::Context<'_, TaskView>,
) {
    match row {
        Row::Work { turn, .. } => view.toggle(Fold::Turn(*turn), cx),
        Row::Tool { item, .. } | Row::Subagent { item, .. } => {
            let call = match view.model.read(cx).timeline().items().get(*item) {
                Some(Item::Tool(call)) => call.call.clone(),
                _ => return,
            };
            view.toggle(Fold::Call(call.into()), cx);
        }
        Row::Item { .. } | Row::Pending { .. } | Row::Held { .. } => {
            if let Ok(key) = id.key.parse() {
                view.toggle(Fold::Message(key), cx);
            }
        }
        _ => {}
    }
}

/// A refused message's recoveries: Retry, Send without it, Edit.
fn recover(view: WeakEntity<TaskView>) -> ensemblr_ui::timeline::actions::OnChoice {
    Rc::new(
        move |id: &Id, choice: &SharedString, _: &mut Window, cx: &mut App| {
            let _gone = view.update(cx, |view, cx| {
                let Some(Row::Pending { id: pending, .. }) =
                    view.history.rows().get(id.source).cloned()
                else {
                    return;
                };
                view.model.update(cx, |model, cx| match choice.as_ref() {
                    RETRY => {
                        model.resend(pending, cx);
                    }
                    WITHOUT_UNMAPPED => {
                        model.resend_without_unmapped(pending, cx);
                    }
                    TAKE_BACK => model.take_back(pending, cx),
                    _ => {}
                });
            });
        },
    )
}

/// A press on a file: Open opens it as its menu's Open does; the others
/// open or fold a text file's first lines among a turn's Outputs.
fn file(view: WeakEntity<TaskView>) -> ensemblr_ui::timeline::actions::OnFile {
    Rc::new(
        move |id: &Id, path: &Path, action: FileAction, window: &mut Window, cx: &mut App| {
            let Some(view) = view.upgrade() else {
                return;
            };
            match action {
                FileAction::Open => {
                    let app = view.read(cx).model.read(cx).app().clone();
                    open_file(path, &app, window, cx);
                }
                FileAction::Lines | FileAction::Source => {
                    let Ok(turn) = id.key.parse() else {
                        return;
                    };
                    view.update(cx, |view, cx| {
                        if action == FileAction::Lines {
                            view.toggle(Fold::Lines(turn, path.to_path_buf().into()), cx);
                        } else {
                            view.toggle(Fold::Source(turn, path.to_path_buf().into()), cx);
                        }
                    });
                }
            }
        },
    )
}

/// A press on a turn's file grid: shows all its files, or folds them.
fn files(view: WeakEntity<TaskView>) -> ensemblr_ui::timeline::actions::OnFiles {
    Rc::new(
        move |id: &Id, press: FilesPress, _: &mut Window, cx: &mut App| {
            let _gone = view.update(cx, |view, cx| {
                if let Some(Row::Outputs { turn, .. }) = view.history.rows().get(id.source) {
                    let turn = *turn;
                    view.toggle_all_files((turn, id.source), press == FilesPress::End, cx);
                }
            });
        },
    )
}

/// A file's element, with its menu (`ui::file_menu`): a tool call's and a
/// gone Output's only the menu, a message's files a click that opens them
/// too, their menu the message row's when it has text. An Output only
/// another Machine has gets neither: there is nothing here to show.
fn wrap_file(view: WeakEntity<TaskView>) -> ensemblr_ui::timeline::actions::WrapFile {
    Rc::new(
        move |id: &Id, path: &Path, place: FilePlace, element: AnyElement, cx: &mut App| {
            let Some(view) = view.upgrade() else {
                return element;
            };
            if place == FilePlace::Picture {
                return element;
            }
            let this = view.read(cx);
            let model = this.model.read(cx);
            let app = model.app().clone();
            let holder = div()
                .id(SharedString::from(format!(
                    "file-{}-{}",
                    id.key,
                    path.display()
                )))
                .flex_none()
                .max_w_full()
                .child(element);
            match place {
                FilePlace::ClosedTile if model.elsewhere_files().contains_key(path) => {
                    holder.into_any_element()
                }
                FilePlace::Picture => holder.into_any_element(),
                FilePlace::Call | FilePlace::Tile | FilePlace::ClosedTile => {
                    with_menu(holder, FileTarget::of(path), MenuHost::Own, &app)
                }
                FilePlace::Attachment => {
                    // A message with text has the row's menu, which a file's
                    // takes over.
                    let host = match this.history.rows().get(id.source) {
                        Some(Row::Item { item, .. })
                            if has_words(model.timeline().items().get(*item)) =>
                        {
                            MenuHost::Row(*item)
                        }
                        _ => MenuHost::Own,
                    };
                    // A picture sent copies as one; any other file, or one
                    // only mentioned, as its path.
                    let target = if PreviewKind::of(path) == PreviewKind::Image {
                        FileTarget::of(path)
                    } else {
                        FileTarget::file(path)
                    };
                    file_element(holder, target, host, &app)
                }
            }
        },
    )
}

/// Whether `item` is a message with words.
fn has_words(item: Option<&Item>) -> bool {
    matches!(item, Some(Item::Message { text, .. }) if !text.is_empty())
}

/// A line's text, from the view's own text states, so a selection can be
/// made, extended and copied across messages and Select All selects one.
fn text(view: WeakEntity<TaskView>) -> ensemblr_ui::timeline::actions::DrawText {
    Rc::new(
        move |id: &Id, part: TextPart, text: &SharedString, cx: &mut App| {
            let answers = view.upgrade().map(|view| answers(&view, cx));
            let app = view
                .upgrade()
                .map(|view| view.read(cx).model().read(cx).app().downgrade());
            if part == TextPart::Streaming || id.key.as_ref() == PARTIAL {
                let body = TextView::markdown(PARTIAL, text.clone()).on_link_click(on_link(app));
                return match answers {
                    Some(answers) => body.plugin(answers),
                    None => body.plugin(markdown::Answer),
                }
                .into_any_element();
            }
            let (Some(view), Ok(item), Some(answers)) =
                (view.upgrade(), id.key.parse::<usize>(), answers)
            else {
                return TextView::markdown(
                    SharedString::from(format!("text-{}", id.key)),
                    text.clone(),
                )
                .on_link_click(on_link(app))
                .into_any_element();
            };
            let messages = view.read(cx).messages.clone();
            let shown = if part == TextPart::Prompt {
                Shown::Verbatim
            } else {
                Shown::Markdown
            };
            let state = messages.state(item, text, shown, cx);
            let body = TextView::new(&state)
                .selectable(true)
                .on_link_click(on_link(app));
            match part {
                TextPart::Prompt => body
                    .style(verbatim_style(cx))
                    // A prompt with a link is a paragraph: the bubble's ink.
                    .text_color(cx.theme().secondary_foreground)
                    .into_any_element(),
                TextPart::Printed | TextPart::Thinking => body
                .plugin(markdown::Answer)
                // A style of its own stops the text taking its colour from
                // around it.
                .text_color(cx.theme().muted_foreground)
                .into_any_element(),
                TextPart::Answer | TextPart::Report | TextPart::Streaming => {
                    body.plugin(answers).into_any_element()
                }
            }
        },
    )
}

/// How the history draws an answer: the rich pieces Concierge's preset
/// turns on, pictures resolved by the daemon for the view's Task.
fn answers(view: &Entity<TaskView>, cx: &App) -> markdown::Answers {
    let model = view.read(cx).model().read(cx);
    let media = pictures::resolver(model.app(), model.id(), cx);
    markdown::Answers::answer(Preset::concierge().shown()).media(Some(media))
}

/// The slots the view fills itself: the card of Claude's Questions.
fn slot(view: WeakEntity<TaskView>) -> ensemblr_ui::timeline::actions::DrawSlot {
    Rc::new(
        move |id: &Id, cx: &mut App| match (view.upgrade(), id.key.as_ref()) {
            (Some(view), ASKING) => view.read(cx).questions.clone().into_any_element(),
            _ => div().into_any_element(),
        },
    )
}

/// The permission cards' column, above the composer: Details and the
/// answers.
pub(super) fn cards(view: WeakEntity<TaskView>) -> Column {
    let details = view.clone();
    let actions = Actions {
        toggle: Some(Rc::new(move |id: &Id, _: &mut Window, cx: &mut App| {
            let _gone = details.update(cx, |view, cx| view.toggle_details(&id.key, cx));
        })),
        answer: Some(Rc::new(
            move |id: &Id, choice: &SharedString, _: &mut Window, cx: &mut App| {
                let request = id.key.to_string();
                let _gone = view.update(cx, |view, cx| {
                    view.model.update(cx, |model, cx| match choice.as_ref() {
                        DENY => model.answer(request, false, cx),
                        ALLOW_FOR_TASK => {
                            model.answer_with(request, PermissionAnswer::AllowForTask, cx);
                        }
                        ALLOW => model.answer(request, true, cx),
                        _ => {}
                    });
                });
            },
        )),
        ..Actions::default()
    };
    Column::new(Preset::concierge(), actions)
}

impl TaskView {
    /// Shows all the Outputs of the turn whose first item is `turn`, the
    /// history's row `row`, or folds them to their grid's first row. Folded
    /// from under the grid with its top scrolled away, the history scrolls
    /// back to the grid, so what the reader folded stays in view.
    pub(crate) fn toggle_all_files(
        &mut self,
        (turn, row): (usize, usize),
        from_end: bool,
        cx: &mut gpui::Context<'_, Self>,
    ) {
        let folding = self.history.is_open(&Fold::AllFiles(turn));
        let above = self.rail.read(cx).probe().starts_above(row);
        self.toggle(Fold::AllFiles(turn), cx);
        if folding && from_end && above {
            self.rows.update(cx, |rows, cx| {
                rows.scroll_to_item(row, cx);
            });
        }
    }

    /// Follows the link of the notice at `item`: Settings' Network or
    /// Connectors section, or Continue, which picks a stopped turn up again.
    pub(super) fn follow_remedy(&mut self, item: usize, cx: &mut gpui::Context<'_, Self>) {
        let remedy = match self.model.read(cx).timeline().items().get(item) {
            Some(Item::Notice { remedy, .. }) => remedy.clone(),
            _ => None,
        };
        let app = self.model.read(cx).app().clone();
        match remedy {
            Some(NoticeRemedy::NetworkSettings { refused }) => {
                app.update(cx, |app, cx| app.open_network_settings(refused, cx));
            }
            Some(NoticeRemedy::Connectors { connectors }) => {
                app.update(cx, |app, cx| app.open_connectors_settings(connectors, cx));
            }
            Some(NoticeRemedy::Continue) => {
                let went = self
                    .model
                    .update(cx, |task, cx| task.send_unboxed(CONTINUE.to_owned(), cx));
                if went {
                    self.rows.update(cx, MessageScrollerState::scroll_to_end);
                }
            }
            None => {}
        }
    }
}
