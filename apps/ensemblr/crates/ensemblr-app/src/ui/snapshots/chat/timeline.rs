//! The chat tabs' scenes of part B (phase 8): the timeline with every entry kind, streaming, failures, empty, 10,000 entries scrolled up, expanded, Subagents, a clamped prompt (T1–T8), and the approval and question cards (A1–A3).
//!
//! Until part A's `TimelineView` and part C's chat tabs merge, a scene
//! draws the Main window's frame itself: the title band, the real sidebar
//! and the content panel, with the timeline as a bottom-aligned list of
//! `row::row` in the 720 column, and under it the card or a stand-in for
//! the composer (part C's).

use ensemblr_core::WorkspaceId;
use ensemblr_core::timeline::TimelineSeq;
use ensemblr_ui::chrome;
use ensemblr_ui::snapshots::SIZES;
use ensemblr_ui::title_bar::{Chrome, TitleBar};
use ensemblr_ui::window_frame;
use gpui::{
    AnyElement, AnyView, App, AppContext as _, Context, Entity, FontWeight, IntoElement,
    ListOffset, ParentElement as _, Render, SharedString, Styled as _, Window, div, list, px,
};
use gpui_component::{ActiveTheme as _, h_flex, v_flex};

use super::super::{Chromes, Scene, fixtures as app_fixtures};
use super::fixtures;
use crate::model::workspaces::testing::workspace_id;
use crate::state::app::AppState;
use crate::state::chat::timeline::{LiveView, SessionTimeline};
use crate::state::layout::Layout;
use crate::ui::chat::attention::AttentionCard;
use crate::ui::chat::timeline::{empty, row};
use crate::ui::sidebar::Sidebar;

/// The sidebar's width at first launch.
const SIDEBAR: f32 = 252.;
/// The timeline column, and its padding each side.
const COLUMN: f32 = 720.;
const COLUMN_PAD: f32 = 24.;
/// The composer stand-in's height: Concierge's composer with one line.
const COMPOSER: f32 = 88.;

/// This part's scenes.
pub(super) fn scenes() -> Vec<Scene> {
    let scene = |name, build| Scene {
        name,
        sizes: &SIZES,
        chromes: Chromes::Both,
        build,
    };
    vec![
        scene("timeline-kinds", kinds),
        scene("timeline-streaming", streaming),
        scene("timeline-failures", failures),
        scene("timeline-empty", empty_tab),
        scene("timeline-long", long),
        scene("timeline-expanded-all", expanded_all),
        scene("timeline-subagents", subagents),
        scene("timeline-prompt-clamped", clamped),
        scene("approval-pending", approval),
        scene("question-single", question_single),
        scene("question-multi-other", question_multi),
    ]
}

/// What the centre shows under the timeline.
enum Slot {
    /// Part C's composer, as a frame of its height.
    Composer,
    /// A card in the composer's place.
    Card(Entity<AttentionCard>),
}

/// What the centre shows.
enum Centre {
    /// A tab's timeline, and its slot.
    Timeline(Entity<SessionTimeline>, Slot),
    /// A draft tab of `workspace`.
    Empty(WorkspaceId),
}

/// The Main window as phase 8 will draw it, from the parts this part has.
struct TimelineScene {
    app: Entity<AppState>,
    chrome: Chrome,
    sidebar: Entity<Sidebar>,
    centre: Centre,
}

impl Render for TimelineScene {
    fn render(&mut self, _: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
        let centre = match &self.centre {
            Centre::Timeline(timeline, slot) => {
                let slot = match slot {
                    Slot::Composer => composer(cx),
                    Slot::Card(card) => card.clone().into_any_element(),
                };
                column(timeline_list(timeline, cx), slot)
            }
            Centre::Empty(workspace) => column(
                empty::empty_state(self.app.read(cx), *workspace, cx),
                composer(cx),
            ),
        };
        v_flex()
            .size_full()
            .text_color(cx.theme().foreground)
            .child(TitleBar::new(self.chrome).center(breadcrumb(self.app.read(cx), cx)))
            .child(
                h_flex()
                    .flex_1()
                    .min_h_0()
                    .child(
                        div()
                            .w(px(SIDEBAR))
                            .h_full()
                            .flex_none()
                            .child(self.sidebar.clone()),
                    )
                    .child(chrome::panel(false, centre, cx)),
            )
    }
}

