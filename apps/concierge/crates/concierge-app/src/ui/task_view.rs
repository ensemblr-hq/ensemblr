//! The Task view: the open Task's history, the answer Claude is writing,
//! its permission requests, its Outputs, and the composer the user writes
//! in (`ui::composer`).
//! The history folds a finished turn's work behind one row (`model::rows`);
//! the user opens and folds it again, and opens each tool call and each
//! text file's first lines among the Outputs.
//! The user can hide the Outputs panel; each Task remembers whether it is
//! hidden. The view keeps checking that the Task's files are still there: a
//! file found gone leaves the panel, and its chip in its turn can't be
//! opened until it is back.
//! The text of every message can be selected and copied: a right click on a
//! message offers Copy and Select All, Ctrl+A selects the message under the
//! pointer, and Claude's answer to a turn has a button that copies it.

use std::cell::Cell;
use std::collections::HashSet;
use std::mem;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::time::Duration;

use concierge_client::{ConnectorScope, PermissionPrompt, TaskStatus};
use ensemblr_ui::parts::SmallText as _;
use ensemblr_ui::timeline::ReadPictures;
use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, AppContext as _, Context, Entity, InteractiveElement as _, IntoElement,
    ParentElement as _, Render, SharedString, StatefulInteractiveElement as _, Styled,
    Subscription, Task, UniformListScrollHandle, Window, div, px,
};
use gpui_component::input::{InputEvent, InputState};
use gpui_component::message_scroller::MessageScrollerState;
use gpui_component::{
    ActiveTheme as _, Icon, IconName, Sizable as _, WindowExt as _, h_flex, v_flex,
};

use crate::model::harness::missing_line;
use crate::model::outputs::{self, OutputList, PanelRow};
use crate::model::rows::{Fold, Row, changed, rows};
use crate::model::sharing::{removed_line, typing_line};
use crate::state::connectors::{ConnectorsModel, Target};
use crate::state::pictures;
use crate::state::presence::{Flipped, Presence};
use crate::state::previews::Previews;
use crate::state::task::{Invited, Sent, TaskModel};
use crate::state::transcript::Messages;
use crate::ui::collaborators::INVITE_PLACEHOLDER;
use crate::ui::composer::{Composer, ComposerOverlay};
use crate::ui::connectors::{ConnectorList, Place};
use crate::ui::main_window::SIDEBAR_WIDTH;
use crate::ui::outputs::{Outputs, outputs_fit};
use crate::ui::parts::{brand, no_text_selection};
use crate::ui::question::{Placement, QuestionCard};

mod column;
mod context_line;
mod controls;
pub(crate) use controls::status_mark as task_status_mark;
mod deleted;
mod header;
mod history;
mod lines;
mod menu;
mod panel;
mod permission;
mod rail;
pub(crate) mod reach;
#[cfg(test)]
mod tests;
mod transcript;

#[cfg(any(test, feature = "ui-snapshots"))]
pub(crate) use self::menu::transcript_items;

pub(crate) use self::controls::elsewhere_label;
use self::controls::shortened;
use self::permission::permission_card;

/// The longest tool input or output the Task view shows before cutting it.
const SHOWN_TOOL_TEXT: usize = 4_000;

/// How wide the Task's history gets, so lines stay readable.
const READING_WIDTH: f32 = ensemblr_ui::timeline::READING_WIDTH;

/// The height of the Task's header, and of the Outputs panel's beside it.
pub(crate) const HEADER_HEIGHT: f32 = 44.;

/// A file that went or came back is previewed again, and its chip turns
/// off or on.
fn follow_presence(presence: &Entity<Presence>, cx: &mut Context<'_, TaskView>) -> Subscription {
    cx.subscribe(presence, |this, _, Flipped(paths), cx| {
        this.previews.update(cx, |previews, cx| {
            for path in paths {
                previews.refresh(path, cx);
            }
        });
        this.lay_out_again(cx);
        cx.notify();
    })
}

