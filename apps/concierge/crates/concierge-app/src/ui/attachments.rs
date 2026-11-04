//! Attachment chips: the file's icon and name, in the composer with a button
//! that takes it off the message, and in the history opening the file the
//! way an Output opens, with the same right-click menu (`ui::file_menu`).

use std::path::Path;

use ensemblr_ui::parts::Dense as _;
use ensemblr_ui::parts::SmallText as _;
use gpui::{
    AnyElement, App, ClickEvent, ElementId, Entity, InteractiveElement as _, IntoElement,
    ParentElement as _, SharedString, StatefulInteractiveElement as _, Styled as _, Window, div,
    px,
};
use gpui_component::button::{Button, ButtonVariants as _};
use gpui_component::tooltip::Tooltip;
use gpui_component::{ActiveTheme as _, IconName, Sizable as _, h_flex};

use crate::state::app::AppState;
use crate::ui::file_menu::{FileTarget, MenuHost, file_element};
use crate::ui::keyboard::Reach as _;
use crate::ui::parts::{file_icon, file_name};

/// A chip's height.
const CHIP_HEIGHT: f32 = 28.;

/// The widest a chip's name gets before it is cut.
const NAME_WIDTH: f32 = 220.;

/// What the button that takes an Attachment off the message does.
pub(crate) type Remove = Box<dyn Fn(&ClickEvent, &mut Window, &mut App)>;

/// What a chip does besides showing the file.
pub(crate) enum ChipAction {
    /// A button on the chip takes the Attachment off the message.
    Remove(Remove),
    /// A click on the chip opens the file, and a right click opens its
    /// menu, from where `MenuHost` says.
    Open(MenuHost, Entity<AppState>),
    /// Nothing: the chip only shows the file, as the Share picker's
    /// preview does.
    Show,
}

/// One Attachment.
pub(crate) fn attachment_chip(
    id: impl Into<ElementId>,
    path: &Path,
    action: ChipAction,
    cx: &App,
) -> AnyElement {
    let tooltip = SharedString::from(path.display().to_string());
    let chip = h_flex()
        .id(id)
        .max_w_full()
        .h(px(CHIP_HEIGHT))
        .gap_1p5()
        .pl_2()
        .rounded_full()
        .border_1()
        .border_color(cx.theme().border)
        .bg(cx.theme().secondary)
        .text_small()
        .text_color(cx.theme().secondary_foreground)
        .tooltip(move |window, cx| Tooltip::new(tooltip.clone()).build(window, cx))
        .child(
            file_icon(path)
                .xsmall()
                .flex_none()
                .text_color(cx.theme().muted_foreground),
        )
        .child(
            div()
                .max_w(px(NAME_WIDTH))
                .min_w_0()
                .truncate()
                .child(file_name(path)),
        );
    match action {
        ChipAction::Remove(remove) => chip
            .pr(px(2.))
            .child(
                Button::new("remove")
                    .ghost()
                    .dense()
                    .icon(IconName::Close)
                    .tooltip("Remove this Attachment")
                    .on_click(remove),
            )
            .into_any_element(),
        ChipAction::Show => chip.pr_2p5().into_any_element(),
        ChipAction::Open(host, app) => {
            let chip = chip
                .reachable()
                .pr_2p5()
                .cursor_pointer()
                .hover(|style| style.bg(cx.theme().secondary_hover));
            file_element(chip, FileTarget::file(path), host, &app)
        }
    }
}
