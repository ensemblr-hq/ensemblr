//! The Board's toolbar: the filter, the Project facet, and the one primary
//! button, New workspace. The freshness stamp and Refresh come with
//! tracker issues (phase 14).

use ensemblr_core::ProjectId;
use gpui::{
    Action as _, Context, Entity, IntoElement, ParentElement as _, SharedString, Styled as _, px,
};
use gpui_component::button::{Button, ButtonVariants as _};
use gpui_component::input::{Input, InputState};
use gpui_component::menu::{DropdownMenu as _, PopupMenuItem};
use gpui_component::{Icon, IconName, Sizable as _, h_flex};

use super::BoardView;
use crate::command::NewWorkspace;
use crate::strings::board as words;

/// The filter's width.
const FILTER_WIDTH: f32 = 240.;

/// The toolbar's height.
pub(super) const HEIGHT: f32 = 52.;

/// The toolbar.
pub(super) fn toolbar(
    view: &BoardView,
    filter: &Entity<InputState>,
    cx: &Context<'_, BoardView>,
) -> impl IntoElement {
    let store = view.app.read(cx).store();
    let projects: Vec<(ProjectId, SharedString)> = store
        .projects()
        .map(|project| (project.id, project.name.as_str().to_owned().into()))
        .collect();
    let facet = view.facet;
    let chosen: SharedString = facet
        .and_then(|facet| projects.iter().find(|(id, _)| *id == facet))
        .map_or_else(|| words::ALL_PROJECTS.into(), |(_, name)| name.clone());
    let board = cx.entity().downgrade();
    let facet_button = Button::new("board-facet")
        .outline()
        .small()
        .label(chosen)
        .dropdown_caret(true)
        .dropdown_menu(move |menu, _, _| {
            let all = {
                let board = board.clone();
                PopupMenuItem::new(words::ALL_PROJECTS)
                    .checked(facet.is_none())
                    .on_click(move |_, _, cx| {
                        let _gone = board.update(cx, |board, cx| board.set_facet(None, cx));
                    })
            };
            projects.iter().fold(
                menu.scrollable(true).item(all).separator(),
                |menu, (id, name)| {
                    let (board, id) = (board.clone(), *id);
                    menu.item(
                        PopupMenuItem::new(name.clone())
                            .checked(facet == Some(id))
                            .on_click(move |_, _, cx| {
                                let _gone =
                                    board.update(cx, |board, cx| board.set_facet(Some(id), cx));
                            }),
                    )
                },
            )
        });
    h_flex()
        .flex_none()
        .h(px(HEIGHT))
        .gap_2()
        .px_4()
        .child(
            Input::new(filter)
                .small()
                .w(px(FILTER_WIDTH))
                .cleanable(true)
                .prefix(Icon::new(IconName::Search).small()),
        )
        .child(facet_button)
        .child(h_flex().flex_1())
        .child(
            Button::new("board-new-workspace")
                .primary()
                .small()
                .icon(IconName::Plus)
                .label(words::NEW_WORKSPACE)
                .on_click(|_, window, cx| window.dispatch_action(NewWorkspace.boxed_clone(), cx)),
        )
}