/// A popup over the history: the history keeps its room, and its last line
/// moves above it while the history follows its end.
fn follow_overlay(composer: &Entity<Composer>, cx: &mut Context<'_, TaskView>) -> Subscription {
    cx.subscribe(composer, |this, _, ComposerOverlay(room), cx| {
        this.overlay = *room;
        this.overlay_changed(cx);
    })
}

impl TaskView {
    /// The room a popup open over the history takes: the composer's, or
    /// the context line's Connectors panel, which rises above the composer
    /// the same way.
    fn overlay_room(&self) -> f32 {
        if self.connectors_open {
            self.overlay.max(self.connectors_room)
        } else {
            self.overlay
        }
    }

    /// The history's last line moves above an opened or resized popup
    /// while the history follows its end.
    fn overlay_changed(&mut self, cx: &mut Context<'_, Self>) {
        if self.rows.read(cx).is_following_tail() {
            self.rows.update(cx, MessageScrollerState::scroll_to_end);
        }
        cx.notify();
    }
}

/// The footer's room above the composer (`pt_1`): a popup rising from the
/// composer covers that much before it reaches the history.
const FOOTER_TOP: f32 = ensemblr_ui::space::TIGHT;

/// How often the working row's clock moves on.
const TICK: Duration = Duration::from_secs(1);

/// What of the model the history's rows are laid out from, but for Claude's
/// answer as it streams in, which only grows its own row.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct LaidOut {
    /// The timeline's revision.
    revision: u64,
    /// How many times the files only on another Machine were read.
    elsewhere_reads: u64,
    /// Whether other Accounts share the Task, which labels the messages.
    shared: bool,
    /// Whether Claude is on a turn.
    live: bool,
    /// Whether the history ends with the row that says Claude is at work.
    working: bool,
}

/// The Outputs panel in a window too narrow for it.
#[derive(Debug, Default)]
struct OutputsFold {
    /// Whether the window was too narrow for the panel when last drawn, so
    /// it folded away.
    folded: bool,
    /// Whether the Task had a single Output when last drawn: the history's
    /// card shows it already, so the panel starts closed.
    single: bool,
    /// Whether the user opened the folded panel anyway.
    opened: bool,
}

