//! The Task view: the open Task's history, the answer Claude is writing,
//! its permission requests, its Outputs, and the box the user writes in.

use std::collections::HashSet;
use std::path::{Path, PathBuf};

use concierge_client::{Author, PermissionPrompt, TaskInfo, TaskStatus};
use concierge_core::{AccessLevel, ApprovalMode, Grant, OutputChange};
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
use gpui_component::tooltip::Tooltip;
use gpui_component::{
    ActiveTheme as _, Disableable as _, Icon, IconName, Sizable as _, h_flex, v_flex,
};

use crate::model::tasks;
use crate::model::timeline::{Item, ToolCall};
use crate::state::task::{Sent, TaskModel};
use crate::ui::parts::{brand, heading, muted, tool_icon};

/// The longest tool input or output the Task view shows before cutting it.
const SHOWN_TOOL_TEXT: usize = 4_000;

/// How wide the Task's history gets, so lines stay readable.
const READING_WIDTH: f32 = 760.;

/// The Outputs panel's width.
const OUTPUTS_WIDTH: f32 = 248.;

/// The space between two rows of the history.
const ROW_GAP: f32 = 14.;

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
        let subscriptions = vec![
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

    fn toggle(&mut self, call: &str, row: usize, cx: &mut Context<'_, Self>) {
        if !self.expanded.remove(call) {
            self.expanded.insert(call.to_owned());
        }
        self.rows.update(cx, |rows, cx| {
            rows.remeasure_items(row..row + 1, cx);
        });
        cx.notify();
    }

    fn header(&self, info: Option<&TaskInfo>, cx: &Context<'_, Self>) -> impl IntoElement {
        let title = info.map_or(tasks::UNTITLED, tasks::title).to_owned();
        h_flex()
            .id("task-header")
            .h(px(52.))
            .flex_none()
            .gap_3()
            .px_5()
            .border_b_1()
            .border_color(cx.theme().border)
            .child(
                h_flex()
                    .flex_1()
                    .min_w_0()
                    .gap_3()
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
            .children(info.map(|info| self.approval_picker(info.approval_mode)))
            .children(info.map(|info| access_picker(info.access)))
            .child(grants_picker())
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
            .dropdown_menu(move |menu, _, _| {
                [ApprovalMode::Ask, ApprovalMode::Auto]
                    .into_iter()
                    .fold(menu, |menu, mode| {
                        let model = model.clone();
                        menu.item(
                            PopupMenuItem::new(mode.to_string())
                                .checked(mode == current)
                                .on_click(move |_, _, cx| {
                                    model.update(cx, |model, cx| model.set_approval_mode(mode, cx));
                                }),
                        )
                    })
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
        v_flex()
            .flex_none()
            .w_full()
            .px_6()
            .pb_5()
            .pt_2()
            .gap_3()
            .items_center()
            .children(prompts.iter().map(|prompt| {
                readable(permission_card(
                    &self.model,
                    prompt,
                    model.is_answering(&prompt.request),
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
                    .rounded_2xl()
                    .border_1()
                    .border_color(cx.theme().border)
                    .bg(cx.theme().background)
                    .shadow_md()
                    .p_2()
                    .gap_1()
                    .child(Textarea::new(&self.composer).appearance(false).h(px(64.)))
                    .child(
                        h_flex()
                            .gap_2()
                            .pl_2()
                            .child(
                                div()
                                    .flex_1()
                                    .text_xs()
                                    .text_color(cx.theme().muted_foreground)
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
        h_flex()
            .size_full()
            .child(
                v_flex()
                    .flex_1()
                    .min_w_0()
                    .h_full()
                    .child(self.header(info.as_ref(), cx))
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
            .when(!outputs.is_empty(), |view| {
                view.child(outputs_panel(&outputs, cx))
            })
    }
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
        .px_6()
        .when(index == 0, Styled::pt_6)
        .child(readable(row))
        .into_any_element()
}

fn message(index: usize, author: Author, text: &str, cx: &App) -> AnyElement {
    match author {
        Author::User => h_flex()
            .justify_end()
            .pt_2()
            .child(
                div()
                    .max_w(px(READING_WIDTH * 0.8))
                    .px_4()
                    .py_2p5()
                    .rounded_2xl()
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
        .bg(cx.theme().muted.opacity(0.4))
        .text_sm()
        .child(
            h_flex()
                .id(("tool", index))
                .h(px(34.))
                .gap_2()
                .px_3()
                .cursor_pointer()
                .rounded_lg()
                .hover(|style| style.bg(cx.theme().muted))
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
                        .font_family("monospace")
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
                    .px_3()
                    .pb_3()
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
            .p_3()
            .rounded_md()
            .bg(cx.theme().background)
            .border_1()
            .border_color(cx.theme().border)
            .font_family("monospace")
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
        .child(Icon::new(IconName::File).small().text_color(brand()))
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

fn outputs_panel(outputs: &[PathBuf], cx: &App) -> impl IntoElement {
    v_flex()
        .id("outputs")
        .w(px(OUTPUTS_WIDTH))
        .h_full()
        .flex_none()
        .border_l_1()
        .border_color(cx.theme().border)
        .bg(cx.theme().sidebar)
        .child(
            h_flex()
                .h(px(52.))
                .flex_none()
                .px_4()
                .gap_2()
                .border_b_1()
                .border_color(cx.theme().border)
                .child(heading("Outputs", cx))
                .child(
                    Tag::secondary()
                        .xsmall()
                        .rounded_full()
                        .child(outputs.len().to_string()),
                ),
        )
        .child(
            v_flex()
                .id("output-list")
                .flex_1()
                .min_h_0()
                .p_2()
                .gap_0p5()
                .overflow_y_scrollbar()
                .children(outputs.iter().enumerate().map(|(index, path)| {
                    let opened = path.clone();
                    let full_path = SharedString::from(path.display().to_string());
                    let folder = path
                        .parent()
                        .map(|parent| parent.display().to_string())
                        .unwrap_or_default();
                    h_flex()
                        .id(("output", index))
                        .gap_2()
                        .px_2()
                        .py_1p5()
                        .rounded_md()
                        .cursor_pointer()
                        .hover(|style| style.bg(cx.theme().sidebar_accent))
                        .tooltip(move |window, cx| {
                            Tooltip::new(full_path.clone()).build(window, cx)
                        })
                        .on_click(move |_, _, cx| cx.open_with_system(&opened))
                        .child(Icon::new(IconName::FileText).small().text_color(brand()))
                        .child(
                            v_flex()
                                .min_w_0()
                                .child(div().text_sm().truncate().child(file_name(path)))
                                .child(
                                    div()
                                        .text_xs()
                                        .truncate()
                                        .text_color(cx.theme().muted_foreground)
                                        .child(folder),
                                ),
                        )
                })),
        )
}

fn permission_card(
    model: &Entity<TaskModel>,
    prompt: &PermissionPrompt,
    answering: bool,
    cx: &App,
) -> impl IntoElement {
    let tool = prompt
        .display_name
        .clone()
        .unwrap_or_else(|| prompt.tool.clone());
    let allow = (model.clone(), prompt.request.clone());
    let deny = allow.clone();
    v_flex()
        .gap_3()
        .p_4()
        .rounded_xl()
        .border_1()
        .border_color(brand().opacity(0.6))
        .bg(brand().opacity(0.08))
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
                        .disabled(answering)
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
        .child(
            div()
                .id("permission-input")
                .max_h(px(120.))
                .p_3()
                .rounded_md()
                .bg(cx.theme().background)
                .border_1()
                .border_color(cx.theme().border)
                .font_family("monospace")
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

/// The Access level, and the levels it can't change to until the daemon
/// runs Tasks in a sandbox.
fn access_picker(current: AccessLevel) -> impl IntoElement {
    Button::new("access-level")
        .small()
        .ghost()
        .label(current.to_string())
        .tooltip("How far this Task can reach on your machine")
        .dropdown_caret(true)
        .dropdown_menu(move |menu, _, _| {
            let menu = [
                AccessLevel::Sandboxed,
                AccessLevel::FolderAccess,
                AccessLevel::HomeAccess,
                AccessLevel::FullAccess,
            ]
            .into_iter()
            .fold(menu, |menu, level| {
                menu.item(
                    PopupMenuItem::new(level.to_string())
                        .checked(level == current)
                        .disabled(level != current),
                )
            });
            menu.separator().item(PopupMenuItem::label(
                "The daemon has no sandbox yet, so every Task runs at Full access.",
            ))
        })
}

/// The Grants, which stay off until the daemon can switch them on.
fn grants_picker() -> impl IntoElement {
    Button::new("grants")
        .small()
        .ghost()
        .label("Grants")
        .dropdown_caret(true)
        .dropdown_menu(|menu, _, _| {
            let menu = Grant::ALL.into_iter().fold(menu, |menu, grant| {
                menu.item(
                    PopupMenuItem::new(grant.to_string())
                        .checked(false)
                        .disabled(true),
                )
            });
            menu.separator().item(PopupMenuItem::label(
                "The daemon can't switch Grants on yet.",
            ))
        })
}

fn file_name(path: &Path) -> String {
    path.file_name().map_or_else(
        || path.display().to_string(),
        |name| name.to_string_lossy().into_owned(),
    )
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
