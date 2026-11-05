//! A permission request Claude is waiting on, as a card above the composer
//! with Allow and Deny, and "Allow for the rest of this Task" on a delete in
//! Auto. The card opens with why Concierge asks and quotes what made it ask
//! (ADR 0084). The history keeps each prompt as one line, once it ended.

use concierge_client::{PermissionAnswer, PermissionPrompt, Resolution};
use concierge_core::AskReason;
use ensemblr_ui::icon_size::Row as _;
use ensemblr_ui::parts::Dense as _;
use ensemblr_ui::parts::SmallText as _;
use ensemblr_ui::status_mark::{self as marks, Shape, Tone};
use gpui::assets::IconName as Lucide;
use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, App, Entity, FontWeight, InteractiveElement as _, IntoElement, ParentElement as _,
    SharedString, Styled as _, WeakEntity, div, px,
};
use gpui_component::Sizable as _;
use gpui_component::button::{Button, ButtonVariants as _};
use gpui_component::scroll::ScrollableElement as _;
use gpui_component::{ActiveTheme as _, Disableable as _, Icon, IconName, h_flex, v_flex};

use super::shortened;
use crate::model::grants::HELD_BACK;
use crate::model::permission::{ALLOW_FOR_TASK, PermissionLine, PromptWhy};
use crate::state::task::TaskModel;
use crate::ui::parts::{NEEDS_YOU_EDGE, attention_card, brand, tool_icon};
use crate::ui::task_view::TaskView;

/// Whether a permission request's raw input shows, and the view that
/// opens and closes it.
pub(super) struct Details {
    pub(super) open: bool,
    pub(super) view: WeakEntity<TaskView>,
}

pub(super) fn permission_card(
    model: &Entity<TaskModel>,
    prompt: &PermissionPrompt,
    answering: bool,
    held_back: bool,
    details: &Details,
    cx: &App,
) -> impl IntoElement {
    let tool = prompt
        .display_name
        .clone()
        .unwrap_or_else(|| prompt.tool.clone());
    let why = PromptWhy::of(prompt);
    let agent = model.read(cx).harness().agent();
    let request = prompt.request.clone();
    // The card leads with what the call does, when Claude said, and says
    // under it what kind of thing it is; the tool's name is in Details.
    let asked = crate::model::permission::asked(&agent.to_string(), &prompt.tool, &tool);
    let (title, subtitle) = match prompt.description.clone() {
        Some(description) => (description, Some(asked)),
        None => (asked, None),
    };
    let lasting = prompt.why == AskReason::PermanentDelete;
    let routine = prompt.why == AskReason::ApprovalMode;
    let toggle = details_toggle(&prompt.request, details);
    // Its edge in the accent: the Task needs the user here.
    attention_card(cx)
        .border_color(brand(cx).opacity(NEEDS_YOU_EDGE))
        .debug_selector(move || format!("permission-{request}"))
        .child(
            h_flex().gap_2().child(
                h_flex()
                    .debug_selector(|| "permission-heading".to_owned())
                    .flex_grow_1()
                    .min_w_0()
                    .gap_2()
                    .child(
                        Icon::new(tool_icon(&prompt.tool))
                            .medium()
                            .text_color(cx.theme().muted_foreground),
                    )
                    .child(
                        v_flex()
                            .min_w_0()
                            .child(div().font_weight(FontWeight::SEMIBOLD).child(title))
                            .children(subtitle.map(|subtitle| {
                                div()
                                    .text_small()
                                    .text_color(cx.theme().muted_foreground)
                                    .child(subtitle)
                            })),
                    ),
            ),
        )
        // The Approval mode's own reason is the routine one: it waits under
        // Details with the raw input. A delete, a reach past the Access
        // level or a Connector set to Ask first says why in the open.
        .when(!routine || details.open, |card| {
            card.child(
            h_flex()
                .debug_selector(|| "permission-why".to_owned())
                .items_start()
                .gap_2()
                .text_body()
                // A delete that can't be undone reads as a warning; every
                // other reason is the plain why, and the routine one a note.
                .when(routine, |row| {
                    row.text_small().text_color(cx.theme().muted_foreground)
                })
                .when(lasting, |row| {
                    row.font_weight(FontWeight::MEDIUM)
                        .text_color(cx.theme().danger)
                        .child(Icon::new(IconName::TriangleAlert).small().flex_none())
                })
                .child(div().flex_1().min_w_0().child(why.sentence.clone())),
            )
        })
        .children(why.trigger.clone().map(|trigger| quoted(&trigger, cx)))
        .child(decision(model, prompt, &why, (answering, held_back), toggle))
        .children(prompt.reason.clone().map(|reason| {
            div()
                .text_body()
                .text_color(cx.theme().muted_foreground)
                .child(reason)
        }))
        .children(held_back.then(|| {
            h_flex()
                .items_start()
                .gap_2()
                .text_body()
                .text_color(cx.theme().muted_foreground)
                .child(Icon::new(IconName::Eye).small().flex_none())
                .child(div().flex_1().min_w_0().child(format!(
                    "{} Answer it once the session ends.",
                    HELD_BACK.trim_end_matches('.')
                )))
        }))
        .when(details.open, |card| {
            card.child(
                div()
                    .id("permission-input")
                    .max_h(px(120.))
                    .px_2()
                    .py_2()
                    .rounded_md()
                    .bg(cx.theme().background)
                    .border_1()
                    .border_color(cx.theme().border)
                    .font_family(cx.theme().mono_font_family.clone())
                    .text_small()
                    .overflow_y_scrollbar()
                    .child(shortened(&prompt.input)),
            )
        })
}