/// The open Task.
#[expect(
    clippy::struct_excessive_bools,
    reason = "each flag is whether one of the Task's panels is open, and they change independently"
)]
pub(crate) struct TaskView {
    model: Entity<TaskModel>,
    composer: Entity<Composer>,
    /// The room the composer's open popup takes over the history.
    overlay: f32,
    /// Claude's Questions, above the composer while they wait.
    questions: Entity<QuestionCard>,
    rows: Entity<MessageScrollerState>,
    /// The ticks of the user's prompts beside the history.
    rail: Entity<ensemblr_ui::timeline::rail::Rail>,
    /// The rows the history shows, as last laid out.
    shown: Vec<Row>,
    /// The model's rebuild count the rows were laid out for.
    rebuilds: u64,
    /// What of the model the rows were last laid out for; `None` when they
    /// must be laid out again whatever it says.
    laid_out: Option<LaidOut>,
    /// The finished turns whose work the user opened, by their first item.
    open_turns: HashSet<usize>,
    /// The tool calls the user opened.
    open_tools: HashSet<String>,
    /// The permission requests whose raw input the user opened.
    open_details: HashSet<String>,
    /// The long messages the user opened whole, by their line's key.
    expanded: HashSet<usize>,
    /// How the history draws, and what its presses do (`task_view::column`).
    column: ensemblr_ui::timeline::Column,
    /// How the permission cards above the composer draw.
    cards: ensemblr_ui::timeline::Column,
    /// Whether the window folded the Outputs panel away.
    fold: OutputsFold,
    /// The Outputs whose lines the user opened, and how they show, and the
    /// turns whose Outputs the user showed all of.
    lines: OpenLines,
    /// The previews of the pictures and files the history shows.
    previews: Entity<Previews>,
    /// The pictures the opened image reads show, and those whose raw
    /// Details are open, by call.
    read_pictures: Entity<ReadPictures>,
    open_read_details: HashSet<String>,
    /// Which of the Task's Outputs and Work files are gone.
    presence: Entity<Presence>,
    /// What the Outputs panel lists, as last laid out.
    outputs: OutputList,
    /// The Outputs panel's rows, as last laid out, and where it is scrolled.
    panel_rows: Vec<PanelRow>,
    panel_scroll: UniformListScrollHandle,
    /// Whether the user opened the Outputs panel's Work files.
    work_files_open: bool,
    /// Moves the working row's clock on while Claude works.
    ticking: Option<Task<()>>,
    /// The messages' text, which the user selects and copies.
    messages: Messages,
    /// The message the pointer is over, by its item, for Ctrl+A.
    pointed: Rc<Cell<Option<usize>>>,
    /// Claude's newest answer to a turn that is over, by its item.
    newest_answer: Option<usize>,
    /// The answer copied a moment ago, by its item.
    copied: Option<usize>,
    clearing: Option<Task<()>>,
    /// The Connectors the Task gets, and its list in the context line's panel.
    connectors: Entity<ConnectorsModel>,
    connector_list: Entity<ConnectorList>,
    /// Other Connectors, in the panel's footer.
    connector_others: Entity<ConnectorList>,
    /// Whether the context line's Connectors panel is open.
    connectors_open: bool,
    /// Lifts the Connectors panel above the composer.
    connectors_lift: ensemblr_ui::model_picker::Lift,
    /// The room the open Connectors panel takes above the composer.
    connectors_room: f32,
    /// The address field of the header's Collaborators panel.
    invite: Entity<InputState>,
    /// Whether the header's Collaborators panel is open.
    collaborators_open: bool,
    /// Whether the header's Publish panel is open.
    publish_open: bool,
    _subscriptions: Vec<Subscription>,
}

/// The Outputs whose lines the user opened among a turn's, by the turn's
/// first item and their path, and the opened Markdown ones they turned back
/// to their source.
#[derive(Default)]
struct OpenLines {
    open: HashSet<(usize, PathBuf)>,
    source: HashSet<(usize, PathBuf)>,
    /// The turns whose Outputs all show, past their grid's first row, by
    /// the turn's first item.
    all: HashSet<usize>,
}

