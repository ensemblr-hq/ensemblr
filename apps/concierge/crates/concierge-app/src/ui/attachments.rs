//! Attachment chips: the file's icon and name, in the composer with a button
//! that takes it off the message, and in the history opening the file the
//! way an Output opens, with the same right-click menu (`ui::file_menu`).

use ensemblr_ui::tooltip::{Tip, Tipped as _};
use std::path::Path;

use ensemblr_ui::nested::{self, Inner};
use ensemblr_ui::parts::SmallText as _;
use gpui::{
    AnyElement, App, ClickEvent, ElementId, InteractiveElement as _, IntoElement,
    ParentElement as _, SharedString, Styled as _, Window, div, px,
};
use gpui_component::{ActiveTheme as _, IconName, Sizable as _, h_flex};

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
        .gap_2()
        .pl_2()
        .rounded_full()
        .border_1()
        .border_color(cx.theme().border)
        .bg(cx.theme().secondary)
        .text_small()
        .text_color(cx.theme().secondary_foreground)
        .tip(Tip::code(tooltip.clone()))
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
        // The × one inset from every edge of the chip, its hit target still
        // the floor (`ensemblr_ui::nested`).
        ChipAction::Remove(remove) => chip
            .pr(px(nested::inset(CHIP_HEIGHT)))
            .child(
                Inner::icon("remove", IconName::Close, nested::size(CHIP_HEIGHT))
                    .tip("Remove this Attachment")
                    .on_click(remove),
            )
            .into_any_element(),
        ChipAction::Show => chip.pr_2().into_any_element(),
    }
}
