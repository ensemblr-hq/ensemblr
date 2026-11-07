//! A Workspace's lease where the user works (phase 16 §3): the second
//! line of its sidebar row and Board card while another Machine has it,
//! the header's pill with Move here, and above the composer the banner that
//! says who has it or what this Machine waits for, and the notice of
//! changes kept as Orphaned refs. Nothing draws while the Workspace is here
//! or nothing syncs.
//!
//! The banner is its own cached view. It follows only the sync facts it
//! shows, so typing in the composer does not rebuild it.

#[cfg(test)]
use std::cell::Cell;
use std::collections::HashMap;
#[cfg(test)]
use std::rc::Rc;

use ensemblr_client::WorkspaceSummary;
use ensemblr_core::WorkspaceId;
use ensemblr_ui::parts::Dense as _;
use ensemblr_ui::title_bar::TitleBar;
use ensemblr_ui::tooltip::Tipped as _;
use ensemblr_ui::type_ramp::TypeRamp as _;
use gpui::prelude::FluentBuilder as _;
use gpui::{
    Action as _, AnyElement, App, Context, Entity, FontWeight, Global, InteractiveElement as _,
    IntoElement, ParentElement as _, Render, SharedString, StyleRefinement, Styled as _,
    Subscription, Window, deferred, div, px,
};
use gpui_component::button::{Button, ButtonVariants as _};
use gpui_component::{ActiveTheme as _, Icon, h_flex, v_flex};

use crate::command::sync::{
    KeepWorkspaceThere, MoveWorkspaceHere, ShowOrphanedChanges, StopAndMoveWorkspaceHere,
};
use crate::model::sync::{Banner, banner as banner_of, line, orphaned_notice, pill};
use crate::model::{Connection, View};
use crate::state::app::AppState;
use crate::state::chat::composer::ComposerState;
use crate::strings::sync as words;
use crate::ui::setup::{PillTone, pill as status_pill};

const ONE_LINE_STRIP_HEIGHT: f32 = 40.;
const TWO_LINE_STRIP_HEIGHT: f32 = 56.;
const STRIP_GAP: f32 = 8.;

/// Below this composer width the waiting banner's two actions go on a row
/// under its words, which may wrap to two lines.
const STACK_BELOW: f32 = 640.;
/// A stacked strip's padding above, between and below its rows.
const STACK_PAD: f32 = ensemblr_ui::space::INLINE;
/// The body line, as `text_body` sets it.
const BODY_LINE: f32 = 20.;
/// The quiet second line and its gap, as `text_small` sets it.
const SECOND_LINE: f32 = 18. + ensemblr_ui::space::TIGHT;
/// The icon's side and its gap: the words and the actions start past it.
const ICON_SLOT: f32 = 16. + ensemblr_ui::space::INLINE;
/// What a stacked strip's frame takes from the width: padding and border.
const STRIP_INSET: f32 = 2. * ensemblr_ui::space::STACK + 2.;
/// About how wide a body character sets, to tell one line from two.
const BODY_CHAR: f32 = 7.;

/// How many lines `text` takes in a strip `width` wide: one or two.
fn wrapped_lines(text: &str, width: f32) -> usize {
    let room = (width - STRIP_INSET - ICON_SLOT).max(1.);
    let chars = f32::from(u16::try_from(text.chars().count()).unwrap_or(u16::MAX));
    if chars * BODY_CHAR > room { 2 } else { 1 }
}

/// A stacked strip's height: its words, the quiet line, then the actions.
fn stacked_height(lines: usize, second: bool) -> f32 {
    let lines = if lines > 1 { 2. } else { 1. };
    let second = if second { SECOND_LINE } else { 0. };
    STACK_PAD * 3. + lines * BODY_LINE + second + ensemblr_ui::parts::DENSE_CONTROL
}

/// The icon a Machine is drawn with.
fn machine_icon() -> Icon {
    Icon::new(gpui::assets::IconName::Monitor)
}

/// A Board card's second line: who has the Workspace
/// while it isn't here, else the agent's last line.
pub(crate) fn second_line(app: &AppState, summary: &WorkspaceSummary, cx: &App) -> gpui::Div {
    lease_line(app, summary, cx)
        .unwrap_or_else(|| crate::ui::sidebar::rows::second_line(summary, cx))
}

/// A sidebar row's second line: the lease's line, as [`second_line`],
/// else the row's status, never the branch.
pub(crate) fn status_line(app: &AppState, summary: &WorkspaceSummary, cx: &App) -> gpui::Div {
    lease_line(app, summary, cx)
        .unwrap_or_else(|| crate::ui::sidebar::rows::status_line(summary, cx))
}