impl TaskView {
    pub(crate) fn new(
        model: Entity<TaskModel>,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) -> Self {
        let composer = cx.new(|cx| Composer::new(model.clone(), window, cx));
        let questions = question_card(&model, &composer, window, cx);
        let rows = cx.new(|cx| MessageScrollerState::new(0, cx));
        let rail = rail::new(&rows, cx);
        let previews = cx.new(Previews::new);
        let presence = cx.new(Presence::new);
        let (app, task) = (model.read(cx).app().clone(), model.read(cx).id());
        let (read_pictures, column) = history_parts(&model, cx);
        let connectors = cx.new(|cx| {
            ConnectorsModel::new(
                app.clone(),
                Target::Scope(ConnectorScope::Task { task }),
                cx,
            )
        });
        let connector_list = cx.new(|cx| ConnectorList::new(connectors.clone(), Place::Task, cx));
        let connector_others =
            cx.new(|cx| ConnectorList::others(connectors.clone(), Place::Task, cx));
        let invite = cx.new(|cx| InputState::new(window, cx).placeholder(INVITE_PLACEHOLDER));
        let subscriptions = vec![
            // A new address makes the last refusal stale, and Enter invites.
            cx.subscribe_in(&invite, window, {
                let model = model.clone();
                move |_, field, event: &InputEvent, _, cx| match event {
                    InputEvent::Change => model.update(cx, TaskModel::clear_sharing_error),
                    InputEvent::PressEnter { .. } => {
                        let email = field.read(cx).value().to_string();
                        model.update(cx, |model, cx| model.invite(&email, cx));
                    }
                    InputEvent::Focus | InputEvent::Blur => {}
                }
            }),
            // An invitation that went through leaves the field empty.
            cx.subscribe_in(&model, window, |this, _, _: &Invited, window, cx| {
                this.invite
                    .update(cx, |field, cx| field.set_value("", window, cx));
            }),
            // The field and the Invite button follow each other.
            cx.observe(&invite, |_, _, cx| cx.notify()),
            cx.observe(&connectors, |_, _, cx| cx.notify()),
            // A Computer use session starting or ending greys out or brings
            // back what widens this Task.
            cx.observe(&app, |_, _, cx| cx.notify()),
            cx.observe(&model, |this, _, cx| {
                this.lay_out(cx);
                cx.notify();
            }),
            // The user's message goes to the end of the history, and the
            // history follows it there from wherever it was scrolled to.
            cx.subscribe(&model, |this, _, _: &Sent, cx| {
                this.rows.update(cx, MessageScrollerState::scroll_to_end);
            }),
            cx.observe(&read_pictures, |this, _, cx| this.redraw_history(cx)),
            follow_overlay(&composer, cx),
            cx.observe(&previews, |this, _, cx| {
                this.measure_outputs(cx);
                cx.notify();
            }),
            follow_presence(&presence, cx),
        ];
        // Its own top: a waiting permission card's, when one shows, so the
        // panel rises above the card rather than over it.
        let connectors_lift = ensemblr_ui::model_picker::Lift::default();
        let mut view = Self {
            rebuilds: model.read(cx).rebuilds(),
            model,
            composer,
            overlay: 0.,
            questions,
            rows,
            rail,
            shown: Vec::new(),
            laid_out: None,
            open_turns: HashSet::new(),
            open_tools: HashSet::new(),
            open_details: HashSet::new(),
            expanded: HashSet::new(),
            column,
            cards: column::cards(cx.weak_entity()),
            fold: OutputsFold::default(),
            lines: OpenLines::default(),
            previews,
            read_pictures,
            open_read_details: HashSet::new(),
            presence,
            outputs: OutputList::default(),
            panel_rows: Vec::new(),
            panel_scroll: UniformListScrollHandle::new(),
            work_files_open: false,
            ticking: None,
            messages: Messages::default(),
            pointed: Rc::default(),
            newest_answer: None,
            copied: None,
            clearing: None,
            connectors,
            connector_list,
            connector_others,
            connectors_open: false,
            connectors_lift,
            connectors_room: 0.,
            invite,
            collaborators_open: false,
            publish_open: false,
            _subscriptions: subscriptions,
        };
        view.model.update(cx, TaskModel::refresh_publishing);
        view.lay_out(cx);
        view
    }

