//! Welcome: the three ways to start, as cards to pick. The pick is kept
//! and done on Ready, once an agent and GitHub are set (phase 15 Q2).

use ensemblr_ui::focus::{ArrowKeys as _, Reach as _};
use ensemblr_ui::state::Fill;
use ensemblr_ui::type_ramp::TypeRamp as _;
use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, App, ElementId, Entity, FontWeight, InteractiveElement as _, IntoElement as _,
    ParentElement as _, SharedString, StatefulInteractiveElement as _, Styled as _, div, px,
};
use gpui_component::{ActiveTheme as _, Icon, IconName, Sizable as _, h_flex, v_flex};

use super::parts::card;
use crate::model::onboarding::{Forges, Start};
use crate::state::onboarding::Onboarding;
use crate::strings::onboarding as words;
use crate::ui::forge_mark::forge_icon;

/// A start card's icon side.
const ICON: f32 = 20.;

/// The three start cards, with `onboarding`'s pick checked in the accent
/// mark; a click on one tells `entity`.
///
/// Tab reaches the cards, ↑ ↓ step them, ↵ or Space picks one. A card not
/// picked takes a fill under the pointer, as the Main window's start cards
/// do, which shows in Dark where the border alone doesn't.
pub(super) fn body(entity: &Entity<Onboarding>, onboarding: &Onboarding, cx: &App) -> AnyElement {
    let picked = onboarding.wizard().start;
    let forges = onboarding.wizard().forges;
    v_flex()
        .gap_2()
        .arrow_keys()
        .children(Start::ALL.map(|start| {
            let chosen = picked == Some(start);
            let entity = entity.clone();
            card(
                ElementId::from(SharedString::from(format!("start-{start:?}"))),
                chosen,
                cx,
            )
            .cursor_pointer()
            .when(!chosen, |card| {
                card.hover(|style| {
                    style
                        .border_color(cx.theme().input)
                        .bg(Fill::Hover.on(cx.theme().background, cx))
                })
            })
            .on_click(move |_, _, cx| {
                entity.update(cx, |onboarding, cx| onboarding.pick(Some(start), cx));
            })
            .child(
                h_flex()
                    .gap_3()
                    .child(
                        icon(start, forges)
                            .size(px(ICON))
                            .text_color(cx.theme().muted_foreground),
                    )
                    .child(
                        v_flex()
                            .flex_1()
                            .min_w_0()
                            .gap_1()
                            .child(
                                div()
                                    .text_body()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .child(words::start_for(start, forges)),
                            )
                            .child(
                                div()
                                    .text_body()
                                    .text_color(cx.theme().muted_foreground)
                                    .child(words::start_line(start)),
                            ),
                    )
                    .when(chosen, |row| {
                        row.child(
                            Icon::new(IconName::Check)
                                .small()
                                .text_color(ensemblr_ui::theme::accent_mark(cx)),
                        )
                    }),
            )
            .reachable()
        }))
        .into_any_element()
}

/// A start's icon: the forge's mark on the forge start, the neutral one
/// when both forges are picked.
///
/// # Arguments
///
/// * `start`: the start the card is for.
/// * `forges`: the forge or forges the forge step sets up.
fn icon(start: Start, forges: Forges) -> Icon {
    match start {
        Start::Github => forge_icon(forges.forge()),
        Start::Folder => Icon::new(IconName::FolderOpen),
        Start::New => Icon::new(IconName::Plus),
    }
}
