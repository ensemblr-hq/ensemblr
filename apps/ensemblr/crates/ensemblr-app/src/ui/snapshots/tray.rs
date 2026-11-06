//! The tray scene (phase 7, Builder C; plan §4.1 #15): the tray's menu as
//! the crowded fixture makes it, drawn as a `PopupMenu` at a fixed
//! 320×480, light and dark. The native menus are checked by eye and by
//! `just mac-ui-capture`. And quitting's (#13): Stop all agents and quit's
//! question over the crowded window.
//!
//! And `just bench-app-headless` (phase 7 §3.3): the CPU cost of
//! `Window::draw` for every scene, offscreen. A regression guard, not frame
//! time: offscreen there is no vsync, no present and no compositor, so it
//! has no budget.

#[cfg(test)]
use std::time::{Duration, Instant};

use ensemblr_desktop::tray::{TrayItem, TrayState};
#[cfg(test)]
use ensemblr_ui::snapshots::FROZEN_AT;
#[cfg(test)]
use ensemblr_ui::theme::{self, Look};
use ensemblr_ui::title_bar::Chrome;
#[cfg(test)]
use gpui::base::Root;
use gpui::{
    AnyView, App, AppContext as _, Context, Entity, IntoElement, ParentElement as _, Render,
    Styled as _, Window, div, px,
};
#[cfg(test)]
use gpui::{WindowControls, size};
use gpui_component::menu::PopupMenu;

use super::{Chromes, Scene, fixtures};
use crate::app::quit::confirm_stop_all;
use crate::app::tray::state;
use crate::command::{COMMANDS, Ctx, ShowMainWindow, availability};
use crate::model::tray::tray;
use crate::state::layout::{Layout, SavedLayout};
use crate::ui::main_window::MainWindow;

/// The menu's one size.
const SIZE: [(&str, f32, f32); 1] = [("320x480", 320., 480.)];

/// Where the menu sits in the window, and how wide it may grow.
const INSET: f32 = 8.;
const MENU_WIDTH: f32 = 320. - 2. * INSET;

/// Every tray scene.
pub(super) fn scenes() -> Vec<Scene> {
    vec![
        Scene {
            name: "tray-menu",
            sizes: &SIZE,
            chromes: Chromes::Linux,
            build: tray_menu,
        },
        Scene {
            name: "stop-all-dialog",
            sizes: &ensemblr_ui::snapshots::SIZES,
            chromes: Chromes::Both,
            build: stop_all_dialog,
        },
        Scene {
            name: "close-tab-confirm",
            sizes: &ensemblr_ui::snapshots::SIZES,
            chromes: Chromes::Both,
            build: close_tab_confirm,
        },
    ]
}

/// The crowded window asking before it stops every agent: the frame dims
/// behind the question.
fn stop_all_dialog(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    let state = fixtures::crowded();
    let running = state.store().running_sessions();
    let app = cx.new(|_| state);
    let layout = cx.new(|_| Layout::in_memory());
    let main = cx.new(|cx| MainWindow::new(app, layout, chrome, window, cx));
    // The dialog lives in the window's root, which exists once this returns.
    window.defer(cx, move |window, cx| confirm_stop_all(running, window, cx));
    main.into()
}

/// Close Tab on a Session whose turn still runs: the one confirmation
/// every destructive action uses (`ensemblr_ui::dialog::confirm`).
fn close_tab_confirm(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    let app = cx.new(|_| fixtures::crowded());
    let layout = cx.new(|_| Layout::in_memory());
    let main = cx.new(|cx| MainWindow::new(app, layout, chrome, window, cx));
    window.defer(cx, move |window, cx| {
        let question =
            crate::ui::chat::tabs::close_question(crate::model::chat::tabs::CloseLoss::Turn);
        ensemblr_ui::dialog::confirm(question, |_| {}, window, cx);
    });
    main.into()
}

/// The crowded fixture's tray menu, with the Main window open.
fn tray_menu(_: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    let app = fixtures::crowded();
    let ctx = Ctx::of(&app, &SavedLayout::default(), true, cx);
    let shown = state(&tray(COMMANDS, app.store()), 0, app.store(), |id| {
        availability(id, &ctx).is_live()
    });
    preview(&shown, window, cx)
}

/// `shown`'s menu as a `PopupMenu`, inset in the window.
fn preview(shown: &TrayState, window: &mut Window, cx: &mut App) -> AnyView {
    let items = shown.menu.clone();
    let menu = PopupMenu::build(window, cx, move |menu, _, _| {
        items
            .iter()
            .fold(menu.max_w(px(MENU_WIDTH)), |menu, item| match item {
                // A preview: picking an item does nothing.
                TrayItem::Action { label, enabled, .. } => {
                    menu.menu_with_disabled(label.clone(), Box::new(ShowMainWindow), !enabled)
                }
                TrayItem::Separator => menu.separator(),
            })
    });
    cx.new(|_| Preview(menu)).into()
}

/// The menu, inset from the window's edges.
struct Preview(Entity<PopupMenu>);

impl Render for Preview {
    fn render(&mut self, _: &mut Window, _: &mut Context<'_, Self>) -> impl IntoElement {
        div().size_full().p(px(INSET)).child(self.0.clone())
    }
}

/// How many draws each scene is timed over.
#[cfg(test)]
const DRAWS: usize = 100;

#[test]
#[ignore = "draws on the GPU; run with just bench-app-headless"]
fn offscreen_draw_cost() {
    println!("Offscreen draw cost, not frame time: median and p99 of {DRAWS} draws");
    for scene in super::scenes() {
        let (_, width, height) = scene
            .sizes
            .iter()
            .copied()
            .find(|(name, ..)| *name == "1920x1080")
            .unwrap_or(scene.sizes[0]);
        let mut cx = ensemblr_ui::snapshots::headless();
        cx.update(|cx| {
            theme::init_with(Look::Ensemblr, cx);
            ensemblr_ui::clock::freeze(FROZEN_AT, cx);
            cx.set_reduce_motion(true);
        });
        let chrome = Chrome::Linux {
            controls: WindowControls::default(),
            decorated: true,
        };
        let build = scene.build;
        let window = cx
            .open_window(size(px(width), px(height)), move |window, cx| {
                let view = build(chrome, window, cx);
                cx.new(|cx| Root::new(view, window, cx))
            })
            .unwrap();
        cx.run_until_parked();
        let mut draws: Vec<Duration> = (0..DRAWS)
            .map(|_| {
                cx.update_window(window.into(), |_, window, cx| {
                    window.refresh();
                    let started = Instant::now();
                    window.draw(cx).clear(cx);
                    started.elapsed()
                })
                .unwrap()
            })
            .collect();
        draws.sort_unstable();
        let ms = |draw: Duration| draw.as_secs_f64() * 1e3;
        println!(
            "{:<28} {width}x{height}  {:>6.2} ms  {:>6.2} ms",
            scene.name,
            ms(draws[DRAWS / 2]),
            ms(draws[DRAWS * 99 / 100]),
        );
    }
}