/// Where another Machine holds the Workspace, that, with the machine's
/// mark.
fn lease_line(app: &AppState, summary: &WorkspaceSummary, cx: &App) -> Option<gpui::Div> {
    let text = app.sync().lease(summary.id).and_then(line)?;
    let muted = cx.theme().muted_foreground;
    Some(
        h_flex()
            .w_full()
            .min_w_0()
            .gap_1()
            .text_small()
            .text_color(muted)
            .child(machine_icon().size(px(12.)).text_color(muted))
            .child(div().min_w_0().truncate().child(text)),
    )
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
    let tag =
        div()
            .id("sync-lease-pill")
            .tip(detail.clone())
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
                .dense()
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

/// The cached banner above one composer.
pub(crate) struct BannerView {
    composer: Entity<ComposerState>,
    shown: Shown,
    /// The composer's width; 0 until measured, which keeps one row.
    width: f32,
    #[cfg(test)]
    renders: Rc<Cell<u32>>,
    _app: Subscription,
}

impl BannerView {
    /// Follows the selected Workspace's lease and Orphaned refs.
    pub(crate) fn new(composer: Entity<ComposerState>, cx: &mut Context<'_, Self>) -> Self {
        let app = composer.read(cx).app().clone();
        let shown = Shown::of(app.read(cx), cx);
        Self {
            composer,
            shown,
            width: 0.,
            #[cfg(test)]
            renders: Rc::default(),
            _app: cx.observe(&app, |this: &mut Self, app, cx| {
                let now = Shown::of(app.read(cx), cx);
                if now != this.shown {
                    this.shown = now;
                    cx.notify();
                }
            }),
        }
    }

    fn dismissed(&mut self, workspace: WorkspaceId, count: usize, cx: &mut Context<'_, Self>) {
        cx.default_global::<Dismissed>().0.insert(workspace, count);
        self.shown = Shown::of(self.composer.read(cx).app().read(cx), cx);
        cx.notify();
    }

    /// Follows the composer's width: a narrow one stacks the waiting
    /// banner's actions under its words.
    pub(crate) fn set_width(&mut self, width: f32, cx: &mut Context<'_, Self>) {
        let before = self.stacked_lines();
        self.width = width;
        if self.stacked_lines() != before {
            cx.notify();
        }
    }

    /// While the waiting banner stacks: how many lines its words take.
    fn stacked_lines(&self) -> Option<usize> {
        match self.shown.banner.as_ref() {
            Some(Banner::Waiting { text, .. }) if self.width > 0. && self.width < STACK_BELOW => {
                Some(wrapped_lines(text, self.width))
            }
            _ => None,
        }
    }

    /// Whether the composer has a banner or an Orphaned-ref notice.
    pub(crate) const fn is_visible(&self) -> bool {
        self.shown.banner.is_some() || self.shown.notice.is_some()
    }

    /// How many times this banner rendered.
    #[cfg(test)]
    pub(crate) fn renders(&self) -> u32 {
        self.renders.get()
    }

    fn height(&self) -> f32 {
        let banner = match self.shown.banner.as_ref() {
            Some(Banner::Waiting { parked, .. }) if self.stacked_lines().is_some() => {
                stacked_height(self.stacked_lines().unwrap_or(1), parked.is_some())
            }
            Some(
                Banner::Elsewhere { .. }
                | Banner::Free
                | Banner::Waiting {
                    parked: Some(_), ..
                },
            ) => TWO_LINE_STRIP_HEIGHT,
            Some(Banner::Waiting { parked: None, .. } | Banner::Moving { .. }) => {
                ONE_LINE_STRIP_HEIGHT
            }
            None => 0.,
        };
        if self.shown.notice.is_some() {
            banner + ONE_LINE_STRIP_HEIGHT + if banner > 0. { STRIP_GAP } else { 0. }
        } else {
            banner
        }
    }
}

impl Render for BannerView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
        #[cfg(test)]
        self.renders.set(self.renders.get() + 1);
        let shown = self.shown.clone();
        let view = cx.entity();
        let strips: Vec<AnyElement> = [
            shown
                .banner
                .map(|banner| strip_of(&banner, self.stacked_lines(), cx)),
            shown
                .notice
                .zip(shown.workspace)
                .map(|(notice, workspace)| {
                    notice_strip(notice, (workspace, shown.orphaned), view, cx)
                }),
        ]
        .into_iter()
        .flatten()
        .collect();
        v_flex()
            .debug_selector(|| "sync-banner-view".to_owned())
            .w_full()
            .gap_2()
            .children(strips)
    }
}

/// `view` cached inside the composer, redrawn only when it notifies.
pub(crate) fn banner(view: Entity<BannerView>, cx: &App) -> AnyElement {
    let height = view.read(cx).height();
    div()
        .w_full()
        .h(px(height))
        .child(deferred(
            view.cached(StyleRefinement::default().size_full()),
        ))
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
    let height = if second.is_some() {
        TWO_LINE_STRIP_HEIGHT
    } else {
        ONE_LINE_STRIP_HEIGHT
    };
    h_flex()
        .w_full()
        .h(px(height))
        .gap_2()
        .px_3()
        .py_1()
        .rounded_lg()
        .border_1()
        .border_color(cx.theme().border)
        .bg(cx.theme().background)
        .child(icon.size(px(16.)).text_color(muted))
        .child(
            v_flex()
                .flex_1()
                .min_w_0()
                .gap_1()
                .child(
                    div()
                        .truncate()
                        .text_body()
                        .font_weight(FontWeight::MEDIUM)
                        .child(SharedString::from(text)),
                )
                .when_some(second, |words, second| {
                    words.child(
                        div()
                            .truncate()
                            .text_small()
                            .text_color(muted)
                            .child(SharedString::from(second)),
                    )
                }),
        )
        .child(h_flex().flex_none().gap_1().children(buttons))
        .into_any_element()
}