    /// Keeps the rows in step with the model and with what the user opened:
    /// the rows that changed replaced, the answer streaming in measured
    /// again, and everything laid out afresh when the history was read
    /// again. Starts the working row's clock while Claude works, and stops
    /// it after. When only the answer streaming in grew, it is all that is
    /// measured again: going through a long history for every word of it
    /// would slow the view down.
    fn lay_out(&mut self, cx: &mut Context<'_, Self>) {
        let model = self.model.read(cx);
        let laid_out = LaidOut {
            revision: model.timeline().revision(),
            elsewhere_reads: model.elsewhere_reads(),
            shared: model.sharing().is_shared(),
            live: model.is_on_a_turn(),
            working: model.is_working(),
        };
        let before = self.laid_out.replace(laid_out);
        if before == Some(laid_out) {
            self.remeasure_answer(cx);
            return;
        }
        // The sender labels come and go with the sharing, which changes
        // every message's height without changing its row.
        let relabelled = before.is_some_and(|before| before.shared != laid_out.shared);
        let rebuilt = model.rebuilds() != self.rebuilds;
        self.rebuilds = model.rebuilds();
        // A history read again can lose notices only live updates bring, so
        // the turns the user opened may start elsewhere now.
        if rebuilt {
            self.open_turns.clear();
            self.expanded.clear();
            self.lines = OpenLines::default();
            self.messages.clear();
            self.pointed.set(None);
            self.copied = None;
        }
        let LaidOut { live, working, .. } = laid_out;
        let watched = outputs::watched(model.timeline(), model.elsewhere_files());
        let touches = outputs::touches(model.timeline());
        let listed = OutputList::of(model.timeline(), self.presence.read(cx).gone())
            .with_elsewhere(model.elsewhere_files());
        let mut shown = rows(
            model.timeline(),
            &Fold {
                live,
                working,
                open_turns: &self.open_turns,
                open_tools: &self.open_tools,
                open_lines: &self.lines.open,
                source_lines: &self.lines.source,
                all_files: &self.lines.all,
                gone: self.presence.read(cx).gone(),
            },
        );
        if self.questions.read(cx).is_asking(cx) {
            shown.push(Row::Asking);
        }
        self.newest_answer = shown.iter().rev().find_map(|row| match row {
            Row::Item {
                item, answer: true, ..
            } => Some(*item),
            _ => None,
        });
        let before = mem::replace(&mut self.shown, shown);
        let shown = &self.shown;
        self.rows.update(cx, |rows, cx| {
            if rebuilt || relabelled || rows.item_count() != before.len() {
                rows.reset(shown.len(), cx);
            } else if let Some((replaced, count)) = changed(&before, shown) {
                rows.splice(replaced, count, cx);
            }
        });
        self.remeasure_answer(cx);
        self.tick_prompts(cx);
        self.list_outputs(listed);
        self.presence
            .update(cx, |presence, cx| presence.watch(watched, touches, cx));
        if !working {
            self.ticking = None;
        } else if self.ticking.is_none() {
            self.ticking = Some(cx.spawn(async move |this, cx| {
                loop {
                    cx.background_executor().timer(TICK).await;
                    if this.update(cx, |_, cx| cx.notify()).is_err() {
                        break;
                    }
                }
            }));
        }
    }

    /// Lays the rows out again after a change the model doesn't know of:
    /// the user opened or folded something, or a file went or came back.
    fn lay_out_again(&mut self, cx: &mut Context<'_, Self>) {
        self.laid_out = None;
        self.lay_out(cx);
    }

    /// Lays the rows out again and draws them, as when a picture an opened
    /// image read shows changes its row's height.
    fn redraw_history(&mut self, cx: &mut Context<'_, Self>) {
        self.lay_out_again(cx);
        cx.notify();
    }

    /// Measures the answer Claude is writing again, as it grows.
    fn remeasure_answer(&self, cx: &mut Context<'_, Self>) {
        if let Some(streaming) = self.shown.iter().rposition(|row| *row == Row::Partial) {
            self.rows.update(cx, |rows, cx| {
                rows.remeasure_items(streaming..streaming + 1, cx);
            });
        }
    }

    /// Measures each turn's Outputs again, after a preview arrived.
    fn measure_outputs(&self, cx: &mut Context<'_, Self>) {
        let outputs: Vec<usize> = self
            .shown
            .iter()
            .enumerate()
            .filter(|(_, row)| matches!(row, Row::Outputs { .. }))
            .map(|(index, _)| index)
            .collect();
        self.rows.update(cx, |rows, cx| {
            for index in outputs {
                rows.remeasure_items(index..index + 1, cx);
            }
        });
    }

    /// The Task this view shows.
    pub(crate) const fn model(&self) -> &Entity<TaskModel> {
        &self.model
    }

    /// The composer under the history.
    #[cfg(any(test, feature = "ui-snapshots"))]
    pub(crate) const fn composer(&self) -> &Entity<Composer> {
        &self.composer
    }

    /// The card of Claude's Questions above the composer.
    #[cfg(any(test, feature = "ui-snapshots"))]
    pub(crate) const fn question_card(&self) -> &Entity<QuestionCard> {
        &self.questions
    }

    /// Puts the cursor in the message box.
    pub(crate) fn focus_composer(&self, window: &mut Window, cx: &mut Context<'_, Self>) {
        self.composer
            .update(cx, |composer, cx| composer.focus(window, cx));
    }

