//! What a tab with nothing in it yet shows (phase 8, Builder B): a draft
//! tab's one sentence over its composer, at the bottom, where the
//! conversation will start (DL §3.1, bottom anchored): which agent the tab
//! talks to, and where it works.

use ensemblr_client::Readiness;
use ensemblr_core::WorkspaceId;
use gpui::{
    AnyElement, App, FontWeight, IntoElement as _, ParentElement as _, Styled as _, div, px,
};
use gpui_component::{ActiveTheme as _, h_flex, v_flex};

use crate::state::app::AppState;
use crate::strings::chat::timeline as words;

/// The empty state of `workspace`'s draft tab.
pub(crate) fn empty_state(app: &AppState, workspace: WorkspaceId, cx: &App) -> AnyElement {
    let store = app.store();
    let agent = store
        .harnesses()
        .iter()
        .find(|harness| matches!(harness.readiness, Readiness::Ready { .. }))
        .map(|harness| harness.harness);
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
        .size_full()
        .justify_end()
        .gap_1()
        .px(px(6.))
        .pb_4()
        .child(
            div()
                .text_size(px(14.))
                .font_weight(FontWeight::MEDIUM)
                .text_color(theme.foreground)
                .child(first),
        )
        .children(branch.map(|branch| {
            h_flex()
                .gap_1p5()
                .text_sm()
                .text_color(theme.muted_foreground)
                .child(div().flex_none().child(words::WORKS_ON))
                .child(
                    div()
                        .min_w_0()
                        .truncate()
                        .font_family(theme.mono_font_family.clone())
                        .text_size(px(12.))
                        .child(branch),
                )
        }))
        .into_any_element()
}
