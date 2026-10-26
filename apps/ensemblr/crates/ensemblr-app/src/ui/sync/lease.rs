//! A Workspace's lease where the user works (phase 16 §3): the second
//! line of its sidebar row and Board card while another Machine has it,
//! the header's pill with Move here, and above the composer the banner that
//! says who has it or what this Machine waits for, and the notice of
//! changes kept as Orphaned refs. Nothing draws while the Workspace is here
//! or nothing syncs.
//!
//! The composer is a cached view, so a watch it keeps beside the banner
//! (as phase 11's plan bar does) notifies it when what the banner shows
//! changes.

use std::collections::HashMap;

use ensemblr_client::WorkspaceSummary;
use ensemblr_core::WorkspaceId;
use ensemblr_ui::title_bar::TitleBar;
use gpui::prelude::FluentBuilder as _;
use gpui::{
    Action as _, AnyElement, App, Context, Entity, FontWeight, Global, InteractiveElement as _,
    IntoElement, ParentElement as _, SharedString, StatefulInteractiveElement as _, Styled as _,
    Subscription, WeakEntity, canvas, div, px,
};
use gpui_component::button::{Button, ButtonVariants as _};
use gpui_component::{ActiveTheme as _, Icon, Sizable as _, h_flex, v_flex};

use crate::command::sync::{
    KeepWorkspaceThere, MoveWorkspaceHere, ShowOrphanedChanges, StopAndMoveWorkspaceHere,
};
use crate::model::sync::{Banner, banner as banner_of, line, orphaned_notice, pill};
use crate::model::{Connection, View};
use crate::state::app::AppState;
use crate::state::chat::composer::ComposerState;
use crate::strings::sync as words;
use crate::ui::setup::{PillTone, pill as status_pill};

/// The icon a Machine is drawn with.
fn machine_icon() -> Icon {
    Icon::new(gpui::assets::IconName::Monitor)
}

/// A sidebar row's or a Board card's second line: who has the Workspace
/// while it isn't here, else the agent's last line.
pub(crate) fn second_line(app: &AppState, summary: &WorkspaceSummary, cx: &App) -> gpui::Div {
    let Some(text) = app.sync().lease(summary.id).and_then(line) else {
        return crate::ui::sidebar::rows::second_line(summary, cx);
    };
    let muted = cx.theme().muted_foreground;
    h_flex()
        .w_full()
        .min_w_0()
        .gap_1()
        .text_size(px(12.))
        .text_color(muted)
        .child(machine_icon().size(px(12.)).text_color(muted))
        .child(div().min_w_0().truncate().child(text))
}

/// `band` with the shown Workspace's lease pill, and Move here where it
/// can move, before the band's other trailing controls.
pub(crate) fn title_band(band: TitleBar, app: &Entity<AppState>, cx: &App) -> TitleBar {
    let app = app.read(cx);
    if app.connection() != Connection::Ready || app.view() != View::Workspace {
        return band;
    }
    let Some(shown) = app
        .target()
        .and_then(|workspace| app.sync().lease(workspace))
        .and_then(pill)
    else {
        return band;
    };
    let detail: SharedString = shown.detail.into();
    let tag = div()
        .id("sync-lease-pill")
        .tooltip(move |window, cx| {
            gpui_component::tooltip::Tooltip::new(detail.clone()).build(window, cx)
        })
        .child(
            h_flex()
                .gap_1()
                .child(status_pill(PillTone::Neutral, shown.words, cx)),
        );
    let band = band.trailing(tag);
    if !shown.move_here {
        return band;
    }
    band.trailing(
        ensemblr_ui::chrome::raised(
            Button::new("sync-move-here")
                .small()
                .h(px(30.))
                .icon(machine_icon())
                .label(words::MOVE_HERE),
            cx,
        )
        .on_click(|_, window, cx| window.dispatch_action(MoveWorkspaceHere.boxed_clone(), cx)),
    )
}

/// The Orphaned refs each Workspace's notice was dismissed at, on this
/// Machine, while the app runs.
#[derive(Default)]
struct Dismissed(HashMap<WorkspaceId, usize>);

impl Global for Dismissed {}

/// How many of `workspace`'s Orphaned refs the user dismissed.
fn dismissed(workspace: WorkspaceId, cx: &App) -> usize {
    cx.try_global::<Dismissed>()
        .and_then(|dismissed| dismissed.0.get(&workspace).copied())
        .unwrap_or_default()
}

/// What the banner and the notice show for the composer's Workspace.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Shown {
    workspace: Option<WorkspaceId>,
    banner: Option<Banner>,
    notice: Option<String>,
    orphaned: usize,
}

impl Shown {
    fn of(app: &AppState, cx: &App) -> Self {
        let workspace = app.selected();
        let view = workspace.and_then(|workspace| app.sync().workspace(workspace));
        Self {
            workspace,
            banner: view.and_then(|view| banner_of(&view.lease)),
            notice: view
                .and_then(|view| orphaned_notice(&view.orphaned, dismissed(view.workspace, cx))),
            orphaned: view.map_or(0, |view| view.orphaned.len()),
        }
    }
}

/// Tells the composer when what its banner shows changes.
pub(crate) struct LeaseWatch {
    composer: WeakEntity<ComposerState>,
    seen: Shown,
    _app: Subscription,
}

