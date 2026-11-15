//! The Move dialog's list of Environments: a check beside the chosen one,
//! the Machine's name, and a greyed row, with why, for one that can't be
//! reached now.

use std::rc::Rc;

use ensemblr_core::EnvironmentId;
use ensemblr_ui::state::Fill;
use ensemblr_ui::type_ramp::TypeRamp as _;
use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, App, ElementId, InteractiveElement as _, IntoElement as _, ParentElement as _,
    SharedString, StatefulInteractiveElement as _, Styled as _, div, px,
};
use gpui_component::{ActiveTheme as _, Icon, IconName, h_flex, v_flex};

use crate::state::environments::list::Choice;
use crate::strings::moving as words;

/// What picking a row does.
pub(super) type OnPick = Rc<dyn Fn(EnvironmentId, &mut App)>;

/// How far a greyed row fades.
const GREYED: f32 = 0.55;

/// `choices` as rows, `selected` checked, those that aren't ready greyed
/// and unclickable.
pub(super) fn list(
    choices: &[Choice],
    selected: Option<EnvironmentId>,
    on_pick: &OnPick,
    cx: &App,
) -> AnyElement {
    v_flex()
        .gap_1()
        .children(
            choices
                .iter()
                .map(|choice| row(choice, selected, on_pick, cx)),
        )
        .into_any_element()
}

fn row(
    choice: &Choice,
    selected: Option<EnvironmentId>,
    on_pick: &OnPick,
    cx: &App,
) -> impl gpui::IntoElement + use<> {
    let (pick, id) = (Rc::clone(on_pick), choice.id);
    let chosen = selected == Some(choice.id);
    let ready = choice.ready;
    let theme = cx.theme();
    let (primary, border, muted) = (theme.primary, theme.border, theme.muted_foreground);
    let hover = Fill::Hover.color(cx);
    h_flex()
        .id(ElementId::from(SharedString::from(format!(
            "move-to-{}",
            choice.name
        ))))
        .gap_2()
        .px_3()
        .py_2()
        .rounded_lg()
        .border_1()
        .border_color(if chosen { primary } else { border })
        .when(ready, |row| {
            row.cursor_pointer()
                .hover(move |row| row.bg(hover))
                .on_click(move |_, _, cx| pick(id, cx))
        })
        .when(!ready, |row| row.opacity(GREYED))
        .child(
            div()
                .w(px(16.))
                .children(chosen.then(|| Icon::new(IconName::Check).text_color(primary))),
        )
        .child(
            v_flex()
                .min_w_0()
                .child(div().text_body().truncate().child(choice.name.clone()))
                .when(!ready, |column| {
                    column.child(
                        div()
                            .text_small()
                            .text_color(muted)
                            .child(words::UNREACHABLE),
                    )
                }),
        )
}
