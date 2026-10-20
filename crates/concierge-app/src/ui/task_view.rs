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

use concierge_client::{ConnectorScope, PermissionPrompt, TaskInfo, TaskStatus};
use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, App, AppContext as _, Context, Entity, FontWeight, InteractiveElement as _,
    IntoElement, ParentElement as _, Render, StatefulInteractiveElement as _, Styled, Subscription,
    Task, UniformListScrollHandle, Window, div, px,
};
use gpui_component::message_scroller::MessageScrollerState;
use gpui_component::spinner::Spinner;
use gpui_component::{ActiveTheme as _, Icon, IconName, Sizable as _, h_flex, v_flex};

use crate::model::outputs::{self, OutputList, PanelRow};
use crate::model::rows::{Fold, Row, changed, rows};
use crate::model::subagents::running_label;
use crate::model::{tasks, waiting};
use crate::state::connectors::{ConnectorsModel, Target};
use crate::state::presence::{Flipped, Presence};
use crate::state::previews::Previews;
use crate::state::task::{Sent, TaskModel};
use crate::state::transcript::Messages;
use crate::ui::composer::Composer;
use crate::ui::conflicts::conflict_badge;
use crate::ui::connectors::{ConnectorList, Place, connectors_popover};
use crate::ui::folders::{attach_button, folder_strip, places_button};
use crate::ui::outputs::{Outputs, outputs_toggle};
use crate::ui::parts::{brand, no_text_selection};
use crate::ui::question::{Placement, QuestionCard};

mod answered;
mod controls;
mod deleted;
mod history;
mod menu;
mod message;
mod panel;
mod permission;
mod reach;
mod subagents;
#[cfg(test)]
mod tests;
mod transcript;

#[cfg(test)]
pub(crate) use self::menu::transcript_items;

pub(crate) use self::controls::elsewhere_label;
use self::controls::{shortened, status_mark};
use self::permission::permission_card;
use self::reach::reach_picker;

/// The longest tool input or output the Task view shows before cutting it.
const SHOWN_TOOL_TEXT: usize = 4_000;

/// How wide the Task's history gets, so lines stay readable.
const READING_WIDTH: f32 = 720.;

/// The size of the history's text: Claude's answers and the user's
/// messages, a step under the UI's base size.
pub(crate) const CHAT_TEXT_SIZE: f32 = 14.;

/// The space between two rows of the history.
const ROW_GAP: f32 = 12.;

/// The height of the Task's header, and of the Outputs panel's beside it.
pub(crate) const HEADER_HEIGHT: f32 = 44.;

/// The least room the header leaves its title and status before its
/// buttons start to scroll.
const TITLE_ROOM: f32 = 120.;

/// The width of the dot that stands for the spinner under reduced motion.
const WORKING_DOT: f32 = 8.;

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
    /// Whether Claude is on a turn.
    live: bool,
    /// Whether the history ends with the row that says Claude is at work.
    working: bool,
}

/// The open Task.
pub(crate) struct TaskView {
    model: Entity<TaskModel>,
    composer: Entity<Composer>,
    /// Claude's Questions, above the composer while they wait.
    questions: Entity<QuestionCard>,
    rows: Entity<MessageScrollerState>,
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
    /// The Outputs whose first lines the user opened, by their turn's first
    /// item and their path.
    open_lines: HashSet<(usize, PathBuf)>,
    /// The previews of the pictures and files the history shows.
    previews: Entity<Previews>,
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
    /// The Connectors the Task gets, and its list in the header's panel.
    connectors: Entity<ConnectorsModel>,
    connector_list: Entity<ConnectorList>,
    /// Whether the header's Connectors panel is open.
    connectors_open: bool,
    _subscriptions: Vec<Subscription>,
}

