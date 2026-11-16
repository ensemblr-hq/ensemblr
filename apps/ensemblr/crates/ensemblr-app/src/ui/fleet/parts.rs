//! What the Fleet section is made of: a member's row, the dot that says
//! whether it answers, and the chips for addresses. Plain parts: they hold
//! no state, and the section hands them their actions.

use ensemblr_ui::settings_parts::{chips, code, note};
use ensemblr_ui::type_ramp::TypeRamp as _;
use gpui::prelude::FluentBuilder as _;
use gpui::{AnyElement, App, ParentElement as _, Styled as _, div, px};
use gpui_component::{ActiveTheme as _, h_flex, v_flex};

use crate::model::fleet::{MemberReach, MemberRow};
use crate::strings::fleet as words;

/// The dot's diameter.
const DOT: f32 = 8.;

/// A small dot in the colour that says how the member stands.
pub(crate) fn status_dot(reach: MemberReach, cx: &App) -> gpui::Div {
    let hues = ensemblr_ui::theme::hues(cx);
    let color = match reach {
        MemberReach::ThisMachine | MemberReach::Reachable => hues.finished_text,
        MemberReach::Unreachable => hues.failed_text,
        MemberReach::Checking => cx.theme().muted_foreground.opacity(0.6),
    };
    div().flex_none().size(px(DOT)).rounded_full().bg(color)
}

/// How a member stands, in words.
pub(crate) const fn reach_words(reach: MemberReach) -> &'static str {
    match reach {
        MemberReach::ThisMachine => words::MEMBER_YOU,
        MemberReach::Reachable => words::MEMBER_REACHABLE,
        MemberReach::Unreachable => words::MEMBER_UNREACHABLE,
        MemberReach::Checking => words::MEMBER_CHECKING,
    }
}

/// A member's parts the section hands it: `action`, its ⋯ at the right
/// when it has one, and `addresses`, the disclosure of where it listens,
/// whose chips show under the rest while `open`.
pub(crate) struct MemberParts {
    pub(crate) action: Option<AnyElement>,
    pub(crate) addresses: Option<AnyElement>,
    pub(crate) open: bool,
}

/// One member: its name and how it stands, its ⋯; under them its
/// fingerprint, who added it and how many addresses it has, the addresses
/// themselves only once their disclosure is open.
pub(crate) fn member_row(row: &MemberRow, parts: MemberParts, cx: &App) -> gpui::Div {
    let muted = cx.theme().muted_foreground;
    let who = row
        .added_by
        .as_ref()
        .map(|name| format!("{} {name}", words::ADDED_BY));
    v_flex()
        .gap_1()
        .px_4()
        .py_3()
        .child(
            h_flex()
                .gap_3()
                .items_center()
                .child(status_dot(row.reach, cx))
                .child(
                    h_flex()
                        .flex_1()
                        .min_w_0()
                        .gap_2()
                        .items_baseline()
                        .child(div().text_section().truncate().child(row.name.clone()))
                        .child(note(reach_words(row.reach), cx)),
                )
                .children(parts.action),
        )
        .child(
            h_flex()
                .gap_x_4()
                .flex_wrap()
                .items_center()
                .pl(px(DOT + 12.))
                .child(code(row.fingerprint.clone(), cx).text_color(muted))
                .children(who.map(|text| note(text, cx)))
                .children(parts.addresses),
        )
        .when(parts.open && !row.addresses.is_empty(), |column| {
            column.child(
                div()
                    .pl(px(DOT + 12.))
                    .pt_1()
                    .child(chips(&row.addresses, cx)),
            )
        })
}
