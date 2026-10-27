//! Builder C's scenes: the increased-contrast pane and the colour-blind landings (plan §3.6 #17, #42–43).

use ensemblr_core::config::resolve::Source;
use ensemblr_core::config::spec::SettingId;
use ensemblr_ui::snapshots::SIZES;
use ensemblr_ui::title_bar::Chrome;
use gpui::{AnyView, App, AppContext as _, Window};
use serde_json::json;

use super::fixtures::crowded;
use super::settings::{snapshot, usual};
use super::{Chromes, Scene};
use crate::model::View;
use crate::model::settings::{Pane, Route};
use crate::state::layout::Layout;
use crate::state::prefs::Prefs;
use crate::ui::main_window::MainWindow;

/// Every appearance scene.
pub(super) fn scenes() -> Vec<Scene> {
    let scene = |name, build| Scene {
        name,
        sizes: &SIZES,
        chromes: Chromes::Both,
        build,
    };
    vec![
        scene("settings-appearance-increased-contrast", increased_contrast),
        scene("landing-protan-deutan", protan_deutan),
        scene("landing-tritan", tritan),
    ]
}

/// The Main window on `view` with Appearance's `id` set to `value`.
fn looking(
    view: View,
    id: SettingId,
    value: &str,
    chrome: Chrome,
    window: &mut Window,
    cx: &mut App,
) -> AnyView {
    let app = cx.new(|_| crowded());
    Prefs::offline(&app, cx);
    let mut set = usual();
    set.push((id, json!(value), Source::Config, false));
    if let Some(config) = Prefs::get(cx).map(|prefs| prefs.config.clone()) {
        config.update(cx, |config, cx| config.receive(snapshot(&set), cx));
    }
    let layout = cx.new(|_| Layout::in_memory());
    let main = cx.new(|cx| MainWindow::new(app.clone(), layout, chrome, window, cx));
    app.update(cx, |app, cx| app.show(view, cx));
    main.into()
}

/// Appearance with contrast increased: opaque chrome, 3:1 borders.
fn increased_contrast(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    let view = View::Settings(Route::to(Pane::Appearance));
    looking(view, SettingId::IncreaseContrast, "on", chrome, window, cx)
}

/// The crowded landing in the red-green set.
fn protan_deutan(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    looking(
        View::Workspace,
        SettingId::AccessibleColors,
        "deuteranopia",
        chrome,
        window,
        cx,
    )
}

/// The crowded landing in the blue-yellow set.
fn tritan(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    looking(
        View::Workspace,
        SettingId::AccessibleColors,
        "tritanopia",
        chrome,
        window,
        cx,
    )
}