/// The timeline column over its slot, both 720 at most and centred.
fn column(timeline: AnyElement, slot: AnyElement) -> AnyElement {
    v_flex()
        .size_full()
        .items_center()
        .child(
            div()
                .flex_1()
                .min_h_0()
                .w_full()
                .max_w(px(COLUMN + 2. * COLUMN_PAD))
                .px(px(COLUMN_PAD))
                .child(timeline),
        )
        .child(
            div()
                .flex_none()
                .w_full()
                .max_w(px(COLUMN + 2. * COLUMN_PAD))
                .px(px(COLUMN_PAD))
                .pb_3()
                .child(slot),
        )
        .into_any_element()
}

/// The rows, bottom aligned in the timeline's own list state, each drawn
/// by `row::row`, as part A's `TimelineView` draws them.
fn timeline_list(timeline: &Entity<SessionTimeline>, cx: &App) -> AnyElement {
    let state = timeline.read(cx).list().clone();
    let timeline = timeline.clone();
    list(state, move |ix, window, cx| {
        let shown = timeline.read(cx).rows().get(ix).cloned();
        shown.map_or_else(
            || gpui::Empty.into_any_element(),
            |shown| row::row(&shown, &timeline, window, cx),
        )
    })
    .size_full()
    .into_any_element()
}

/// Part C's composer, as a frame of its size, until C lands.
fn composer(cx: &App) -> AnyElement {
    ensemblr_ui::parts::attention_card(cx)
        .h(px(COMPOSER))
        .border_color(cx.theme().input)
        .child(
            div()
                .text_size(px(14.))
                .text_color(cx.theme().muted_foreground)
                .child("Ask for a follow-up…"),
        )
        .into_any_element()
}

/// The title band's middle: the Project and the Workspace.
fn breadcrumb(app: &AppState, cx: &App) -> impl IntoElement {
    let store = app.store();
    let workspace = app.selected().and_then(|id| store.workspace(id));
    let project = workspace
        .and_then(|workspace| store.project(workspace.project))
        .map(|project| SharedString::from(project.name.to_string()));
    h_flex()
        .gap_1p5()
        .text_sm()
        .children(project.map(|project| {
            h_flex()
                .gap_1p5()
                .text_color(cx.theme().muted_foreground)
                .child(project)
                .child("/")
        }))
        .children(workspace.map(|workspace| {
            div()
                .font_weight(FontWeight::SEMIBOLD)
                .child(workspace.name.to_string())
        }))
}

/// A scene of the crowded app showing `centre`, made by `centre` from the
/// app's state.
fn scene(
    chrome: Chrome,
    window: &mut Window,
    cx: &mut App,
    centre: impl FnOnce(&Entity<AppState>, &mut Window, &mut App) -> Centre,
) -> AnyView {
    window_frame::round(window, cx);
    let app = cx.new(|_| app_fixtures::crowded());
    row::reach(&app, cx);
    let layout = cx.new(|_| Layout::in_memory());
    let sidebar = cx.new(|cx| Sidebar::new(app.clone(), layout, cx));
    let centre = centre(&app, window, cx);
    cx.new(|_| TimelineScene {
        app,
        chrome,
        sidebar,
        centre,
    })
    .into()
}

/// A timeline of `rows` with `live` and `detail`, its rows in `open`
/// toggled open.
fn timeline(
    rows: Vec<crate::model::chat::timeline::Row>,
    live: Vec<LiveView>,
    detail: ensemblr_client::SessionDetail,
    open: &[TimelineSeq],
    cx: &mut App,
) -> Entity<SessionTimeline> {
    let timeline =
        cx.new(|_| SessionTimeline::with_rows(fixtures::session(), rows, live, Some(detail)));
    timeline.update(cx, |timeline, cx| {
        for seq in open {
            timeline.toggle(*seq, cx);
        }
    });
    timeline
}

/// T1: every kind, the Edit and a thought open.
fn kinds(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    scene(chrome, window, cx, |_, _, cx| {
        let timeline = timeline(
            fixtures::kinds(),
            Vec::new(),
            fixtures::idle_detail(),
            &fixtures::KINDS_OPEN,
            cx,
        );
        Centre::Timeline(timeline, Slot::Composer)
    })
}

/// T2: a turn running, streaming.
fn streaming(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    scene(chrome, window, cx, |_, _, cx| {
        let live = fixtures::live(cx);
        let timeline = timeline(
            fixtures::streaming(),
            live,
            fixtures::idle_detail(),
            &[],
            cx,
        );
        Centre::Timeline(timeline, Slot::Composer)
    })
}

/// T3: every failure.
fn failures(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    scene(chrome, window, cx, |_, _, cx| {
        let timeline = timeline(
            fixtures::failures(),
            Vec::new(),
            fixtures::read_only_detail(),
            &[],
            cx,
        );
        Centre::Timeline(timeline, Slot::Composer)
    })
}