impl LeaseWatch {
    fn new(composer: &Entity<ComposerState>, cx: &mut Context<'_, Self>) -> Self {
        let app = composer.read(cx).app().clone();
        let seen = Shown::of(app.read(cx), cx);
        Self {
            composer: composer.downgrade(),
            seen,
            _app: cx.observe(&app, |this: &mut Self, app, cx| {
                let now = Shown::of(app.read(cx), cx);
                if now != this.seen {
                    this.seen = now;
                    if let Some(composer) = this.composer.upgrade() {
                        composer.update(cx, |_, cx| cx.notify());
                    }
                }
            }),
        }
    }
}

/// Above the composer: the lease's banner and the Orphaned-ref notice, and
/// the watch that keeps them current.
pub(crate) fn banner(composer: &Entity<ComposerState>, cx: &App) -> AnyElement {
    let watch = {
        let composer = composer.clone();
        canvas(
            move |_, window, cx| {
                let _watch = window.use_keyed_state("sync-lease-watch", cx, |_, cx| {
                    LeaseWatch::new(&composer, cx)
                });
            },
            |_, (), _, _| {},
        )
        .absolute()
        .size_0()
    };
    let shown = Shown::of(composer.read(cx).app().read(cx), cx);
    let strips: Vec<AnyElement> = [
        shown.banner.map(|banner| strip_of(&banner, cx)),
        shown
            .notice
            .zip(shown.workspace)
            .map(|(notice, workspace)| {
                notice_strip(notice, (workspace, shown.orphaned), composer.clone(), cx)
            }),
    ]
    .into_iter()
    .flatten()
    .collect();
    if strips.is_empty() {
        // Out of the stack's flow, so no gap opens above the composer.
        return watch.into_any_element();
    }
    v_flex()
        .w_full()
        .gap_2()
        .children(strips)
        .child(watch)
        .into_any_element()
}

/// A strip above the composer: an icon, its words and their second line,
/// then its buttons.
fn strip(
    icon: Icon,
    text: String,
    second: Option<String>,
    buttons: Vec<Button>,
    cx: &App,
) -> AnyElement {
    let muted = cx.theme().muted_foreground;
    h_flex()
        .w_full()
        .min_h(px(40.))
        .gap_2()
        .px_3()
        .py_1p5()
        .rounded_lg()
        .border_1()
        .border_color(cx.theme().border)
        .bg(cx.theme().background)
        .child(icon.size(px(16.)).text_color(muted))
        .child(
            v_flex()
                .flex_1()
                .min_w_0()
                .gap_0p5()
                .child(
                    div()
                        .text_sm()
                        .font_weight(FontWeight::MEDIUM)
                        .child(SharedString::from(text)),
                )
                .when_some(second, |words, second| {
                    words.child(
                        div()
                            .text_size(px(12.))
                            .text_color(muted)
                            .child(SharedString::from(second)),
                    )
                }),
        )
        .child(h_flex().flex_none().gap_1().children(buttons))
        .into_any_element()
}

/// The lease's banner.
fn strip_of(banner: &Banner, cx: &App) -> AnyElement {
    let move_here = || {
        Button::new("sync-banner-move-here")
            .small()
            .primary()
            .label(words::MOVE_HERE)
            .on_click(|_, window, cx| window.dispatch_action(MoveWorkspaceHere.boxed_clone(), cx))
    };
    match banner {
        Banner::Elsewhere { text } => strip(
            machine_icon(),
            text.clone(),
            Some(words::BANNER_ELSEWHERE_HINT.to_owned()),
            vec![move_here()],
            cx,
        ),
        Banner::Free => strip(
            machine_icon(),
            words::BANNER_FREE.to_owned(),
            Some(words::BANNER_FREE_HINT.to_owned()),
            vec![move_here()],
            cx,
        ),
        Banner::Waiting { text, parked } => strip(
            machine_icon(),
            text.clone(),
            parked.clone(),
            vec![
                Button::new("sync-banner-stop")
                    .small()
                    .outline()
                    .label(words::STOP_AND_MOVE_HERE)
                    .on_click(|_, window, cx| {
                        window.dispatch_action(StopAndMoveWorkspaceHere.boxed_clone(), cx);
                    }),
                Button::new("sync-banner-keep")
                    .small()
                    .ghost()
                    .label(words::KEEP_IT_THERE)
                    .on_click(|_, window, cx| {
                        window.dispatch_action(KeepWorkspaceThere.boxed_clone(), cx);
                    }),
            ],
            cx,
        ),
        Banner::Moving { text } => strip(machine_icon(), text.clone(), None, Vec::new(), cx),
    }
}

/// The Orphaned-ref notice: Show changes, and Dismiss until another comes;
/// `seen` is the Workspace and how many refs it has now.
fn notice_strip(
    notice: String,
    seen: (WorkspaceId, usize),
    composer: Entity<ComposerState>,
    cx: &App,
) -> AnyElement {
    strip(
        Icon::new(gpui::assets::IconName::GitBranch),
        notice,
        None,
        vec![
            Button::new("sync-orphaned-show")
                .small()
                .outline()
                .label(words::SHOW_CHANGES)
                .on_click(|_, window, cx| {
                    window.dispatch_action(ShowOrphanedChanges.boxed_clone(), cx);
                }),
            Button::new("sync-orphaned-dismiss")
                .small()
                .ghost()
                .label(words::DISMISS)
                .on_click(move |_, _, cx| {
                    let (workspace, count) = seen;
                    cx.default_global::<Dismissed>().0.insert(workspace, count);
                    composer.update(cx, |_, cx| cx.notify());
                }),
        ],
        cx,
    )
}
