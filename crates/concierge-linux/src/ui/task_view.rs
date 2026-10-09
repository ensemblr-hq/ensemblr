//! The Task view: the open Task's history, the answer Claude is writing,
//! its permission requests, its Outputs, and the box the user writes in.
//! The user can hide the Outputs panel; each Task remembers whether it is
//! hidden.

use std::collections::HashSet;
use std::path::{Path, PathBuf};

use concierge_client::{Author, PermissionPrompt, TaskInfo, TaskStatus};
use concierge_core::{ApprovalMode, Grant, OutputChange};
use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, App, AppContext as _, Context, Entity, FontWeight, InteractiveElement as _,
    IntoElement, ParentElement as _, Render, SharedString, StatefulInteractiveElement as _,
    StyleRefinement, Styled, Subscription, WeakEntity, Window, div, px,
};
use gpui_component::button::{Button, ButtonVariants as _};
use gpui_component::input::{InputEvent, Textarea, TextareaState};
use gpui_component::menu::{DropdownMenu as _, PopupMenuItem};
use gpui_component::message_scroller::{MessageScroller, MessageScrollerState};
use gpui_component::scroll::ScrollableElement as _;
use gpui_component::spinner::Spinner;
use gpui_component::tag::Tag;
use gpui_component::text::TextView;
use gpui_component::{
    ActiveTheme as _, Disableable as _, Icon, IconName, Sizable as _, h_flex, v_flex,
};

use crate::model::grants::{
    ACCESS_CHANGE_NOTE, GRANT_CHANGE_NOTE, HELD_BACK, access_items, grant_items, grants_label,
    hold_back_grants, hold_back_levels, widens_approval,
};
use crate::model::tasks;
use crate::model::timeline::{Item, ToolCall};
use crate::state::task::{Sent, TaskModel};
use crate::ui::access::{access_menu, grant_menu};
use crate::ui::folders::{attach_button, folder_strip};
use crate::ui::main_window::ToggleOutputs;
use crate::ui::outputs::outputs_panel;
use crate::ui::parts::{
    OUTPUTS_GLYPH, brand, file_icon, file_name, heading, muted, no_text_selection, tool_icon,
};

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

/// How many rows at the end can change in place: the answer streaming in,
/// and the tool calls whose results just arrived.
const LIVE_ROWS: usize = 4;

/// The open Task.
pub(crate) struct TaskView {
    model: Entity<TaskModel>,
    composer: Entity<TextareaState>,
    rows: Entity<MessageScrollerState>,
    /// The model's rebuild count the rows were laid out for.
    rebuilds: u64,
    /// The tool calls the user opened.
    expanded: HashSet<String>,
    _subscriptions: Vec<Subscription>,
}

impl TaskView {
    pub(crate) fn new(
        model: Entity<TaskModel>,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) -> Self {
        let composer = cx.new(|cx| {
            TextareaState::new(window, cx)
                .placeholder("Ask Claude anything…")
                .submit_on_enter(true)
        });
        let rows = cx.new(|cx| MessageScrollerState::new(row_count(model.read(cx)), cx));
        let rebuilds = model.read(cx).rebuilds();
        let app = model.read(cx).app().clone();
        let subscriptions = vec![
            // A Computer use session starting or ending greys out or brings
            // back what widens this Task.
            cx.observe(&app, |_, _, cx| cx.notify()),
            cx.observe(&model, |this, model, cx| {
                this.lay_out(&model, cx);
                cx.notify();
            }),
            // The box clears once the message is in the history, so a
            // message the daemon refused is still there to send again.
            cx.subscribe_in(&model, window, |this, _, _: &Sent, window, cx| {
                this.composer
                    .update(cx, |composer, cx| composer.set_value("", window, cx));
            }),
            cx.subscribe_in(&composer, window, |this, _, event: &InputEvent, _, cx| {
                if let InputEvent::PressEnter { shift: false, .. } = event {
                    this.send(cx);
                }
            }),
        ];
        Self {
            model,
            composer,
            rows,
            rebuilds,
            expanded: HashSet::new(),
            _subscriptions: subscriptions,
        }
    }