/// "Details", which shows the call's raw input under it, or hides it: what
/// it does is in the title, and why Concierge asks under that.
fn details_toggle(request: &str, details: &Details) -> AnyElement {
    let view = details.view.clone();
    let request = request.to_owned();
    h_flex()
        .child(
            Button::new(SharedString::from(format!("permission-details-{request}")))
                .dense()
                .ghost()
                .icon(if details.open {
                    IconName::ChevronDown
                } else {
                    IconName::ChevronRight
                })
                .label("Details")
                .on_click(move |_, _, cx| {
                    let _gone = view.update(cx, |view, cx| view.toggle_details(&request, cx));
                }),
        )
        .into_any_element()
}

/// Every answer in one row, under what the user decides on: Details on
/// the left, Deny and the ways to allow on the right. They wrap, still on the
/// right, in a card too narrow for one row.
fn decision(
    model: &Entity<TaskModel>,
    prompt: &PermissionPrompt,
    why: &PromptWhy,
    (answering, held_back): (bool, bool),
    details: AnyElement,
) -> AnyElement {
    h_flex()
        .debug_selector(|| "permission-decision".to_owned())
        .flex_wrap()
        .justify_end()
        .gap_2()
        .child(details)
        .child(div().flex_grow_1())
        .child(answers(model, prompt, why, answering, held_back))
        .into_any_element()
}

/// Deny, "Allow for the rest of this Task" when the prompt offers it, and
/// Allow, which reads "Allow once" beside it.
fn answers(
    model: &Entity<TaskModel>,
    prompt: &PermissionPrompt,
    why: &PromptWhy,
    answering: bool,
    held_back: bool,
) -> AnyElement {
    let allow = (model.clone(), prompt.request.clone());
    let deny = allow.clone();
    h_flex()
        .debug_selector(|| "permission-answers".to_owned())
        // The answers wrap together when even a line of their own is too
        // narrow for both.
        .flex_wrap()
        .justify_end()
        .max_w_full()
        .gap_2()
        .child(
            Button::new(SharedString::from(format!("deny-{}", prompt.request)))
                .outline()
                .label("Deny")
                .disabled(answering || held_back)
                .on_click(move |_, _, cx| {
                    let (model, request) = deny.clone();
                    model.update(cx, |model, cx| model.answer(request, false, cx));
                }),
        )
        .children(allow_for_task(model, prompt, why, answering, held_back))
        .child(
            Button::new(SharedString::from(format!("allow-{}", prompt.request)))
                .primary()
                // Beside a lasting permission, this one is for this call.
                .label(if why.allow_for_task.is_some() {
                    "Allow once"
                } else {
                    "Allow"
                })
                .loading(answering)
                .disabled(held_back)
                .on_click(move |_, _, cx| {
                    let (model, request) = allow.clone();
                    model.update(cx, |model, cx| model.answer(request, true, cx));
                }),
        )
        .into_any_element()
}

