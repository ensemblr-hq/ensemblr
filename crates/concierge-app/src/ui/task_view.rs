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
use concierge_core::{ApprovalMode, Grant};
use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, App, AppContext as _, Context, Entity, FontWeight, InteractiveElement as _,
    IntoElement, ParentElement as _, Render, StatefulInteractiveElement as _, Styled, Subscription,
    Task, Window, div, px,
};
use gpui_component::button::{Button, ButtonVariants as _};
use gpui_component::menu::{DropdownMenu as _, PopupMenuItem};
use gpui_component::message_scroller::MessageScrollerState;
use gpui_component::spinner::Spinner;
use gpui_component::tag::Tag;
use gpui_component::{ActiveTheme as _, Icon, IconName, Sizable as _, h_flex, v_flex};

use crate::model::grants::{
    ACCESS_CHANGE_NOTE, GRANT_CHANGE_NOTE, HELD_BACK, access_items, grant_items, grants_label,
    hold_back_grants, hold_back_levels, widens_approval,
};
use crate::model::outputs::{self, OutputList};
use crate::model::rows::{Fold, Row, changed, rows};
use crate::model::subagents::running_label;
use crate::model::tasks;
use crate::state::connectors::{ConnectorsModel, Target};
use crate::state::motion;
use crate::state::presence::{Flipped, Presence};
use crate::state::previews::Previews;
use crate::state::task::TaskModel;
use crate::state::transcript::Messages;
use crate::ui::access::{access_menu, grant_menu};
use crate::ui::composer::Composer;
use crate::ui::connectors::{ConnectorList, Place, connectors_popover};
use crate::ui::folders::{attach_button, folder_strip, places_button};
use crate::ui::outputs::{Outputs, outputs_panel, outputs_toggle};
use crate::ui::parts::{brand, brand_text, muted, no_text_selection};
use crate::ui::question::{Placement, QuestionCard};

mod answered;
mod deleted;
mod history;
mod menu;
mod message;
mod permission;
mod subagents;
#[cfg(test)]
mod tests;
mod transcript;

#[cfg(test)]
pub(crate) use self::menu::transcript_items;