impl TaskView {
    pub(crate) fn new(
        model: Entity<TaskModel>,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) -> Self {
        let composer = cx.new(|cx| Composer::new(model.clone(), window, cx));
        // Questions take the keyboard unless the user is writing a message.
        let typing = composer.downgrade();
        let questions = cx.new(|cx| {
            QuestionCard::new(
                model.clone(),
                Placement::MainWindow,
                Box::new(move |_, cx| typing.upgrade().is_none_or(|c| c.read(cx).is_empty(cx))),
                window,
                cx,
            )
        });
        let rows = cx.new(|cx| MessageScrollerState::new(0, cx));
        let previews = cx.new(Previews::new);
        let presence = cx.new(Presence::new);
        let app = model.read(cx).app().clone();
        let task = model.read(cx).id();
        let connectors = cx.new(|cx| {
            ConnectorsModel::new(
                app.clone(),
                Target::Scope(ConnectorScope::Task { task }),
                cx,
            )
        });
        let connector_list = cx.new(|cx| ConnectorList::new(connectors.clone(), Place::Task, cx));
        let subscriptions = vec![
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
            cx.observe(&previews, |this, _, cx| {
                this.measure_outputs(cx);
                cx.notify();
            }),
            // A file that went or came back is previewed again, and its chip
            // turns off or on.
            cx.subscribe(&presence, |this, _, Flipped(paths), cx| {
                this.previews.update(cx, |previews, cx| {
                    for path in paths {
                        previews.refresh(path, cx);
                    }
                });
                this.lay_out_again(cx);
                cx.notify();
            }),
        ];
        let mut view = Self {
            rebuilds: model.read(cx).rebuilds(),
            model,
            composer,
            questions,
            rows,
            shown: Vec::new(),
            laid_out: None,
            open_turns: HashSet::new(),
            open_tools: HashSet::new(),
            open_lines: HashSet::new(),
            previews,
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
            connectors_open: false,
            _subscriptions: subscriptions,
        };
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
            live: model.is_on_a_turn(),
            working: model.is_working(),
        };
        if self.laid_out.replace(laid_out) == Some(laid_out) {
            self.remeasure_answer(cx);
            return;
        }
        let rebuilt = model.rebuilds() != self.rebuilds;
        self.rebuilds = model.rebuilds();
        // A history read again can lose notices only live updates bring, so
        // the turns the user opened may start elsewhere now.
        if rebuilt {
            self.open_turns.clear();
            self.open_lines.clear();
            self.messages.clear();
            self.pointed.set(None);
            self.copied = None;
        }
        let LaidOut { live, working, .. } = laid_out;
        let watched = outputs::watched(model.timeline(), model.elsewhere_files());
        let touches = outputs::touches(model.timeline());
        let listed = OutputList::of(model.timeline(), self.presence.read(cx).gone())
            .with_elsewhere(model.elsewhere_files());
        let shown = rows(
            model.timeline(),
            &Fold {
                live,
                working,
                open_turns: &self.open_turns,
                open_tools: &self.open_tools,
                open_lines: &self.open_lines,
                gone: self.presence.read(cx).gone(),
            },
        );
        self.newest_answer = shown.iter().rev().find_map(|row| match row {
            Row::Item {
                item, answer: true, ..
            } => Some(*item),
            _ => None,
        });
        let before = mem::replace(&mut self.shown, shown);
        let shown = &self.shown;
        self.rows.update(cx, |rows, cx| {
            if rebuilt || rows.item_count() != before.len() {
                rows.reset(shown.len(), cx);
            } else if let Some((replaced, count)) = changed(&before, shown) {
                rows.splice(replaced, count, cx);
            }
        });
        self.remeasure_answer(cx);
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
    #[cfg(test)]
    pub(crate) const fn composer(&self) -> &Entity<Composer> {
        &self.composer
    }