    /// Keeps the rows in step with the model: new rows appended, the live
    /// rows at the end measured again, and everything laid out afresh when
    /// the history was read again.
    fn lay_out(&mut self, model: &Entity<TaskModel>, cx: &mut Context<'_, Self>) {
        let model = model.read(cx);
        let count = row_count(model);
        let rebuilt = model.rebuilds() != self.rebuilds;
        self.rebuilds = model.rebuilds();
        self.rows.update(cx, |rows, cx| {
            let known = rows.item_count();
            if rebuilt || count < known {
                rows.reset(count, cx);
                return;
            }
            if count > known {
                rows.append(count - known, cx);
            }
            rows.remeasure_items(known.min(count).saturating_sub(LIVE_ROWS)..count, cx);
        });
    }

    /// The Task this view shows.
    pub(crate) const fn model(&self) -> &Entity<TaskModel> {
        &self.model
    }

    /// Puts the cursor in the message box.
    pub(crate) fn focus_composer(&self, window: &mut Window, cx: &mut Context<'_, Self>) {
        self.composer
            .update(cx, |composer, cx| composer.focus(window, cx));
    }

    fn send(&mut self, cx: &mut Context<'_, Self>) {
        let text = self.composer.read(cx).value().to_string();
        if text.trim().is_empty() || self.model.read(cx).is_sending() {
            return;
        }
        self.model.update(cx, |model, cx| model.send(text, cx));
    }

    /// Shows the Task's Outputs panel if it is hidden, and hides it if it
    /// is shown. Nothing happens while the Task has no Outputs, so a panel
    /// isn't hidden before the user has seen it.
    pub(crate) fn toggle_outputs(&mut self, cx: &mut Context<'_, Self>) {
        let model = self.model.read(cx);
        if model.timeline().outputs().is_empty() {
            return;
        }
        let (task, app) = (model.id(), model.app().clone());
        app.update(cx, |app, cx| app.toggle_outputs(task, cx));
    }

