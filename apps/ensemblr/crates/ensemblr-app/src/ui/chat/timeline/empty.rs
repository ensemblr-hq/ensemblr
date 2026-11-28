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

/// The heading's first line: the Harness the picker shows, else "New
/// chat" while one is `ready`, else why none can answer.
fn first_line(picked: Option<HarnessId>, ready: bool) -> String {
    match picked {
        Some(agent) => words::new_chat(agent),
        None if ready => crate::strings::chat::tabs::NEW_CHAT.to_string(),
        None => words::NO_AGENT.to_string(),
    }
}

/// The heading of `workspace`'s draft tab, centred, [`HEADING_ROOM`] tall
/// with its lines at the bottom. It names `picked`, the Harness of the
/// model the tab's picker shows; before the catalogue names it, just "New
/// chat", never a guess that the picker could contradict.
pub(crate) fn heading(
    app: &AppState,
    workspace: WorkspaceId,
    picked: Option<HarnessId>,
    cx: &App,
) -> AnyElement {
    let store = app.store();
    let ready = store
        .harnesses()
        .iter()
        .any(|harness| matches!(harness.readiness, Readiness::Ready { .. }));
    let theme = cx.theme();
    let first = first_line(picked, ready);
    // No branch line under "no agent is ready".
    let branch = (picked.is_some() || ready)
        .then(|| store.workspace(workspace))
        .flatten()
        .map(|summary| summary.branch.as_str().to_owned());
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
/// composer's place: the heading, at the bottom, over the card. `picked`
/// as [`heading`] takes it, from the tab's composer.
pub(crate) fn empty_state(
    app: &AppState,
    workspace: WorkspaceId,
    picked: Option<HarnessId>,
    cx: &App,
) -> AnyElement {
    v_flex()
        .size_full()
        .justify_end()
        .child(heading(app, workspace, picked, cx))
        .into_any_element()
}

#[cfg(test)]
mod tests {
    use ensemblr_core::HarnessId;

    use super::first_line;

    #[test]
    fn the_heading_names_the_picked_harness_and_never_guesses_one() {
        assert_eq!(
            first_line(Some(HarnessId::Codex), true),
            "New chat with Codex"
        );
        // The catalogue hasn't named the trigger's model yet.
        assert_eq!(first_line(None, true), "New chat");
        assert_eq!(
            first_line(None, false),
            "No agent is ready: install one and sign in."
        );
    }
}
