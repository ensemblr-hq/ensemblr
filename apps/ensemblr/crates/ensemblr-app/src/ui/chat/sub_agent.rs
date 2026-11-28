//! A sub-agent's place under its timeline, where a root's composer sits
//! (Ensemblr 0.2's read-only strip; `model::chat::sub_agent`): no field and
//! nothing that sends. At the left, Promote to Orchestrator; at the right,
//! quiet, the Harness's mark, the model and the level it runs at as the
//! composer's model control words them, and the context gauge. None of it
//! changes the sub-agent.
//!
//! It draws inside `ChatTabsView`, laid out in the column as the attention
//! card is, so it draws again whenever the summaries or the tabs change:
//! a promotion's answer swaps it for the composer.

use ensemblr_client::SessionSummary;
use ensemblr_ui::composer_frame::CONTROL_GAP;
use ensemblr_ui::parts::Dense as _;
use ensemblr_ui::probe::Probe as _;
use ensemblr_ui::tooltip::{Tip, Tipped as _};
use ensemblr_ui::type_ramp::TypeRamp as _;
use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, App, Entity, InteractiveElement as _, IntoElement, ParentElement as _, Styled as _,
    div, px,
};
use gpui_component::button::Button;
use gpui_component::{ActiveTheme as _, Disableable as _, Icon, h_flex};

use crate::model::chat::TabKey;
use crate::model::chat::composer::{find_model, shows_gauge};
use crate::model::chat::sub_agent::{Kind, takes_messages};
use crate::state::app::AppState;
use crate::state::chat::tabs::TabsModel;
use crate::state::prefs::Prefs;
use crate::strings::chat::sub_agent as words;
use crate::ui::chat::composer::{Gauge, gauge_popover, model_label};
use crate::ui::model_picks::mark;

/// The icon of a Session of `kind`, on its tab and its row in the Agents
/// panel: a chat's bubble, a Manager's bot, a Leaf's leaf.
pub(crate) fn kind_icon(kind: Kind) -> Icon {
    let path = match kind {
        Kind::Chat => "icons/message-square.svg",
        Kind::Manager => "icons/bot.svg",
        Kind::Leaf => "icons/leaf.svg",
    };
    Icon::default().path(path)
}

/// The ink of delegation tree hue `hue` (`model::agents`'s `hue`): one of
/// the theme's chart colours, which read on every surface in light and
/// dark and stay apart for colour-blind eyes.
pub(crate) fn tree_ink(hue: u8, cx: &App) -> gpui::Hsla {
    let theme = cx.theme();
    match hue % 5 {
        0 => theme.chart_1,
        1 => theme.chart_2,
        2 => theme.chart_3,
        3 => theme.chart_4,
        _ => theme.chart_5,
    }
}

/// The strip of the open tab of `tabs`, while it is a sub-agent's.
pub(super) fn strip_of(
    app: &Entity<AppState>,
    tabs: &Entity<TabsModel>,
    cx: &App,
) -> Option<AnyElement> {
    let Some(TabKey::Session(session)) = tabs.read(cx).active() else {
        return None;
    };
    let app = app.read(cx);
    let summary = app
        .store()
        .sessions
        .get(&session)
        .filter(|summary| !takes_messages(summary))?;
    let always = app.chat().preferences.always_show_context;
    // Where it works, when that is a child worktree.
    let worktree = app
        .store()
        .workspace(summary.workspace)
        .and_then(|workspace| {
            let child = crate::model::worktree_marks::of_session(workspace, summary)?;
            Some(crate::strings::worktree_marks::header(
                child.name.as_str(),
                child.branch.as_str(),
                workspace.branch.as_str(),
            ))
        });
    let line = strip(tabs, summary, (always, worktree), cx);
    Some(crate::ui::chat::activity::over(
        tabs.read(cx).timeline(),
        line,
        false,
        cx,
    ))
}

/// `summary`'s strip: Promote at the left, the child worktree it works in
/// beside it, what it runs on at the right;
/// the gauge shows as the composer's does, `always` or once mostly full.
fn strip(
    tabs: &Entity<TabsModel>,
    summary: &SessionSummary,
    (always, worktree): (bool, Option<String>),
    cx: &App,
) -> AnyElement {
    let catalogue = Prefs::get(cx).and_then(|prefs| prefs.config.read(cx).catalogue());
    let entry = catalogue.and_then(|catalogue| find_model(catalogue, summary.model.as_deref()));
    let label = model_label(entry, summary.model.as_deref(), summary.thinking);
    let gauge = shows_gauge(summary.context, always).then_some(Gauge {
        usage: summary.context,
    });
    let muted = cx.theme().muted_foreground;
    h_flex()
        .debug_selector(|| "sub-agent-strip".to_owned())
        .w_full()
        .items_center()
        .gap(px(CONTROL_GAP))
        .child(promote(tabs, summary, cx))
        .when_some(worktree, |line, worktree| {
            line.child(
                h_flex()
                    .id("sub-agent-worktree")
                    .min_w_0()
                    .items_center()
                    .gap_1()
                    .text_small()
                    .text_color(muted)
                    .child(crate::ui::worktree_marks::glyph(cx))
                    .child(div().min_w_0().truncate().child(worktree.clone()))
                    .tip(Tip::new(worktree)),
            )
        })
        .child(
            h_flex()
                .flex_none()
                .ml_auto()
                .items_center()
                .gap(px(CONTROL_GAP))
                .text_small()
                .text_color(muted)
                .child(
                    mark(summary.harness)
                        .icon()
                        .size(px(ensemblr_ui::icon_size::META)),
                )
                .child(div().child(label))
                .when_some(gauge, |line, gauge| {
                    line.child(div().child(words::BETWEEN))
                        .child(gauge_popover(gauge, cx))
                }),
        )
        .into_any_element()
}

/// Promote to Orchestrator, held while the daemon hasn't answered.
fn promote(tabs: &Entity<TabsModel>, summary: &SessionSummary, cx: &App) -> Button {
    let session = summary.id;
    let promoting = tabs.read(cx).is_promoting(session);
    let tabs = tabs.clone();
    Button::new("sub-agent-promote")
        .dense()
        .label(words::PROMOTE)
        .tip(Tip::new(words::PROMOTE_TOOLTIP))
        .loading(promoting)
        .disabled(promoting)
        .probe("sub-agent-promote")
        .on_click(move |_, _, cx| tabs.update(cx, |tabs, cx| tabs.promote(session, cx)))
}
