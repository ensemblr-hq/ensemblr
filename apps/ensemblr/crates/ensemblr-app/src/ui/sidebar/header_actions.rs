//! A Project header's quick actions, Repository settings and Create
//! Workspace from…, as 0.2's header had them: the two items of its menu
//! (`project_menu`) a user reaches for most, beside the + and shown while
//! the pointer or the keyboard is on the header.

use ensemblr_core::ProjectId;
use ensemblr_ui::nested::Inner;
use ensemblr_ui::probe::Probe as _;
use gpui::prelude::FluentBuilder as _;
use gpui::{
    App, ElementId, Entity, InteractiveElement as _, IntoElement, ParentElement as _, SharedString,
    Styled as _, Window, div, px,
};
use gpui_component::{IconName, h_flex};

use crate::model::sidebar::HEADER_HEIGHT;
use crate::state::app::AppState;
use crate::strings::create_from as words;

/// How far the fill fades in over the name's end, as a row's pin and menu.
const FADE: f32 = 16.;

/// The two buttons, laid over the header's end just before its +, on the
/// header's own `fill`, which fades in over the name's end and the count.
/// They turn visible rather than appear, and stay clear rather than hidden
/// at rest, so Tab still reaches them (as a Workspace row's pin and menu).
pub(super) fn actions(
    app: &Entity<AppState>,
    (id, create_in): (ProjectId, ProjectId),
    (group, keyboard): (&SharedString, bool),
    fill: gpui::Hsla,
) -> gpui::Div {
    let inset = ensemblr_ui::nested::inset(HEADER_HEIGHT);
    let size = ensemblr_ui::nested::size(HEADER_HEIGHT);
    let settings = app.clone();
    let create = app.clone();
    h_flex()
        .absolute()
        .top_0()
        .bottom_0()
        // Up against the +, which keeps its place in the header.
        .right(px(inset + size))
        .group_hover(group.clone(), |actions| actions.opacity(1.))
        .when(!keyboard, |actions| actions.opacity(0.))
        .child(div().w(px(FADE)).h_full().bg(gpui::linear_gradient(
            90.,
            gpui::linear_color_stop(fill.opacity(0.), 0.),
            gpui::linear_color_stop(fill, 1.),
        )))
        .child(
            h_flex()
                .h_full()
                // The header's own gap, so the three read as one set.
                .gap_2()
                .pr_2()
                .bg(fill)
                .child(button(
                    format!("project-settings-{id}"),
                    IconName::Settings,
                    words::REPOSITORY_SETTINGS.get(),
                    move |_, cx| crate::command::settings::open_project_settings(&settings, id, cx),
                ))
                .child(button(
                    format!("project-create-from-{id}"),
                    gpui::assets::IconName::Link,
                    words::CREATE_FROM.get(),
                    move |window, cx| {
                        crate::ui::create_from::open(&create, create_in, window, cx);
                    },
                )),
        )
}

/// One of them, inside the header with one inset above and below, as the
/// + is; its hit target still the 28 px floor.
fn button(
    name: String,
    icon: impl Into<gpui_component::Icon>,
    tip: &'static str,
    act: impl Fn(&mut Window, &mut App) + 'static,
) -> impl IntoElement {
    div()
        .id(ElementId::from(SharedString::from(format!("{name}-slot"))))
        .flex_none()
        .probe(name.clone())
        .child(
            Inner::icon(
                ElementId::from(SharedString::from(name.clone())),
                icon,
                ensemblr_ui::nested::size(HEADER_HEIGHT),
            )
            .selector(name)
            .tip(tip)
            .on_click(move |_, window, cx| act(window, cx)),
        )
}
