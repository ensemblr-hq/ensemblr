//! A chip with a × on it: one entry of a list the user can take apart, as
//! the Fleet's hostnames and a pickup's teams and projects are.

use ensemblr_ui::parts::Dense as _;
use ensemblr_ui::tooltip::{Tip, Tipped as _};
use gpui::{App, ClickEvent, Div, ElementId, IntoElement, ParentElement as _, Styled as _, Window};
use gpui_component::button::{Button, ButtonVariants as _};
use gpui_component::{ActiveTheme as _, Disableable as _, IconName, h_flex};

/// `body` in a chip whose × button calls `remove`.
///
/// `id` names the button, `tip` says what it does and `disabled` holds it
/// while a change is on its way; `cx` reads the theme.
pub(super) fn removable_chip(
    id: impl Into<ElementId>,
    body: impl IntoElement,
    tip: impl Into<Tip>,
    disabled: bool,
    remove: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    cx: &App,
) -> Div {
    h_flex()
        .gap_1()
        .items_center()
        .pl_2()
        .rounded(cx.theme().radius * 0.5)
        .border_1()
        .border_color(cx.theme().border)
        .bg(cx.theme().secondary)
        .child(body)
        .child(
            Button::new(id)
                .dense()
                .ghost()
                .icon(IconName::Close)
                .tip(tip)
                .disabled(disabled)
                .on_click(remove),
        )
}
