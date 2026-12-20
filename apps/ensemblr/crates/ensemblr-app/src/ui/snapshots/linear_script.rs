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
use super::issues_view::fixture;
use super::surface::Surface;
use crate::model::View;
use crate::model::linear::LinearModel;
use crate::model::settings::{Pane, Route};
use crate::state::app::AppState;
use crate::state::layout::Layout;
use crate::state::linear_script::Asker;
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

/// Linear's file at a developer's usual path, holding `kind`.
///
/// `kind` is what the file holds. Returns the state the row shows.
fn state(kind: LinearScriptKind) -> LinearScriptState {
    LinearScriptState {
        path: PathBuf::from("/Users/priya/.linear/coding-tools.json"),
        kind,
    }
}

/// The Settings Integrations pane in a Main window, its row holding what
/// the daemon last said.
///
/// `state` is the file's state, `None` before the first answer; `failure`
/// why the last request failed; `chrome` the window's chrome; `window` and
/// `cx` where the pane is built. Returns the window's view and the app's
/// state.
fn pane(
    state: Option<LinearScriptState>,
    failure: Option<&str>,
    chrome: Chrome,
    window: &mut Window,
    cx: &mut App,
) -> (AnyView, gpui::Entity<AppState>) {
    let mut linear = LinearModel::default();
    linear.script.state = state;
    linear.script.failure = failure.map(str::to_owned);
    let app = cx.new(|_| crowded());
    Prefs::offline(&app, cx);
    app.update(cx, |app, cx| {
        app.set_issues_fixture(fixture(false), cx);
        app.set_linear_fixture(linear, cx);
        app.show(View::Settings(Route::to(Pane::Integrations)), cx);
    });
    let layout = cx.new(|_| Layout::in_memory());
    let main = cx.new(|cx| MainWindow::new(app.clone(), layout, chrome, window, cx));
    (main.into(), app)
}

/// The row before the first read answers.
///
/// `chrome`, `window` and `cx` are what a scene builds from. Returns the
/// scene's view.
fn checking(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    pane(None, None, chrome, window, cx).0
}

/// The row for a file with no Ensemblr entry.
///
/// `chrome`, `window` and `cx` are what a scene builds from. Returns the
/// scene's view.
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

/// The row for a file that already runs this install.
///
/// `chrome`, `window` and `cx` are what a scene builds from. Returns the
/// scene's view.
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

/// The row for a file that runs an Ensemblr at another path.
///
/// `chrome`, `window` and `cx` are what a scene builds from. Returns the
/// scene's view.
fn other_ensemblr(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    let kind = LinearScriptKind::OtherEnsemblr {
        path: PathBuf::from("/Applications/Ensemblr Dev.app/Contents/MacOS/ensemblr-cli"),
    };
    pane(Some(state(kind)), None, chrome, window, cx).0
}

/// The row for a file that runs another program's command.
///
/// `chrome`, `window` and `cx` are what a scene builds from. Returns the
/// scene's view.
fn other(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    let kind = LinearScriptKind::Other {
        path: PathBuf::from("/Users/priya/bin/open-in-editor"),
    };
    pane(Some(state(kind)), None, chrome, window, cx).0
}

/// The row for a file that isn't valid JSON.
///
/// `chrome`, `window` and `cx` are what a scene builds from. Returns the
/// scene's view.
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

/// The question before another program's command is replaced, over the row
/// that holds it.
///
/// `chrome`, `window` and `cx` are what a scene builds from. Returns the
/// scene's view.
fn replace_confirm(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    let path = PathBuf::from("/Users/priya/bin/open-in-editor");
    let kind = LinearScriptKind::Other { path: path.clone() };
    let (view, app) = pane(Some(state(kind)), None, chrome, window, cx);
    window.defer(cx, move |window, cx| {
        let asker = Asker::Row(window.window_handle());
        crate::ui::integrations::linear::script::replace_confirm(app, &path, asker, window, cx);
    });
    view
}
