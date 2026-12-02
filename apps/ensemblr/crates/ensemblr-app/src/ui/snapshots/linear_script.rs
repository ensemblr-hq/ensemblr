//! The Work on issue from Linear row of Settings → Integrations → Linear
//! (phase 26), once for each thing Linear's file can hold, scrolled to the
//! row, and the question before another command is replaced.
use std::path::PathBuf;

use ensemblr_client::integrations::{LinearScriptKind, LinearScriptState};
use ensemblr_ui::snapshots::SIZES;
use ensemblr_ui::title_bar::Chrome;
use gpui::{AnyView, App, AppContext as _, Window};

use super::Chromes;
use super::fixtures::crowded;
use super::integrations_linear::fixture;
use super::surface::Surface;
use crate::model::View;
use crate::model::settings::{Pane, Route};
use crate::state::app::AppState;
use crate::state::layout::Layout;
use crate::state::prefs::Prefs;
use crate::ui::main_window::MainWindow;

/// Every state of the row, and the confirmation.
pub(super) fn surfaces() -> Vec<Surface> {
    let row = |name, build| Surface {
        name,
        sizes: &SIZES,
        chromes: Chromes::Both,
        build,
        act: Some(|d| d.scroll_into_view("linear-script-row", "settings-pane")),
    };
    vec![
        row("linear-script-checking", checking),
        row("linear-script-missing", missing),
        row("linear-script-ensemblr", ensemblr),
        row("linear-script-other-ensemblr", other_ensemblr),
        row("linear-script-other", other),
        row("linear-script-unreadable", unreadable),
        row("linear-script-failed", failed),
        Surface {
            name: "linear-script-replace-confirm",
            sizes: &SIZES,
            chromes: Chromes::Both,
            build: replace_confirm,
            act: None,
        },
    ]
}

fn state(kind: LinearScriptKind) -> LinearScriptState {
    LinearScriptState {
        path: PathBuf::from("/Users/priya/.linear/coding-tools.json"),
        kind,
    }
}

fn pane(
    state: Option<LinearScriptState>,
    failure: Option<&str>,
    chrome: Chrome,
    window: &mut Window,
    cx: &mut App,
) -> (AnyView, gpui::Entity<AppState>) {
    let mut model = fixture(false);
    model.script.state = state;
    model.script.failure = failure.map(str::to_owned);
    let app = cx.new(|_| crowded());
    Prefs::offline(&app, cx);
    app.update(cx, |app, cx| {
        app.set_linear_fixture(model, cx);
        app.show(View::Settings(Route::to(Pane::Integrations)), cx);
    });
    let layout = cx.new(|_| Layout::in_memory());
    let main = cx.new(|cx| MainWindow::new(app.clone(), layout, chrome, window, cx));
    (main.into(), app)
}

fn checking(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    pane(None, None, chrome, window, cx).0
}

fn missing(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    pane(
        Some(state(LinearScriptKind::Missing)),
        None,
        chrome,
        window,
        cx,
    )
    .0
}

fn ensemblr(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    pane(
        Some(state(LinearScriptKind::Ensemblr)),
        None,
        chrome,
        window,
        cx,
    )
    .0
}

fn other_ensemblr(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    let kind = LinearScriptKind::OtherEnsemblr {
        path: PathBuf::from("/Applications/Ensemblr Dev.app/Contents/MacOS/ensemblr"),
    };
    pane(Some(state(kind)), None, chrome, window, cx).0
}

fn other(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    let kind = LinearScriptKind::Other {
        path: PathBuf::from("/Users/priya/bin/open-in-editor"),
    };
    pane(Some(state(kind)), None, chrome, window, cx).0
}

fn unreadable(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    pane(
        Some(state(LinearScriptKind::Unreadable)),
        None,
        chrome,
        window,
        cx,
    )
    .0
}

/// A write that failed: the file is as it was, and the row says why.
fn failed(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    pane(
        Some(state(LinearScriptKind::Missing)),
        Some(crate::strings::tr("failures-internal")),
        chrome,
        window,
        cx,
    )
    .0
}

fn replace_confirm(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    let kind = LinearScriptKind::Other {
        path: PathBuf::from("/Users/priya/bin/open-in-editor"),
    };
    let (view, app) = pane(Some(state(kind)), None, chrome, window, cx);
    window.defer(cx, move |window, cx| {
        crate::ui::integrations::linear::script::replace_confirm(app, window, cx);
    });
    view
}