    /// Shows the Task's Outputs panel if it is hidden, and hides it if it
    /// is shown.
    pub(crate) fn toggle_outputs(&mut self, cx: &mut Context<'_, Self>) {
        // A panel the window folded away opens and closes for this view
        // only; the saved layout is for windows it fits.
        if self.fold.folded || self.fold.single {
            self.fold.opened = !self.fold.opened;
            cx.notify();
        } else {
            self.model.update(cx, TaskModel::toggle_outputs);
        }
    }

    /// Shows a permission request's raw input, or hides it again.
    pub(crate) fn toggle_details(&mut self, request: &str, cx: &mut Context<'_, Self>) {
        if !self.open_details.remove(request) {
            self.open_details.insert(request.to_owned());
        }
        cx.notify();
    }

    /// Shows an opened image read's raw Details, or folds them again.
    pub(crate) fn toggle_read_details(&mut self, call: &str, cx: &mut Context<'_, Self>) {
        self.flip_and_lay_out(|view| &mut view.open_read_details, call.to_owned(), cx);
    }

    /// Shows the whole of a long message, or cuts it again; `key` is its
    /// line's.
    pub(crate) fn toggle_expanded(&mut self, key: usize, cx: &mut Context<'_, Self>) {
        self.flip_and_lay_out(|view| &mut view.expanded, key, cx);
    }

    /// Flips `key` in the set `of` picks, and lays the history out again.
    fn flip_and_lay_out<T: std::hash::Hash + Eq>(
        &mut self,
        of: fn(&mut Self) -> &mut HashSet<T>,
        key: T,
        cx: &mut Context<'_, Self>,
    ) {
        let set = of(self);
        if !set.remove(&key) {
            set.insert(key);
        }
        self.lay_out_again(cx);
        cx.notify();
    }

    /// Opens a tool call to show its input and result, or closes it.
    pub(crate) fn toggle_tool(&mut self, call: &str, cx: &mut Context<'_, Self>) {
        if !self.open_tools.remove(call) {
            self.open_tools.insert(call.to_owned());
        }
        self.lay_out_again(cx);
        cx.notify();
    }

    /// Opens a text file's first lines among the Outputs of the turn whose
    /// first item is `turn`, or folds them again.
    pub(crate) fn toggle_lines(&mut self, turn: usize, path: &Path, cx: &mut Context<'_, Self>) {
        self.flip_lines(false, (turn, path), cx);
    }

    /// Shows an opened Markdown Output of the turn whose first item is
    /// `turn` as its source, or formatted again.
    pub(crate) fn toggle_source(&mut self, turn: usize, path: &Path, cx: &mut Context<'_, Self>) {
        self.flip_lines(true, (turn, path), cx);
    }

    /// Flips whether an Output's lines are open, or shown as their source
    /// when `source`, and lays the history out again.
    fn flip_lines(
        &mut self,
        source: bool,
        (turn, path): (usize, &Path),
        cx: &mut Context<'_, Self>,
    ) {
        let set = if source {
            &mut self.lines.source
        } else {
            &mut self.lines.open
        };
        let key = (turn, path.to_path_buf());
        if !set.remove(&key) {
            set.insert(key);
        }
        self.lay_out_again(cx);
        cx.notify();
    }

    /// Opens a finished turn's work to show its steps, or folds it again.
    /// `turn` is the index of its first item.
    pub(crate) fn toggle_turn(&mut self, turn: usize, cx: &mut Context<'_, Self>) {
        self.flip_and_lay_out(|view| &mut view.open_turns, turn, cx);
    }

    /// The Connectors the Task gets.
    #[cfg(any(test, feature = "ui-snapshots"))]
    pub(crate) const fn connectors(&self) -> &Entity<ConnectorsModel> {
        &self.connectors
    }

