//! What a tab with nothing in it yet shows (phase 8, Builder B): a draft
//! tab's heading, which agent the tab talks to and where it works, at the
//! title size and centred over its composer, the pair centred in the
//! panel, as an empty thread opens in T3 Code.

use ensemblr_client::Readiness;
use ensemblr_core::{HarnessId, WorkspaceId};
use ensemblr_ui::type_ramp::TypeRamp as _;
use gpui::{
    AnyElement, App, FontWeight, IntoElement as _, ParentElement as _, Styled as _, div, px,
};
use gpui_component::{ActiveTheme as _, h_flex, v_flex};

use crate::state::app::AppState;
use crate::strings::chat::timeline as words;

/// The heading's room over the composer, in px: its title line, its
/// second line and the gap to the composer. Fixed, so the composer can
/// centre the pair without measuring it.
pub(crate) const HEADING_ROOM: f32 =
    ensemblr_ui::type_ramp::TITLE.line + 4. + ensemblr_ui::type_ramp::BODY.line + GAP;

/// The room between the heading and the composer, in px.
const GAP: f32 = ensemblr_ui::space::PAGE;

/// The heading of `workspace`'s draft tab, centred, [`HEADING_ROOM`] tall
/// with its lines at the bottom. It names `picked`, the Harness of the
/// model the tab's picker shows, or else the first one that is ready.
pub(crate) fn heading(
    app: &AppState,
    workspace: WorkspaceId,
    picked: Option<HarnessId>,
    cx: &App,
) -> AnyElement {
    let store = app.store();
    let agent = picked.or_else(|| {
        store
            .harnesses()
            .iter()
            .find(|harness| matches!(harness.readiness, Readiness::Ready { .. }))
            .map(|harness| harness.harness)
    });
    let theme = cx.theme();
    let (first, branch) = match (agent, store.workspace(workspace)) {
        (Some(agent), Some(summary)) => (
            words::new_chat(agent),
            Some(summary.branch.as_str().to_owned()),
        ),
        (Some(agent), None) => (words::new_chat(agent), None),
        (None, _) => (words::NO_AGENT.to_owned(), None),
    };
    v_flex()
        .flex_none()
        .w_full()
        .h(px(HEADING_ROOM))
        .justify_end()
        .items_center()
        .gap_1()
        .pb(px(GAP))
        .child(
            div()
                .max_w_full()
                .truncate()
                .text_title()
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(theme.foreground)
                .child(first),
        )
        .children(branch.map(|branch| {
            h_flex()
                .max_w_full()
                .gap_1()
                .text_body()
                .text_color(theme.muted_foreground)
                .child(div().flex_none().child(words::WORKS_ON))
                .child(
                    div()
                        .min_w_0()
                        .truncate()
                        .font_family(theme.mono_font_family.clone())
                        .text_small()
                        .child(branch),
                )
        }))
        .into_any_element()
}

/// The empty state of `workspace`'s draft tab where a card took the
/// composer's place: the heading, at the bottom, over the card.
pub(crate) fn empty_state(app: &AppState, workspace: WorkspaceId, cx: &App) -> AnyElement {
    v_flex()
        .size_full()
        .justify_end()
        .child(heading(app, workspace, None, cx))
        .into_any_element()
}
