//! What the Fleet section is made of: a member's row, the dot that says
//! whether it answers, and the chips for addresses. Plain parts: they hold
//! no state, and the section hands them their actions.

use ensemblr_ui::settings_parts::{chips, code, note};
use ensemblr_ui::type_ramp::TypeRamp as _;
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

/// One member: its name and how it stands, its fingerprint, where it
/// listens, who added it, and `action` (Remove) at the right when it has one.
pub(crate) fn member_row(row: &MemberRow, action: Option<AnyElement>, cx: &App) -> gpui::Div {
    let muted = cx.theme().muted_foreground;
    let who = row
        .added_by
        .as_ref()
        .map(|name| format!("{} {name}", words::ADDED_BY));
    v_flex()
        .gap_2()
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
                .children(action),
        )
        .child(
            h_flex()
                .gap_x_4()
                .gap_y_1()
                .flex_wrap()
                .pl(px(DOT + 12.))
                .child(code(row.fingerprint.clone(), cx).text_color(muted))
                .children(who.map(|text| note(text, cx))),
        )
        .children(
            (!row.addresses.is_empty())
                .then(|| div().pl(px(DOT + 12.)).child(chips(&row.addresses, cx))),
        )
}