    /// The card of Claude's Questions above the composer.
    #[cfg(test)]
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
        self.model.update(cx, TaskModel::toggle_outputs);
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
        let key = (turn, path.to_path_buf());
        if !self.open_lines.remove(&key) {
            self.open_lines.insert(key);
        }
        self.lay_out_again(cx);
        cx.notify();
    }

    /// Opens a finished turn's work to show its steps, or folds it again.
    /// `turn` is the index of its first item.
    pub(crate) fn toggle_turn(&mut self, turn: usize, cx: &mut Context<'_, Self>) {
        if !self.open_turns.remove(&turn) {
            self.open_turns.insert(turn);
        }
        self.lay_out_again(cx);
        cx.notify();
    }

    fn header(
        &self,
        info: Option<&TaskInfo>,
        outputs: Option<Outputs>,
        cx: &Context<'_, Self>,
    ) -> impl IntoElement {
        let project = info
            .and_then(|info| info.project)
            .and_then(|id| self.model.read(cx).app().read(cx).projects().get(id));
        no_text_selection(v_flex())
            .flex_none()
            .child(self.title_row(info, outputs, cx))
            .children(self.waiting_line(cx).map(|line| waiting_strip(line, cx)))
            .children(info.and_then(|info| folder_strip(&self.model, info, project, cx)))
    }

    /// What the header says about the changes that wait for the turn at
    /// work to end, if any do (ADR 0083).
    fn waiting_line(&self, cx: &Context<'_, Self>) -> Option<String> {
        let model = self.model.read(cx);
        let projects = model.app().read(cx).projects();
        waiting::waiting_line(model.waiting(), |id| {
            projects.get(id).map(|project| project.name.as_str())
        })
    }

    /// The Task's title, its status, its buttons and pickers and, once it
    /// has Outputs, the button that shows or hides their panel. When the
    /// row is too narrow for them all, the title gives way first, down to
    /// [`TITLE_ROOM`]; then the buttons scroll sideways, the mouse wheel
    /// moving them too, rather than run past the view, over the Outputs
    /// panel or out of reach.
    fn title_row(
        &self,
        info: Option<&TaskInfo>,
        outputs: Option<Outputs>,
        cx: &Context<'_, Self>,
    ) -> impl IntoElement {
        let title = info.map_or(tasks::UNTITLED, tasks::title).to_owned();
        h_flex()
            .id("task-header")
            .debug_selector(|| "task-header".to_owned())
            .h(px(HEADER_HEIGHT))
            .flex_none()
            // Only a pane narrower than the title's room has anything to
            // clip; the menus the buttons open draw outside it.
            .overflow_hidden()
            .gap_1()
            .pl_4()
            .pr_2()
            .border_b_1()
            .border_color(cx.theme().border)
            .child(
                h_flex()
                    .debug_selector(|| "task-title".to_owned())
                    .flex_1()
                    .min_w(px(TITLE_ROOM))
                    .gap_2()
                    .child(
                        div()
                            .min_w_0()
                            .truncate()
                            .text_base()
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(title),
                    )
                    .children(info.and_then(|info| status_mark(&info.status, cx)))
                    .children(self.subagents_running(cx))
                    .children(self.project_conflicts(info, cx)),
            )
            // No scrollbar: one would lie over the buttons' lower edge and
            // take their clicks (`docs/gpui.md`).
            .child(
                h_flex()
                    .id("task-controls")
                    .debug_selector(|| "task-controls".to_owned())
                    .min_w_0()
                    .h_full()
                    .overflow_x_scroll()
                    .child(
                        h_flex()
                            .debug_selector(|| "task-buttons".to_owned())
                            .flex_none()
                            .gap_1()
                            .children(info.map(|info| places_button(&self.model, info, cx)))
                            .child(attach_button(&self.model, cx))
                            .children(info.map(|info| {
                                reach_picker(
                                    &self.model,
                                    info,
                                    self.model.read(cx).is_changing_access(),
                                    cx,
                                )
                            }))
                            .children(self.connectors_button(cx))
                            .children(
                                outputs.map(|outputs| outputs_toggle(cx.entity().downgrade(), outputs)),
                            ),
                    ),
            )
    }

    /// How many Connectors the Task gets, opening the list where it can
    /// choose otherwise, once the daemon has said.
    fn connectors_button(&self, cx: &Context<'_, Self>) -> Option<impl IntoElement> {
        let view = cx.entity().downgrade();
        connectors_popover(
            &self.connectors,
            &self.connector_list,
            self.connectors_open,
            move |open, _, cx| {
                let open = *open;
                let _gone = view.update(cx, |view, cx| view.set_connectors_open(open, cx));
            },
            cx,
        )
    }

    /// Opens or closes the header's Connectors panel.
    pub(crate) fn set_connectors_open(&mut self, open: bool, cx: &mut Context<'_, Self>) {
        if self.connectors_open != open {
            self.connectors_open = open;
            cx.notify();
        }
    }

    /// The Connectors the Task gets.
    #[cfg(test)]
    pub(crate) const fn connectors(&self) -> &Entity<ConnectorsModel> {
        &self.connectors
    }

    /// The badge beside the title while the Task's Project holds a Conflict
    /// copy of its Instructions or Memory.
    fn project_conflicts(
        &self,
        info: Option<&TaskInfo>,
        cx: &Context<'_, Self>,
    ) -> Option<AnyElement> {
        let app = self.model.read(cx).app();
        let project = info?
            .project
            .and_then(|id| app.read(cx).projects().get(id))?;
        conflict_badge("task-project", project, app, cx)
    }

    /// How many Subagents are running, beside the status, while any are.
    fn subagents_running(&self, cx: &Context<'_, Self>) -> Option<impl IntoElement> {
        let running = self.model.read(cx).timeline().running().len();
        (running > 0).then(|| {
            div()
                .flex_none()
                .debug_selector(|| "subagents-running".to_owned())
                .text_xs()
                .text_color(cx.theme().muted_foreground)
                .child(running_label(running))
        })
    }

    /// Claude's Questions, the permission requests, what went wrong, and
    /// the composer.
    fn footer(&self, prompts: &[PermissionPrompt], cx: &Context<'_, Self>) -> impl IntoElement {
        let model = self.model.read(cx);
        // Why Claude stopped, then whatever request of the user's failed.
        let stopped = match model.info().map(|info| &info.status) {
            Some(TaskStatus::Failed { message }) => Some(format!(
                "Claude stopped: {}. Your next message starts it again.",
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
            .px_5()
            .pb_4()
            .pt_1()
            .gap_2p5()
            .items_center()
            .when(self.questions.read(cx).is_asking(cx), |footer| {
                footer.child(
                    div()
                        .flex()
                        .flex_col()
                        .min_h_0()
                        .w_full()
                        .max_w(px(READING_WIDTH))
                        .child(self.questions.clone()),
                )
            })
            .children(prompts.iter().map(|prompt| {
                readable(permission_card(
                    &self.model,
                    prompt,
                    model.is_answering(&prompt.request),
                    model.outside_session(cx),
                    cx,
                ))
            }))
            .children(error.map(|error| {
                readable(
                    h_flex()
                        .items_start()
                        .gap_2()
                        .text_sm()
                        .text_color(cx.theme().danger)
                        .child(Icon::new(IconName::CircleAlert).small().flex_none())
                        .child(div().flex_1().min_w_0().child(error)),
                )
            }))
            .child(readable(self.composer.clone()).flex_none())
    }
}

/// The line under the title while changes that widen what the Task can do
/// wait for the turn at work to end.
fn waiting_strip(line: String, cx: &App) -> impl IntoElement {
    h_flex()
        .id("task-waiting")
        .debug_selector(|| "task-waiting".to_owned())
        .flex_none()
        .px_4()
        .py_1()
        .border_b_1()
        .border_color(cx.theme().border)
        .text_xs()
        .text_color(cx.theme().muted_foreground)
        .child(line)
}

impl Render for TaskView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
        let model = self.model.read(cx);
        // Not attached and not coming: no header, no composer, no spinner.
        if model.is_deleted() {
            return self.deleted_screen(cx).into_any_element();
        }
        let info = model.info().cloned();
        let attached = model.is_attached();
        let empty = self.shown.is_empty();
        let prompts = model.timeline().prompts().to_vec();
        let outputs_hidden = model.app().read(cx).layout().outputs_hidden(model.id());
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
                    .child(self.header(info.as_ref(), toggle, cx))
                    .child(div().flex_1().min_h_0().child(if !attached {
                        centered(Spinner::new().into_any_element()).into_any_element()
                    } else if empty {
                        centered(
                            v_flex()
                                .max_w_full()
                                .px_5()
                                .items_center()
                                .gap_2()
                                .child(Icon::new(IconName::Bot).large().text_color(brand()))
                                .child(
                                    div()
                                        .text_sm()
                                        .text_center()
                                        .text_color(cx.theme().muted_foreground)
                                        .child(
                                            "Say what you need. Claude starts with your first message.",
                                        ),
                                )
                                .into_any_element(),
                        )
                        .into_any_element()
                    } else {
                        self.history(cx).into_any_element()
                    }))
                    .child(self.footer(&prompts, cx)),
            )
            .when(!self.outputs.is_empty() && !outputs_hidden, |view| {
                view.child(self.outputs_panel(cx))
            })
            .into_any_element()
    }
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