    /// Claude's Questions, the permission requests, what went wrong, the
    /// composer and, under it, the Task's context line.
    fn footer(&self, prompts: &[PermissionPrompt], cx: &Context<'_, Self>) -> impl IntoElement {
        let model = self.model.read(cx);
        // Why the agent stopped, then whatever request of the user's failed.
        let stopped = match model.info().map(|info| &info.status) {
            Some(TaskStatus::Failed { message }) => Some(format!(
                "{} stopped: {}. Your next message starts it again.",
                model.harness().agent(),
                message.trim_end_matches('.')
            )),
            _ => None,
        };
        let error = stopped.into_iter().chain(model.error().map(str::to_owned));
        // The footer gives way before the window does: when it is taller
        // than the room under the header, Claude's Questions scroll inside
        // their card, and the composer stays on screen.
        no_text_selection(v_flex())
            .min_h_0()
            .w_full()
            .px_6()
            .pb_2()
            .pt_1()
            .gap_3()
            .items_center()
            // A permission request gives way too, scrolling inside its own
            // box, so a composer whose chips wrap in a narrow window stays
            // whole.
            .children(prompts.iter().enumerate().map(|(at, prompt)| {
                readable(
                    div()
                        .id(SharedString::from(format!(
                            "permission-scroll-{}",
                            prompt.request
                        )))
                        .relative()
                        // The first card's top is where the Connectors
                        // panel rises from.
                        .when(at == 0, |card| card.child(self.connectors_lift.field()))
                        .min_h_0()
                        .overflow_y_scroll()
                        // The scroll box clips: room for the card's shadow.
                        .m(px(-4.))
                        .p_1()
                        .child({
                            let (id, card) = permission_card(
                                prompt,
                                model.harness().agent(),
                                (model.is_answering(&prompt.request), model.outside_session(cx)),
                                self.open_details.contains(&prompt.request),
                            );
                            ensemblr_ui::timeline::approval_card(&self.cards, &id, &card, cx)
                        }),
                )
                .flex()
                .flex_col()
                .min_h_0()
            }))
            .children(error.map(|error| {
                readable(
                    h_flex()
                        .items_start()
                        .gap_2()
                        .text_body()
                        .text_color(cx.theme().danger)
                        .child(Icon::new(IconName::CircleAlert).small().flex_none())
                        .child(div().flex_1().min_w_0().child(error)),
                )
            }))
            .children(self.sharing_line(cx).map(readable))
            .child(
                readable(
                    v_flex()
                        .gap_1()
                        .child(
                            div()
                                .debug_selector(|| "task-composer".to_owned())
                                .relative()
                                .child(self.composer.clone())
                                .when(prompts.is_empty(), |composer| {
                                    composer.child(self.connectors_lift.field())
                                }),
                        )
                        .children(model.info().map(|info| self.context_line(info, cx))),
                )
                .flex_none(),
            )
    }

    /// The line above the composer: that the starter removed this Account
    /// from the Task, which takes no more of its messages, that this
    /// computer lacks the Harness the Task runs on, or who is typing in it.
    fn sharing_line(&self, cx: &Context<'_, Self>) -> Option<AnyElement> {
        let model = self.model.read(cx);
        let sharing = model.sharing();
        let (id, text, color) = if sharing.removed {
            let owner = sharing.owner.as_deref().unwrap_or("The owner");
            ("task-removed", removed_line(owner), cx.theme().danger)
        } else if model.harness_missing() {
            (
                "task-harness-missing",
                missing_line(model.harness()),
                cx.theme().danger,
            )
        } else {
            let line = typing_line(model.typing())?;
            ("task-typing", line, cx.theme().muted_foreground)
        };
        Some(
            div()
                .id(id)
                .debug_selector(move || id.to_owned())
                .w_full()
                .text_small()
                .text_color(color)
                .child(text)
                .into_any_element(),
        )
    }
}