use self::permission::permission_card;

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
                this.lay_out(cx);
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
            open_turns: HashSet::new(),
            open_tools: HashSet::new(),
            open_lines: HashSet::new(),
            previews,
            presence,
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
    /// it after.
    fn lay_out(&mut self, cx: &mut Context<'_, Self>) {
        let model = self.model.read(cx);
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
        let live = model.is_on_a_turn();
        let working = model.is_working();
        let watched = outputs::watched(model.timeline());
        let touches = outputs::touches(model.timeline());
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
        let streaming = shown.iter().position(|row| *row == Row::Partial);
        self.rows.update(cx, |rows, cx| {
            if rebuilt || rows.item_count() != before.len() {
                rows.reset(shown.len(), cx);
                return;
            }
            if let Some((replaced, count)) = changed(&before, shown) {
                rows.splice(replaced, count, cx);
            }
            if let Some(streaming) = streaming {
                rows.remeasure_items(streaming..streaming + 1, cx);
            }
        });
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

    /// Opens the Outputs panel's Work files, or folds them again.
    pub(crate) fn toggle_work_files(&mut self, cx: &mut Context<'_, Self>) {
        self.work_files_open = !self.work_files_open;
        cx.notify();
    }

    /// Opens a tool call to show its input and result, or closes it.
    pub(crate) fn toggle_tool(&mut self, call: &str, cx: &mut Context<'_, Self>) {
        if !self.open_tools.remove(call) {
            self.open_tools.insert(call.to_owned());
        }
        self.lay_out(cx);
        cx.notify();
    }

    /// Opens a text file's first lines among the Outputs of the turn whose
    /// first item is `turn`, or folds them again.
    pub(crate) fn toggle_lines(&mut self, turn: usize, path: &Path, cx: &mut Context<'_, Self>) {
        let key = (turn, path.to_path_buf());
        if !self.open_lines.remove(&key) {
            self.open_lines.insert(key);
        }
        self.lay_out(cx);
        cx.notify();
    }

    /// Opens a finished turn's work to show its steps, or folds it again.
    /// `turn` is the index of its first item.
    pub(crate) fn toggle_turn(&mut self, turn: usize, cx: &mut Context<'_, Self>) {
        if !self.open_turns.remove(&turn) {
            self.open_turns.insert(turn);
        }
        self.lay_out(cx);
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
            .children(info.and_then(|info| folder_strip(&self.model, &info.folders, project, cx)))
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
                    .children(self.subagents_running(cx)),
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
                            .children(info.map(|info| self.approval_picker(info.approval_mode)))
                            .children(info.map(|info| {
                                access_picker(
                                    &self.model,
                                    info,
                                    self.model.read(cx).is_changing_access(),
                                )
                            }))
                            .children(info.map(|info| grants_picker(&self.model, info)))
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

    fn approval_picker(&self, current: ApprovalMode) -> impl IntoElement {
        let model = self.model.clone();
        Button::new("approval-mode")
            .small()
            .ghost()
            .label(format!("Approval: {current}"))
            .tooltip(
                "Ask approves each write, shell command and outbound action. \
                 Auto doesn't ask inside the Access level.",
            )
            .dropdown_caret(true)
            .dropdown_menu(move |menu, _, cx| {
                let held_back = model.read(cx).held_back(cx);
                let menu =
                    [ApprovalMode::Ask, ApprovalMode::Auto]
                        .into_iter()
                        .fold(menu, |menu, mode| {
                            let model = model.clone();
                            menu.item(
                                PopupMenuItem::new(mode.to_string())
                                    .checked(mode == current)
                                    .disabled(held_back && widens_approval(current, mode))
                                    .on_click(move |_, _, cx| {
                                        model.update(cx, |model, cx| {
                                            model.set_approval_mode(mode, cx);
                                        });
                                    }),
                            )
                        });
                if held_back {
                    menu.separator().item(PopupMenuItem::label(HELD_BACK))
                } else {
                    menu
                }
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
                        .gap_2()
                        .text_sm()
                        .text_color(cx.theme().danger)
                        .child(Icon::new(IconName::CircleAlert).small())
                        .child(error),
                )
            }))
            .child(readable(self.composer.clone()).flex_none())
    }
}

