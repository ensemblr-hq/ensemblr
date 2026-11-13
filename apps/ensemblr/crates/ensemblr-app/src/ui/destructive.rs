//! The one look of an action that destroys something, in a menu and as an
//! inline button: the label and icon in the danger ink. Its confirmation
//! stays the action's own.

use ensemblr_ui::menu::Row;
use ensemblr_ui::state::Fill;
use gpui::App;
use gpui_component::ActiveTheme as _;
use gpui_component::Icon;
use gpui_component::button::{Button, ButtonCustomVariant, ButtonVariants as _};

/// The trash glyph destructive items carry.
const TRASH: &str = "icons/trash.svg";

/// `row` as a destructive menu item: the danger ink, the separator above
/// it, and the trash icon.
pub(crate) fn menu_row(row: Row) -> Row {
    row.icon(Icon::default().path(TRASH)).danger()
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

/// `button`, the one destructive action of a bar: the trash icon and the
/// label in the danger ink on the danger tint at rest, deeper under the
/// pointer and pressed, so it reads as a button without the weight of a
/// solid red one.
pub(crate) fn tinted(button: Button, cx: &App) -> Button {
    let tint = ensemblr_ui::state::danger_tint(cx);
    button.icon(Icon::default().path(TRASH)).custom(
        ButtonCustomVariant::new(cx)
            .color(tint.hover)
            .foreground(cx.theme().danger)
            .hover(tint.pressed)
            .active(tint.pressed),
    )
}

/// `button`, a ghost action in a list where every row repeats it: in the
/// text ink at rest, so a column of them doesn't read as a column of
/// warnings, and on the danger tint under the pointer and pressed, so the
/// one about to be clicked says what it does; its confirmation says what
/// it destroys.
pub(crate) fn quiet_ghost(button: Button, cx: &App) -> Button {
    let tint = ensemblr_ui::state::danger_tint(cx);
    button.custom(
        ButtonCustomVariant::new(cx)
            .foreground(cx.theme().foreground)
            .hover(tint.hover)
            .active(tint.pressed),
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
