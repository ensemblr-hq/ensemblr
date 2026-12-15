//! Quick start's owner select, its loading line and its local-only line:
//! the parts that draw no state of their own.

use ensemblr_core::forge::Forge;
use ensemblr_ui::type_ramp::TypeRamp as _;
use gpui::{AnyElement, App, Entity, IntoElement, ParentElement as _, Styled as _, div, px};
use gpui_component::spinner::Spinner;
use gpui_component::{ActiveTheme as _, Sizable as _, h_flex, v_flex};

use crate::state::app::AppState;
use crate::strings::settings as forge_words;
use crate::ui::avatar::owner_avatar;
use crate::ui::projects::{CONTROL, field};

/// The avatar in the owner select.
const OWNER_AVATAR: f32 = 20.;

/// An owner's picture: its avatar on either forge, the tinted initial until
/// it comes.
pub(super) fn owner_mark(
    app: &Entity<AppState>,
    forge: Forge,
    host: &str,
    owner: &str,
    cx: &mut App,
) -> AnyElement {
    owner_avatar(app, forge, host, owner, px(OWNER_AVATAR), cx)
}

/// The owner select's frame: an input's height, border and corners.
pub(super) fn select_frame(cx: &App) -> gpui::Div {
    let theme = cx.theme();
    h_flex()
        .w_full()
        .h(px(CONTROL))
        .px_3()
        .gap_2()
        .border_1()
        .border_color(theme.input)
        .rounded(theme.radius)
}

/// The owner select while `forge` is asked: the select's frame with a
/// spinner in it, so the dialog keeps its height when the owners come.
pub(super) fn owners_loading(forge: Forge, cx: &App) -> impl IntoElement {
    let muted = cx.theme().muted_foreground;
    select_frame(cx)
        .text_color(muted)
        .child(Spinner::new().small().color(muted))
        .child(
            div()
                .text_body()
                .child(forge_words::quick_start_loading(Some(forge))),
        )
}

/// The owner field with nothing signed in: the one choice there is, and a
/// note on how to get more.
pub(super) fn this_computer_only(cx: &App) -> AnyElement {
    let muted = cx.theme().muted_foreground;
    field(
        forge_words::QUICK_START_OWNER.get(),
        v_flex()
            .gap_2()
            .child(
                select_frame(cx).text_color(muted).child(
                    div()
                        .text_body()
                        .child(forge_words::QUICK_START_THIS_COMPUTER.get()),
                ),
            )
            .child(
                div()
                    .text_body()
                    .text_color(muted)
                    .child(forge_words::QUICK_START_LOCAL_ONLY.get()),
            ),
    )
    .into_any_element()
}
