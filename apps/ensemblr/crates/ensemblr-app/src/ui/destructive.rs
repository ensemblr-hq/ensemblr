//! The one look of an action that destroys something, in a menu and as an
//! inline button: the label and icon in the danger ink. Its confirmation
//! stays the action's own.

use ensemblr_ui::state::Fill;
use gpui::{App, ParentElement as _, SharedString, Styled as _, div};
use gpui_component::ActiveTheme as _;
use gpui_component::Icon;
use gpui_component::button::{Button, ButtonCustomVariant, ButtonVariants as _};
use gpui_component::menu::PopupMenuItem;

/// The trash glyph destructive items carry.
const TRASH: &str = "icons/trash.svg";

/// A menu item labelled `label` in the danger ink, with the trash icon.
pub(crate) fn menu_item(label: impl Into<SharedString>, cx: &App) -> PopupMenuItem {
    let danger = cx.theme().danger;
    let label = label.into();
    PopupMenuItem::element(move |_, _| div().text_color(danger).child(label.clone()))
        .icon(Icon::default().path(TRASH).text_color(danger))
}

/// `button`, a ghost action, in the danger ink at rest, under the pointer
/// and pressed.
pub(crate) fn ghost(button: Button, cx: &App) -> Button {
    let theme = cx.theme();
    button.custom(
        ButtonCustomVariant::new(cx)
            .foreground(theme.danger)
            .hover(Fill::Quiet.color(cx))
            .active(Fill::QuietPressed.color(cx)),
    )
}

#[cfg(test)]
mod tests {
    use gpui::AssetSource as _;

    #[test]
    fn the_trash_glyph_is_bundled() {
        assert!(
            ensemblr_ui::assets::Assets
                .load(super::TRASH)
                .is_ok_and(|bytes| bytes.is_some())
        );
    }
}