/// T4: a new draft tab.
fn empty_tab(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    scene(chrome, window, cx, |_, _, _| {
        Centre::Empty(workspace_id(app_fixtures::SELECTED))
    })
}

/// T5: far into a long session, scrolled to where older entries load.
fn long(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    scene(chrome, window, cx, |_, _, cx| {
        let timeline = timeline(
            fixtures::long(),
            Vec::new(),
            fixtures::idle_detail(),
            &[],
            cx,
        );
        timeline.read(cx).list().scroll_to(ListOffset {
            item_ix: 0,
            offset_in_item: px(0.),
        });
        Centre::Timeline(timeline, Slot::Composer)
    })
}

/// T6: after Collapse all, every tool call open.
fn expanded_all(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    scene(chrome, window, cx, |_, _, cx| {
        let timeline = timeline(
            fixtures::kinds(),
            Vec::new(),
            fixtures::idle_detail(),
            &[],
            cx,
        );
        timeline.update(cx, SessionTimeline::collapse_all);
        Centre::Timeline(timeline, Slot::Composer)
    })
}

/// T7: three Subagents started together, the first open.
fn subagents(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    scene(chrome, window, cx, |_, _, cx| {
        let timeline = timeline(
            fixtures::subagents(),
            Vec::new(),
            fixtures::idle_detail(),
            &[fixtures::OPEN_SUBAGENT],
            cx,
        );
        Centre::Timeline(timeline, Slot::Composer)
    })
}

/// T8: a long prompt cut short, with its attachments.
fn clamped(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    scene(chrome, window, cx, |_, _, cx| {
        let timeline = timeline(
            fixtures::clamped(),
            Vec::new(),
            fixtures::idle_detail(),
            &[],
            cx,
        );
        Centre::Timeline(timeline, Slot::Composer)
    })
}

/// A card over `rows` waiting on `detail`.
fn card_scene(
    (rows, detail): (
        Vec<crate::model::chat::timeline::Row>,
        ensemblr_client::SessionDetail,
    ),
    app: &Entity<AppState>,
    cx: &mut App,
) -> (Entity<SessionTimeline>, Entity<AttentionCard>) {
    let timeline = timeline(rows, Vec::new(), detail, &[], cx);
    let card = cx.new(|cx| AttentionCard::new(app.clone(), timeline.clone(), cx));
    (timeline, card)
}

/// A1: the first of two permission requests.
fn approval(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    scene(chrome, window, cx, |app, _, cx| {
        let (timeline, card) = card_scene(fixtures::approvals(), app, cx);
        Centre::Timeline(timeline, Slot::Card(card))
    })
}

/// A2: one Question, the keyboard on the card.
fn question_single(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    scene(chrome, window, cx, |app, window, cx| {
        let (timeline, card) = card_scene(fixtures::questions(false), app, cx);
        card.update(cx, |card, cx| card.scene(&[], None, window, cx));
        Centre::Timeline(timeline, Slot::Card(card))
    })
}

/// A3: the second of two Questions, two options picked, the keyboard on
/// the second, a note written.
fn question_multi(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    scene(chrome, window, cx, |app, window, cx| {
        let (timeline, card) = card_scene(fixtures::questions(true), app, cx);
        card.update(cx, |card, cx| {
            card.scene(
                &[1, 1, 2],
                Some("Keep In review expanded whatever the width."),
                window,
                cx,
            );
        });
        Centre::Timeline(timeline, Slot::Card(card))
    })
}

/// Only this part's scenes, into `target/ui-snapshots/ensemblr/`, as
/// `just ui-snapshots` renders every part's: for working on the rows.
#[test]
#[ignore = "renders on the GPU into target/ui-snapshots; run with just ui-snapshots"]
fn render_the_timeline_scenes() {
    use std::path::Path;

    use ensemblr_ui::snapshots::{Shot, shoot};
    use ensemblr_ui::theme::Look;
    use gpui::size;
    use gpui_component::ThemeMode;

    let dir =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../../target/ui-snapshots/ensemblr");
    for scene in scenes() {
        for &(size_name, width, height) in scene.sizes {
            for (mode_name, mode) in [("light", ThemeMode::Light), ("dark", ThemeMode::Dark)] {
                for (chrome_name, chrome) in scene.chromes.each() {
                    let name = format!("{}-{size_name}-{mode_name}-{chrome_name}", scene.name);
                    let shot = Shot {
                        name: &name,
                        size: size(px(width), px(height)),
                        mode,
                        chrome,
                    };
                    shoot(&dir, &shot, Look::Ensemblr, |window, cx| {
                        let view = (scene.build)(chrome, window, cx);
                        cx.new(|_| super::super::Shown(view))
                    });
                }
            }
        }
    }
}