impl Render for TaskView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
        let model = self.model.read(cx);
        // Not attached and not coming: no header, no composer, no spinner.
        if model.is_deleted() {
            return self.deleted_screen(cx).into_any_element();
        }
        let info = model.info().cloned();
        let app = model.app().clone();
        let attached = model.is_attached();
        let empty = self.shown.is_empty();
        let prompts = model.timeline().prompts().to_vec();
        let list = OutputList::of(model.timeline(), self.presence.read(cx).gone());
        let outputs_hidden = model.app().read(cx).layout().outputs_hidden(model.id());
        let toggle = (!list.is_empty()).then_some(Outputs {
            count: list.outputs.len(),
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
                                .items_center()
                                .gap_2()
                                .child(Icon::new(IconName::Bot).large().text_color(brand()))
                                .child(muted(
                                    "Say what you need. Claude starts with your first message.",
                                    cx,
                                ))
                                .into_any_element(),
                        )
                        .into_any_element()
                    } else {
                        self.history(cx).into_any_element()
                    }))
                    .child(self.footer(&prompts, cx)),
            )
            .when(!list.is_empty() && !outputs_hidden, |view| {
                view.child(outputs_panel(
                    &list,
                    self.work_files_open,
                    cx.entity().downgrade(),
                    &app,
                    cx,
                ))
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

/// What the header says about the Task next to its title. Idle says
/// nothing and Working is a small orange spinner, a still dot when the
/// desktop asks for reduced motion.
fn status_mark(status: &TaskStatus, cx: &App) -> Option<AnyElement> {
    let accent = brand();
    let needs = |text: &'static str| {
        Tag::custom(accent.opacity(0.14), brand_text(cx), accent.opacity(0.4)).child(text)
    };
    let tag = match status {
        TaskStatus::Idle => return None,
        TaskStatus::Working => return Some(working_mark(motion::reduced(cx))),
        TaskStatus::AwaitingApproval => needs("Needs you"),
        TaskStatus::AwaitingAnswer => needs("Needs your answer"),
        TaskStatus::Failed { .. } => Tag::danger().outline().child("Failed"),
    };
    Some(tag.xsmall().rounded_full().into_any_element())
}

/// Claude is at work: the brand's orange spinner, or a dot that holds still.
fn working_mark(reduced_motion: bool) -> AnyElement {
    let mark = div().id("working-mark").flex_none();
    if reduced_motion {
        mark.size(px(WORKING_DOT))
            .rounded_full()
            .bg(brand())
            .debug_selector(|| "working-dot".to_owned())
            .into_any_element()
    } else {
        mark.child(Spinner::new().xsmall().color(brand()))
            .debug_selector(|| "working-spinner".to_owned())
            .into_any_element()
    }
}

/// The Access level. The menu says what each level allows and which Grants
/// a lower one switches off; the daemon refuses a level this machine can't
/// sandbox, and the refusal shows under the history.
fn access_picker(model: &Entity<TaskModel>, info: &TaskInfo, changing: bool) -> impl IntoElement {
    let model = model.clone();
    Button::new("access-level")
        .small()
        .ghost()
        .label(info.access.to_string())
        .loading(changing)
        .tooltip("How far this Task can reach on your machine")
        .dropdown_caret(true)
        .dropdown_menu(move |menu, _, cx| {
            let task = model.read(cx);
            let Some(info) = task.info() else {
                return menu;
            };
            let mut items = access_items(info.access, &info.grants);
            if task.held_back(cx) {
                items = hold_back_levels(items);
            }
            let busy = task.is_changing_access();
            let model = model.clone();
            access_menu(
                menu,
                items,
                Some(ACCESS_CHANGE_NOTE),
                busy,
                move |level, cx| {
                    model.update(cx, |model, cx| model.set_access_level(level, cx));
                },
            )
        })
}

/// The Grants. One the Access level or this machine doesn't allow is greyed
/// out with the reason; the daemon still has the last word, and its refusal
/// shows under the history.
fn grants_picker(model: &Entity<TaskModel>, info: &TaskInfo) -> impl IntoElement {
    let model = model.clone();
    Button::new("grants")
        .small()
        .ghost()
        .label(grants_label(&info.grants))
        .tooltip("What this Task can reach past its Access level")
        .dropdown_caret(true)
        .dropdown_menu(move |menu, _, cx| {
            let task = model.read(cx);
            let Some(info) = task.info() else {
                return menu;
            };
            let mut items = grant_items(
                info.access,
                &info.grants,
                task.app().read(cx).grant_statuses(),
            );
            if task.held_back(cx) {
                items = hold_back_grants(items);
            }
            let switching: Vec<Grant> = Grant::ALL
                .into_iter()
                .filter(|grant| task.is_switching(*grant))
                .collect();
            let model = model.clone();
            grant_menu(
                menu,
                items,
                Some(GRANT_CHANGE_NOTE),
                move |grant| switching.contains(&grant),
                move |grant, on, cx| model.update(cx, |model, cx| model.set_grant(grant, on, cx)),
            )
        })
}

/// `text`, cut at [`SHOWN_TOOL_TEXT`] characters with a note saying so.
fn shortened(text: &str) -> String {
    let mut chars = text.chars();
    let shown: String = chars.by_ref().take(SHOWN_TOOL_TEXT).collect();
    match chars.count() {
        0 => shown,
        left => format!("{shown}\n… {left} more characters"),
    }
}