/// "Allow for the rest of this Task", when the prompt offers it: between
/// Deny and Allow once, its tooltip naming every later call it allows.
fn allow_for_task(
    model: &Entity<TaskModel>,
    prompt: &PermissionPrompt,
    why: &PromptWhy,
    answering: bool,
    held_back: bool,
) -> Option<AnyElement> {
    why.allow_for_task.as_ref()?;
    let for_task = (model.clone(), prompt.request.clone());
    let for_task_id = prompt.request.clone();
    Some(
        h_flex()
            .child(
                Button::new(SharedString::from(format!(
                    "allow-for-task-{}",
                    prompt.request
                )))
                .debug_selector(move || format!("allow-for-task-{for_task_id}"))
                .outline()
                .label(ALLOW_FOR_TASK)
                .tooltip(why.allow_for_task_note().unwrap_or_default())
                .disabled(answering || held_back)
                .on_click(move |_, _, cx| {
                    let (model, request) = for_task.clone();
                    model.update(cx, |model, cx| {
                        model.answer_with(request, PermissionAnswer::AllowForTask, cx);
                    });
                }),
            )
            .into_any_element(),
    )
}

/// The part of the call that made Concierge ask, in monospace under the
/// reason.
fn quoted(trigger: &str, cx: &App) -> AnyElement {
    div()
        .debug_selector(|| "permission-trigger".to_owned())
        .min_w_0()
        .px_2()
        .py_2()
        .rounded_md()
        .bg(cx.theme().muted.opacity(0.5))
        .font_family(cx.theme().mono_font_family.clone())
        .text_small()
        .overflow_hidden()
        .child(trigger.to_owned())
        .into_any_element()
}

/// A prompt that ended, as one quiet line in the history: a shield, why it
/// asked, what it quoted and how it ended.
pub(super) fn permission_line(item: usize, line: &PermissionLine, cx: &App) -> AnyElement {
    // The outcome sits in one place with a mark of its own; what an
    // "Allowed for the rest of this Task" covers goes under the command.
    let (shape, tone, word) = match line.resolution {
        Resolution::Allowed | Resolution::AllowedForTask => {
            (Shape::Check, Tone::Finished, "Allowed")
        }
        Resolution::Denied => (Shape::Triangle, Tone::Failed, "Denied"),
        Resolution::Withdrawn => (Shape::Ring, Tone::Idle, "Withdrawn"),
    };
    let lasting = (line.resolution == Resolution::AllowedForTask).then(|| line.outcome.clone());
    h_flex()
        .debug_selector(move || format!("permission-line-{item}"))
        .items_start()
        .gap_2()
        .px_2()
        .text_small()
        .text_color(cx.theme().muted_foreground)
        .child(
            div()
                .pt(px(2.))
                .flex_none()
                .child(Icon::new(Lucide::Shield).xsmall()),
        )
        .child(
            v_flex()
                .flex_1()
                .min_w_0()
                .gap_1()
                .child(line.sentence.clone())
                .when_some(line.trigger.clone(), |column, trigger| {
                    column.child(
                        div()
                            .truncate()
                            .font_family(cx.theme().mono_font_family.clone())
                            .text_color(cx.theme().secondary_foreground)
                            .child(trigger),
                    )
                })
                .children(lasting),
        )
        .child(
            h_flex()
                .flex_none()
                .gap_2()
                .child(marks::mark(shape, tone, cx))
                .child(
                    div()
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(cx.theme().foreground)
                        .child(word),
                ),
        )
        .into_any_element()
}