impl Render for TaskView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
        let dialog_up = window.has_active_dialog(cx);
        let model = self.model.read(cx);
        // Not attached and not coming: no header, no composer, no spinner.
        if model.is_deleted() {
            return self.deleted_screen(cx).into_any_element();
        }
        let info = model.info().cloned();
        let agent = model.harness().agent();
        let attached = model.is_attached();
        let empty = self.shown.is_empty();
        let prompts = model.timeline().prompts().to_vec();
        let layout = model.app().read(cx).layout();
        let sidebar = if model.app().read(cx).sidebar_shown() {
            SIDEBAR_WIDTH
        } else {
            0.
        };
        let folded = !outputs_fit(f32::from(window.viewport_size().width), sidebar);
        let single = self.outputs.outputs.len() == 1;
        let outputs_hidden = if folded || single {
            !self.fold.opened
        } else {
            layout.outputs_hidden(model.id())
        };
        self.fold.folded = folded;
        self.fold.single = single;
        let toggle = (!self.outputs.is_empty()).then_some(Outputs {
            count: self.outputs.outputs.len(),
            hidden: outputs_hidden,
        });
        h_flex()
            .size_full()
            .child(
                v_flex()
                    .flex_1()
                    .min_w_0()
                    .h_full()
                    .child(self.header(info.as_ref(), toggle, dialog_up, cx))
                    .child(div().flex_1().min_h_0().child(if !attached {
                        centered(ensemblr_ui::status_mark::spinner(16., cx.theme().muted_foreground).into_any_element()).into_any_element()
                    } else if empty {
                        centered(
                            v_flex()
                                .max_w_full()
                                .px_6()
                                .items_center()
                                .gap_2()
                                .child(Icon::new(IconName::Bot).large().text_color(brand(cx)))
                                .child(
                                    div()
                                        .text_body()
                                        .text_center()
                                        .text_color(cx.theme().muted_foreground)
                                        .child(format!(
                                            "Say what you need. {agent} starts with your first message."
                                        )),
                                )
                                .into_any_element(),
                        )
                        .into_any_element()
                    } else {
                        let room = self.overlay_room();
                        div()
                            .relative()
                            .size_full()
                            .pb(px((room - FOOTER_TOP).max(0.)))
                            .child(self.history(cx))
                            .when(room > 0., |history| {
                                history.child(
                                    ensemblr_ui::chrome::overlay_fade(cx)
                                        .bottom(px((room - FOOTER_TOP).max(0.))),
                                )
                            })
                            .into_any_element()
                    }))
                    .child(self.footer(&prompts, cx)),
            )
            .when(!self.outputs.is_empty() && !outputs_hidden, |view| {
                view.child(self.outputs_panel(cx))
            })
            .into_any_element()
    }
}

/// The card of Claude's Questions, which takes the keyboard unless the user
/// is writing a message in `composer`.
fn question_card(
    model: &Entity<TaskModel>,
    composer: &Entity<Composer>,
    window: &mut Window,
    cx: &mut Context<'_, TaskView>,
) -> Entity<QuestionCard> {
    let typing = composer.downgrade();
    cx.new(|cx| {
        QuestionCard::new(
            model.clone(),
            Placement::MainWindow,
            Box::new(move |_, cx| typing.upgrade().is_none_or(|c| c.read(cx).is_empty(cx))),
            window,
            cx,
        )
    })
}

/// `content`, as wide as the history and centred under it.
fn readable(content: impl IntoElement) -> gpui::Div {
    div().w_full().max_w(px(READING_WIDTH)).child(content)
}

fn centered(content: AnyElement) -> impl IntoElement {
    h_flex()
        .size_full()
        .justify_center()
        .items_center()
        .child(content)
}

/// The pictures the history's opened image reads show, and the history's
/// column, both resolving pictures through the daemon for `model`'s Task.
fn history_parts(
    model: &Entity<TaskModel>,
    cx: &mut Context<'_, TaskView>,
) -> (Entity<ReadPictures>, ensemblr_ui::timeline::Column) {
    let resolver = pictures::resolver(model.read(cx).app(), model.read(cx).id(), cx);
    let read_pictures = cx.new(|cx| ReadPictures::new(resolver.clone(), cx));
    (read_pictures, column::history(cx.weak_entity(), resolver))
}
