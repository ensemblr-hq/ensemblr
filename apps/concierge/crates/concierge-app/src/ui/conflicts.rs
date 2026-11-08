//! The badge a Project shows while its Instructions or Memory hold a
//! Conflict copy (ADR 0075): a click lists the copies, and each opens in
//! the user's default app, as an Output does. The daemon lists each copy by
//! its absolute path, so it opens as it is.

use ensemblr_ui::menu::Menu;
use ensemblr_ui::settings_parts::choices::choice_extra;
use ensemblr_ui::tooltip::{Tip, Tipped as _};
use std::path::{Path, PathBuf};

use concierge_client::ProjectInfo;
use ensemblr_ui::parts::Dense as _;
use ensemblr_ui::parts::SmallText as _;
use gpui::{
    AnyElement, App, ElementId, Entity, InteractiveElement as _, IntoElement, MouseButton,
    ParentElement as _, StatefulInteractiveElement as _, Styled as _, Window, div, px,
};
use gpui_component::button::{Button, ButtonVariants as _};
use gpui_component::menu::{DropdownMenu as _, PopupMenu, PopupMenuItem};
use gpui_component::{ActiveTheme as _, Icon, IconName};

use crate::desktop::Action;
use crate::state::app::AppState;
use crate::ui::keyboard::Reach as _;

/// What the badge says a Conflict copy is.
pub(crate) const MESSAGE: &str =
    "Instructions or Memory changed on two Machines. The other version is kept beside it.";

/// The badge of `project`, or `None` while it has no Conflict copies. A press
/// or a click on it is the badge's, not that of the row it sits in.
pub(crate) fn conflict_badge(
    id: impl Into<ElementId>,
    project: &ProjectInfo,
    app: &Entity<AppState>,
    cx: &App,
) -> Option<AnyElement> {
    if project.conflicts.is_empty() {
        return None;
    }
    let id = id.into();
    let (copies, app) = (project.conflicts.clone(), app.clone());
    Some(
        div()
            .id((id.clone(), "conflicts"))
            .debug_selector(|| "conflict-badge".to_owned())
            .flex_none()
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_click(|_, _, cx| cx.stop_propagation())
            .child(
                Button::new((id, "conflicts-button"))
                    .ghost()
                    .dense()
                    .icon(Icon::new(IconName::TriangleAlert).text_color(cx.theme().warning))
                    .tip(MESSAGE)
                    .dropdown_menu(move |menu, window, cx| {
                        copies_menu(menu, &copies, &app, window, cx)
                    }),
            )
            .into_any_element(),
    )
}

/// How wide the menu of Conflict copies is.
const MENU_WIDTH: f32 = 320.;

/// The menu of Conflict copies: what they are, then each copy by its file
/// name, with its path in a tooltip.
fn copies_menu(
    menu: PopupMenu,
    copies: &[PathBuf],
    app: &Entity<AppState>,
    window: &Window,
    cx: &App,
) -> PopupMenu {
    // The note wraps at the menu's width rather than run past it.
    let note = PopupMenuItem::element(|_, cx| {
        div()
            .w(px(MENU_WIDTH - 24.))
            .text_small()
            .text_color(cx.theme().muted_foreground)
            .child(MESSAGE)
    })
    .disabled(true);
    copies
        .iter()
        .enumerate()
        .fold(
            Menu::new()
                .tall_item(note, choice_extra(MENU_WIDTH, 0., MESSAGE))
                .separator(),
            |rows, (index, copy)| {
                let (app, path) = (app.clone(), copy.clone());
                let (name, full_path) = (copy_name(copy), copy.display().to_string());
                rows.item_with_icon(
                    PopupMenuItem::element(move |_, _| {
                        div()
                            .id(("conflict-copy", index))
                            .reachable()
                            .debug_selector(move || format!("conflict-copy-{index}"))
                            .tip(Tip::code(full_path.clone()))
                            .child(name.clone())
                    })
                    .icon(IconName::File)
                    .on_click(move |_, window, cx| {
                        let copy = path.clone();
                        app.update(cx, |app, cx| {
                            app.open_on_desktop(Action::Open(copy), window, cx);
                        });
                    }),
                )
            },
        )
        .build(menu.max_w(px(MENU_WIDTH)), window, cx)
}

/// What a menu item calls the Conflict copy at `path`: its file name.
pub(crate) fn copy_name(path: &Path) -> String {
    path.file_name()
        .unwrap_or(path.as_os_str())
        .to_string_lossy()
        .into_owned()
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use super::copy_name;

    #[test]
    fn a_copy_is_named_by_its_file_not_its_path() {
        assert_eq!(
            copy_name(Path::new("/home/ada/Taxes/CLAUDE.conflict-laptop.md")),
            "CLAUDE.conflict-laptop.md"
        );
        assert_eq!(
            copy_name(Path::new("CLAUDE.conflict-desktop.md")),
            "CLAUDE.conflict-desktop.md"
        );
    }
}