/// A narrow strip: the icon and its words, wrapping to two lines, then
/// the buttons on a row under them.
fn stacked_strip(
    icon: Icon,
    text: String,
    second: Option<String>,
    buttons: Vec<Button>,
    lines: usize,
    cx: &App,
) -> AnyElement {
    let muted = cx.theme().muted_foreground;
    v_flex()
        .w_full()
        .h(px(stacked_height(lines, second.is_some())))
        .gap(px(STACK_PAD))
        .px_3()
        .py(px(STACK_PAD))
        .rounded_lg()
        .border_1()
        .border_color(cx.theme().border)
        .bg(cx.theme().background)
        .child(
            h_flex()
                .items_start()
                .gap_2()
                // The icon centres on the first line.
                .child(div().flex_none().pt(px(2.)).child(icon.size(px(16.)).text_color(muted)))
                .child(
                    v_flex()
                        .flex_1()
                        .min_w_0()
                        .gap_1()
                        .child(
                            div()
                                .line_clamp(2)
                                .text_body()
                                .font_weight(FontWeight::MEDIUM)
                                .child(SharedString::from(text)),
                        )
                        .when_some(second, |words, second| {
                            words.child(
                                div()
                                    .truncate()
                                    .text_small()
                                    .text_color(muted)
                                    .child(SharedString::from(second)),
                            )
                        }),
                ),
        )
        .child(h_flex().pl(px(ICON_SLOT)).gap_1().children(buttons))
        .into_any_element()
}

/// The lease's banner; `stacked` holds its words' lines while a narrow
/// composer stacks the waiting banner's actions.
fn strip_of(banner: &Banner, stacked: Option<usize>, cx: &App) -> AnyElement {
    let move_here = || {
        Button::new("sync-banner-move-here")
            .dense()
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
        Banner::Waiting { text, parked } => {
            let buttons = vec![
                Button::new("sync-banner-stop")
                    .dense()
                    .outline()
                    .label(words::STOP_AND_MOVE_HERE)
                    .on_click(|_, window, cx| {
                        window.dispatch_action(StopAndMoveWorkspaceHere.boxed_clone(), cx);
                    }),
                Button::new("sync-banner-keep")
                    .dense()
                    .ghost()
                    .label(words::KEEP_IT_THERE)
                    .on_click(|_, window, cx| {
                        window.dispatch_action(KeepWorkspaceThere.boxed_clone(), cx);
                    }),
            ];
            match stacked {
                Some(lines) => stacked_strip(
                    machine_icon(),
                    text.clone(),
                    parked.clone(),
                    buttons,
                    lines,
                    cx,
                ),
                None => strip(machine_icon(), text.clone(), parked.clone(), buttons, cx),
            }
        }
        Banner::Moving { text } => strip(machine_icon(), text.clone(), None, Vec::new(), cx),
    }
}

/// The Orphaned-ref notice: Show changes, and Dismiss until another comes;
/// `seen` is the Workspace and how many refs it has now.
fn notice_strip(
    notice: String,
    seen: (WorkspaceId, usize),
    banner: Entity<BannerView>,
    cx: &App,
) -> AnyElement {
    strip(
        Icon::new(gpui::assets::IconName::GitBranch),
        notice,
        None,
        vec![
            Button::new("sync-orphaned-show")
                .dense()
                .outline()
                .label(words::SHOW_CHANGES)
                .on_click(|_, window, cx| {
                    window.dispatch_action(ShowOrphanedChanges.boxed_clone(), cx);
                }),
            Button::new("sync-orphaned-dismiss")
                .debug_selector(|| "sync-orphaned-dismiss".to_owned())
                .dense()
                .ghost()
                .label(words::DISMISS)
                .on_click(move |_, _, cx| {
                    let (workspace, count) = seen;
                    banner.update(cx, |banner, cx| banner.dismissed(workspace, count, cx));
                }),
        ],
        cx,
    )
}

#[cfg(test)]
mod narrow_tests {
    use super::{ONE_LINE_STRIP_HEIGHT, TWO_LINE_STRIP_HEIGHT, stacked_height, wrapped_lines};

    #[test]
    fn a_long_waiting_line_wraps_to_two_in_a_narrow_composer() {
        let text = "Waiting for brahms (dev is running · setup is running)";
        assert_eq!(wrapped_lines(text, 480.), 1);
        assert_eq!(wrapped_lines(text, 360.), 2);
        assert_eq!(wrapped_lines("Waiting for brahms to finish", 480.), 1);
    }

    #[test]
    fn a_stacked_strip_is_taller_than_the_row_it_replaces() {
        assert!(stacked_height(1, false) > ONE_LINE_STRIP_HEIGHT);
        assert!(stacked_height(2, true) > TWO_LINE_STRIP_HEIGHT);
        assert!(stacked_height(2, false) > stacked_height(1, false));
    }
}
