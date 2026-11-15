//! A short list of Environments to pick one from, for the copy dialogs: a
//! check beside the chosen one, the Machine's name, how it is reached.

use std::rc::Rc;

use ensemblr_core::EnvironmentId;
use ensemblr_ui::type_ramp::TypeRamp as _;
use gpui::{
    AnyElement, App, ElementId, InteractiveElement as _, IntoElement as _, ParentElement as _,
    SharedString, StatefulInteractiveElement as _, Styled as _, div,
};
use gpui_component::{ActiveTheme as _, Icon, IconName, h_flex, v_flex};

use crate::state::environments::list::Choice;

/// What picking a row does.
pub(crate) type OnPick = Rc<dyn Fn(EnvironmentId, &mut App)>;

/// `choices` as rows, `selected` checked. `prefix` keeps the rows' ids
/// apart from another list's.
pub(crate) fn list(
    prefix: &'static str,
    choices: &[Choice],
    selected: Option<EnvironmentId>,
    on_pick: &OnPick,
    cx: &App,
) -> AnyElement {
    v_flex()
        .gap_1()
        .children(choices.iter().map(|choice| {
            let (pick, id) = (Rc::clone(on_pick), choice.id);
            let chosen = selected == Some(choice.id);
            h_flex()
                .id(ElementId::from(SharedString::from(format!(
                    "{prefix}-{}",
                    choice.name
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
                .hover(|row| row.bg(cx.theme().muted))
                .child(div().w(gpui::px(16.)).children(
                    chosen.then(|| Icon::new(IconName::Check).text_color(cx.theme().primary)),
                ))
                .child(div().text_body().child(choice.name.clone()))
                .on_click(move |_, _, cx| pick(id, cx))
        }))
        .into_any_element()
}
