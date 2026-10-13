//! What the Task's header and footer hold besides its title: the status mark, the Machine at work, and the Access level and Grant pickers.

use crate::model::grants::{
    ACCESS_CHANGE_NOTE, GRANT_CHANGE_NOTE, access_items, grant_items, grants_label,
    hold_back_grants, hold_back_levels,
};
use crate::state::motion;
use crate::state::task::TaskModel;
use crate::ui::access::{access_menu, grant_menu};
use crate::ui::parts::{brand, brand_text};
use concierge_client::{TaskInfo, TaskStatus};
use concierge_core::Grant;
use gpui::{
    AnyElement, App, Entity, InteractiveElement as _, IntoElement, ParentElement as _, Styled as _,
    div, px,
};
use gpui_component::button::{Button, ButtonVariants as _};
use gpui_component::menu::DropdownMenu as _;
use gpui_component::spinner::Spinner;
use gpui_component::tag::Tag;
use gpui_component::{ActiveTheme as _, Sizable as _, h_flex};

use super::{SHOWN_TOOL_TEXT, WORKING_DOT};

/// What the header says about the Task next to its title. Idle says
/// nothing and Working is a small orange spinner, a still dot when the
/// desktop asks for reduced motion.
pub(super) fn status_mark(status: &TaskStatus, cx: &App) -> Option<AnyElement> {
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
        TaskStatus::Elsewhere { machine } => return Some(elsewhere_mark(machine, cx)),
    };
    Some(tag.xsmall().rounded_full().into_any_element())
}

/// Another Machine is at work on the Task: a quiet spinner, not the brand's
/// orange that says Claude works here, and the Machine's name. This Machine
/// holds the user's messages until it is done (ADR 0077).
pub(super) fn elsewhere_mark(machine: &str, cx: &App) -> AnyElement {
    h_flex()
        .id("elsewhere-mark")
        .debug_selector(|| "elsewhere-mark".to_owned())
        .flex_none()
        .gap_1p5()
        .child(Spinner::new().xsmall().color(cx.theme().muted_foreground))
        .child(
            Tag::secondary()
                .outline()
                .xsmall()
                .rounded_full()
                .child(elsewhere_label(machine)),
        )
        .into_any_element()
}

/// What the Task says while another Machine is at work on it.
pub(crate) fn elsewhere_label(machine: &str) -> String {
    format!("At work on {machine}")
}

/// Claude is at work: the brand's orange spinner, or a dot that holds still.
pub(super) fn working_mark(reduced_motion: bool) -> AnyElement {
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
pub(super) fn access_picker(
    model: &Entity<TaskModel>,
    info: &TaskInfo,
    changing: bool,
) -> impl IntoElement {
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
pub(super) fn grants_picker(model: &Entity<TaskModel>, info: &TaskInfo) -> impl IntoElement {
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
pub(super) fn shortened(text: &str) -> String {
    let mut chars = text.chars();
    let shown: String = chars.by_ref().take(SHOWN_TOOL_TEXT).collect();
    match chars.count() {
        0 => shown,
        left => format!("{shown}\n… {left} more characters"),
    }
}
