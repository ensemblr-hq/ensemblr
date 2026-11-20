//! A short list of Environments to pick one from, for the copy dialogs: a
//! check beside the chosen one, the Machine's name, how it is reached.

use std::rc::Rc;

use ensemblr_core::EnvironmentId;
use ensemblr_ui::state::Fill;
use ensemblr_ui::type_ramp::TypeRamp as _;
use gpui::{
    AnyElement, App, ElementId, Entity, InteractiveElement as _, IntoElement as _,
    ParentElement as _, SharedString, StatefulInteractiveElement as _, Styled as _, div,
};
use gpui_component::{ActiveTheme as _, Icon, IconName, h_flex, v_flex};

use crate::state::app::AppState;
use crate::state::environments::list::Choice;

/// What picking a row does.
pub(crate) type OnPick = Rc<dyn Fn(EnvironmentId, &mut App)>;

/// `route`'s targets as rows, the selected one checked. `prefix` keeps the
/// rows' ids apart from another list's.
pub(crate) fn list(prefix: &'static str, route: &Route, on_pick: &OnPick, cx: &App) -> AnyElement {
    let app = route.app.read(cx);
    v_flex()
        .gap_1()
        .children(route.targets.iter().map(|choice| {
            let (pick, id) = (Rc::clone(on_pick), choice.id);
            let chosen = route.selected == Some(choice.id);
            let reached = app.environment_route(choice.id).unwrap_or_default();
            h_flex()
                .id(ElementId::from(SharedString::from(format!(
                    "{prefix}-{}",
                    choice.id
                ))))
                .gap_2()
                .px_3()
                .py_2()
                .rounded_lg()
                .cursor_pointer()
                .border_1()
                .border_color(if chosen {
                    cx.theme().primary
                } else {
                    cx.theme().border
                })
                .hover(|row| row.bg(Fill::Hover.color(cx)))
                .child(div().w(gpui::px(16.)).children(
                    chosen.then(|| Icon::new(IconName::Check).text_color(cx.theme().primary)),
                ))
                .child(
                    v_flex()
                        .child(div().text_body().child(choice.name.clone()))
                        .child(
                            div()
                                .text_small()
                                .text_color(cx.theme().muted_foreground)
                                .child(reached),
                        ),
                )
                .on_click(move |_, _, cx| pick(id, cx))
        }))
        .into_any_element()
}

/// What a copy dialog holds about where the copy goes: the app, the
/// Environment copied from, those it can go to and the one picked.
pub(crate) struct Route {
    pub(crate) app: Entity<AppState>,
    pub(crate) from: Choice,
    pub(crate) targets: Vec<Choice>,
    pub(crate) selected: Option<EnvironmentId>,
    /// Whether a copy is running.
    pub(crate) busy: bool,
    /// What went wrong with the last copy.
    pub(crate) error: Option<String>,
}

impl Route {
    /// A route with the first target picked.
    pub(crate) fn new(app: Entity<AppState>, from: Choice, targets: Vec<Choice>) -> Self {
        let selected = targets.first().map(|target| target.id);
        Self {
            app,
            from,
            targets,
            selected,
            busy: false,
            error: None,
        }
    }
}