    fn toggle(&mut self, call: &str, row: usize, cx: &mut Context<'_, Self>) {
        if !self.expanded.remove(call) {
            self.expanded.insert(call.to_owned());
        }
        self.rows.update(cx, |rows, cx| {
            rows.remeasure_items(row..row + 1, cx);
        });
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

    /// The Task's title, its status, its pickers and, once it has Outputs,
    /// the button that shows or hides their panel.
    fn title_row(
        &self,
        info: Option<&TaskInfo>,
        outputs: Option<Outputs>,
        cx: &Context<'_, Self>,
    ) -> impl IntoElement {
        let title = info.map_or(tasks::UNTITLED, tasks::title).to_owned();
        h_flex()
            .id("task-header")
            .h(px(HEADER_HEIGHT))
            .flex_none()
            .gap_1()
            .pl_4()
            .pr_2()
            .border_b_1()
            .border_color(cx.theme().border)
            .child(
                h_flex()
                    .flex_1()
                    .min_w_0()
                    .gap_2()
                    .child(
                        div()
                            .min_w_0()
                            .truncate()
                            .text_base()
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(title),
                    )
                    .children(info.map(|info| status_tag(&info.status))),
            )
            .child(attach_button(&self.model))
            .children(info.map(|info| self.approval_picker(info.approval_mode)))
            .children(info.map(|info| {
                access_picker(&self.model, info, self.model.read(cx).is_changing_access())
            }))
            .children(info.map(|info| grants_picker(&self.model, info)))
            .children(outputs.map(|outputs| outputs_toggle(cx.entity().downgrade(), outputs)))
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

    fn history(&self, cx: &Context<'_, Self>) -> impl IntoElement {
        let view = cx.entity().downgrade();
        MessageScroller::new("timeline", self.rows.clone(), move |index, _, cx| {
            render_row(&view, index, cx)
        })
        .with_row_style(StyleRefinement::default().pb(px(ROW_GAP)))
        .size_full()
    }

    fn footer(
        &self,
        prompts: &[PermissionPrompt],
        working: bool,
        cx: &Context<'_, Self>,
    ) -> impl IntoElement {
        let model = self.model.read(cx);
        let sending = model.is_sending();
        // Why Claude stopped, then whatever request of the user's failed.
        let stopped = match model.info().map(|info| &info.status) {
            Some(TaskStatus::Failed { message }) => Some(format!(
                "Claude stopped: {}. Your next message starts it again.",
                message.trim_end_matches('.')
            )),
            _ => None,
        };
        let error = stopped.into_iter().chain(model.error().map(str::to_owned));
        let view = cx.entity().downgrade();
        let task = self.model.clone();
        no_text_selection(v_flex())
            .flex_none()
            .w_full()
            .px_5()
            .pb_4()
            .pt_1()
            .gap_2p5()
            .items_center()
            .children(prompts.iter().map(|prompt| {
                readable(permission_card(
                    &self.model,
                    prompt,
                    model.is_answering(&prompt.request),
                    model.answers_held_back(cx),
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
            .child(readable(
                v_flex()
                    .rounded_xl()
                    .border_1()
                    .border_color(cx.theme().input)
                    .bg(cx.theme().background)
                    .shadow_sm()
                    .p_1p5()
                    .gap_1()
                    .child(Textarea::new(&self.composer).appearance(false).h(px(56.)))
                    .child(
                        h_flex()
                            .gap_1p5()
                            .pl_2()
                            .child(
                                div()
                                    .flex_1()
                                    .text_xs()
                                    .text_color(cx.theme().muted_foreground.opacity(0.8))
                                    .child("Enter sends · Shift+Enter adds a line"),
                            )
                            .when(working, |row| {
                                row.child(
                                    Button::new("stop")
                                        .small()
                                        .outline()
                                        .icon(IconName::Square)
                                        .label("Stop")
                                        .on_click(move |_, _, cx| {
                                            task.update(cx, TaskModel::interrupt);
                                        }),
                                )
                            })
                            .child(
                                Button::new("send")
                                    .small()
                                    .primary()
                                    .icon(IconName::ArrowUp)
                                    .label("Send")
                                    .loading(sending)
                                    .on_click(move |_, _, cx| {
                                        // The view is gone only when its window closed.
                                        let _gone = view.update(cx, TaskView::send);
                                    }),
                            ),
                    ),
            ))
    }
}

impl Render for TaskView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
        let model = self.model.read(cx);
        let info = model.info().cloned();
        let attached = model.is_attached();
        let empty = row_count(model) == 0;
        let working = info
            .as_ref()
            .is_some_and(|info| info.status == TaskStatus::Working);
        let prompts = model.timeline().prompts().to_vec();
        let outputs: Vec<PathBuf> = model.timeline().outputs().into_iter().cloned().collect();
        let outputs_hidden = model.app().read(cx).layout().outputs_hidden(model.id());
        let toggle = (!outputs.is_empty()).then_some(Outputs {
            count: outputs.len(),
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
                    .child(self.footer(&prompts, working, cx)),
            )
            .when(!outputs.is_empty() && !outputs_hidden, |view| {
                view.child(outputs_panel(&outputs, cx))
            })
    }
}

/// What the header's Outputs button knows: how many Outputs the Task has,
/// and whether their panel is hidden.
#[derive(Clone, Copy)]
struct Outputs {
    count: usize,
    hidden: bool,
}

/// The button that shows or hides the Outputs panel. While the panel is
/// hidden it also says how many Outputs there are, so they aren't lost
/// from sight.
fn outputs_toggle(view: WeakEntity<TaskView>, outputs: Outputs) -> impl IntoElement {
    let tooltip = if outputs.hidden {
        "Show Outputs"
    } else {
        "Hide Outputs"
    };
    Button::new("toggle-outputs")
        .small()
        .ghost()
        .icon(OUTPUTS_GLYPH)
        .when(outputs.hidden, |button| {
            button.label(outputs.count.to_string())
        })
        .tooltip_with_action(tooltip, &ToggleOutputs, None)
        .on_click(move |_, _, cx| {
            // The view is gone only when its window closed.
            let _gone = view.update(cx, TaskView::toggle_outputs);
        })
}

/// How many rows the timeline has: its items, then the answer Claude is
/// writing.
fn row_count(model: &TaskModel) -> usize {
    let timeline = model.timeline();
    timeline.items().len() + usize::from(timeline.partial().is_some())
}

/// `content`, as wide as the history and centred under it.
fn readable(content: impl IntoElement) -> impl IntoElement {
    div().w_full().max_w(px(READING_WIDTH)).child(content)
}

fn centered(content: AnyElement) -> impl IntoElement {
    h_flex()
        .size_full()
        .justify_center()
        .items_center()
        .child(content)
}

fn render_row(view: &WeakEntity<TaskView>, index: usize, cx: &mut App) -> AnyElement {
    let Some(view) = view.upgrade() else {
        return div().into_any_element();
    };
    let this = view.read(cx);
    let timeline = this.model.read(cx).timeline();
    let row = match timeline.items().get(index) {
        Some(Item::Message { author, text }) => message(index, *author, text, cx),
        Some(Item::Tool(tool)) => {
            let expanded = this.expanded.contains(&tool.call);
            tool_row(&view, index, tool, expanded, cx)
        }
        Some(Item::Output { path, change }) => output_row(index, path, *change, cx),
        Some(Item::Notice(text)) => notice_row(text, cx),
        None => match timeline.partial() {
            Some(partial) => v_flex()
                .gap_2()
                .child(TextView::markdown(("partial", index), partial.to_owned()))
                .child(Spinner::new().xsmall().color(brand()))
                .into_any_element(),
            None => div().into_any_element(),
        },
    };
    h_flex()
        .w_full()
        .justify_center()
        .px_5()
        .when(index == 0, Styled::pt_5)
        .text_size(px(CHAT_TEXT_SIZE))
        .child(readable(row))
        .into_any_element()
}

fn message(index: usize, author: Author, text: &str, cx: &App) -> AnyElement {
    match author {
        Author::User => h_flex()
            .justify_end()
            .pt_1()
            .child(
                div()
                    .max_w(px(READING_WIDTH * 0.8))
                    .px_3p5()
                    .py_2()
                    .rounded_xl()
                    .bg(cx.theme().secondary)
                    .text_color(cx.theme().secondary_foreground)
                    .child(text.to_owned()),
            )
            .into_any_element(),
        Author::Claude => TextView::markdown(("message", index), text.to_owned())
            .selectable(true)
            .into_any_element(),
    }
}

fn tool_row(
    view: &Entity<TaskView>,
    index: usize,
    tool: &ToolCall,
    expanded: bool,
    cx: &App,
) -> AnyElement {
    let state: AnyElement = match &tool.result {
        None => Spinner::new().xsmall().into_any_element(),
        Some(result) if result.failed => Icon::new(IconName::CircleX)
            .small()
            .text_color(cx.theme().danger)
            .into_any_element(),
        Some(_) => Icon::new(IconName::Check)
            .small()
            .text_color(cx.theme().success)
            .into_any_element(),
    };
    let call = tool.call.clone();
    let view = view.downgrade();
    v_flex()
        .rounded_lg()
        .border_1()
        .border_color(cx.theme().border)
        .bg(cx.theme().muted.opacity(0.35))
        .text_sm()
        .child(
            h_flex()
                .id(("tool", index))
                .h(px(30.))
                .gap_2()
                .px_2p5()
                .cursor_pointer()
                .rounded_lg()
                .hover(|style| style.bg(cx.theme().muted.opacity(0.8)))
                .on_click(move |_, _, cx| {
                    let _gone = view.update(cx, |view, cx| view.toggle(&call, index, cx));
                })
                .child(
                    Icon::new(tool_icon(&tool.tool))
                        .small()
                        .text_color(cx.theme().muted_foreground),
                )
                .child(
                    div()
                        .font_weight(FontWeight::MEDIUM)
                        .child(tool.tool.clone()),
                )
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .truncate()
                        .font_family(cx.theme().mono_font_family.clone())
                        .text_xs()
                        .text_color(cx.theme().muted_foreground)
                        .child(tool.summary()),
                )
                .child(state)
                .child(
                    Icon::new(if expanded {
                        IconName::ChevronDown
                    } else {
                        IconName::ChevronRight
                    })
                    .small()
                    .text_color(cx.theme().muted_foreground),
                ),
        )
        .when(expanded, |row| {
            row.child(
                v_flex()
                    .gap_2()
                    .px_2p5()
                    .pt_0p5()
                    .pb_2p5()
                    .child(code_block("Input", &tool.input, cx))
                    .children(
                        tool.result
                            .as_ref()
                            .map(|result| code_block("Result", &result.output, cx)),
                    ),
            )
        })
        .into_any_element()
}

fn code_block(label: &'static str, text: &str, cx: &App) -> impl IntoElement {
    v_flex().gap_1().child(heading(label, cx)).child(
        div()
            .px_2p5()
            .py_2()
            .rounded_md()
            .bg(cx.theme().background)
            .border_1()
            .border_color(cx.theme().border)
            .font_family(cx.theme().mono_font_family.clone())
            .text_xs()
            .child(shortened(text)),
    )
}

fn output_row(index: usize, path: &Path, change: OutputChange, cx: &App) -> AnyElement {
    let opened = path.to_path_buf();
    let verb = match change {
        OutputChange::Created => "Created",
        OutputChange::Changed => "Changed",
    };
    h_flex()
        .id(("output-row", index))
        .gap_2()
        .text_sm()
        .text_color(cx.theme().muted_foreground)
        .cursor_pointer()
        .hover(|style| style.text_color(cx.theme().foreground))
        .on_click(move |_, _, cx| cx.open_with_system(&opened))
        .child(file_icon(path).small().text_color(brand()))
        .child(format!("{verb} {}", file_name(path)))
        .into_any_element()
}

fn notice_row(text: &str, cx: &App) -> AnyElement {
    h_flex()
        .gap_3()
        .text_xs()
        .text_color(cx.theme().muted_foreground)
        .child(div().flex_1().h(px(1.)).bg(cx.theme().border))
        .child(text.to_owned())
        .child(div().flex_1().h(px(1.)).bg(cx.theme().border))
        .into_any_element()
}

fn permission_card(
    model: &Entity<TaskModel>,
    prompt: &PermissionPrompt,
    answering: bool,
    held_back: bool,
    cx: &App,
) -> impl IntoElement {
    let tool = prompt
        .display_name
        .clone()
        .unwrap_or_else(|| prompt.tool.clone());
    let allow = (model.clone(), prompt.request.clone());
    let deny = allow.clone();
    v_flex()
        .gap_2p5()
        .p_3()
        .rounded_xl()
        .border_1()
        .border_color(brand().opacity(0.45))
        .bg(brand().opacity(0.07))
        .child(
            h_flex()
                .gap_2()
                .child(Icon::new(tool_icon(&prompt.tool)).text_color(brand()))
                .child(
                    div()
                        .flex_1()
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(format!("Claude wants to use {tool}")),
                )
                .child(
                    Button::new(SharedString::from(format!("deny-{}", prompt.request)))
                        .small()
                        .outline()
                        .label("Deny")
                        .disabled(answering || held_back)
                        .on_click(move |_, _, cx| {
                            let (model, request) = deny.clone();
                            model.update(cx, |model, cx| model.answer(request, false, cx));
                        }),
                )
                .child(
                    Button::new(SharedString::from(format!("allow-{}", prompt.request)))
                        .small()
                        .primary()
                        .label("Allow")
                        .loading(answering)
                        .disabled(held_back)
                        .on_click(move |_, _, cx| {
                            let (model, request) = allow.clone();
                            model.update(cx, |model, cx| model.answer(request, true, cx));
                        }),
                ),
        )
        .children(
            prompt
                .description
                .clone()
                .map(|text| div().text_sm().child(text)),
        )
        .children(prompt.reason.clone().map(|reason| {
            div()
                .text_sm()
                .text_color(cx.theme().muted_foreground)
                .child(reason)
        }))
        .children(held_back.then(|| {
            h_flex()
                .gap_2()
                .text_sm()
                .text_color(cx.theme().muted_foreground)
                .child(Icon::new(IconName::Eye).small())
                .child(format!(
                    "{} Answer it once the session ends.",
                    HELD_BACK.trim_end_matches('.')
                ))
        }))
        .child(
            div()
                .id("permission-input")
                .max_h(px(120.))
                .px_2p5()
                .py_2()
                .rounded_md()
                .bg(cx.theme().background)
                .border_1()
                .border_color(cx.theme().border)
                .font_family(cx.theme().mono_font_family.clone())
                .text_xs()
                .overflow_y_scrollbar()
                .child(shortened(&prompt.input)),
        )
}

fn status_tag(status: &TaskStatus) -> impl IntoElement {
    let accent = brand();
    let tag = match status {
        TaskStatus::Idle => Tag::secondary().child("Idle"),
        TaskStatus::Working => Tag::info().outline().child("Working"),
        TaskStatus::AwaitingApproval => {
            Tag::custom(accent.opacity(0.14), accent, accent.opacity(0.4)).child("Needs you")
        }
        TaskStatus::Failed { .. } => Tag::danger().outline().child("Failed"),
    };
    tag.xsmall().rounded_full()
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
