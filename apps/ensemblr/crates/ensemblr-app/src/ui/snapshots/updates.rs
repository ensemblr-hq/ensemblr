//! The real General pane and Main window, seeded with local update snapshots.

use ensemblr_ui::snapshots::SIZES;
use ensemblr_ui::title_bar::Chrome;
use ensemblr_ui::updates::fixtures::Case;
use gpui::{AnyView, App, AppContext as _, Window};

use super::surface::Surface;
use super::{Chromes, Scene, fixtures::crowded, settings};
use crate::model::settings::Pane;
use crate::state::layout::Layout;
use crate::ui::main_window::MainWindow;

/// Every local update Settings state, scrolled into view through the usual pane.
pub(super) fn surfaces() -> Vec<Surface> {
    settings_builders()
        .into_iter()
        .map(|(name, build)| Surface {
            name,
            sizes: &SIZES,
            chromes: Chromes::Both,
            build,
            act: Some(|d| d.scroll_into_view("updates-settings", "settings-pane")),
        })
        .collect()
}

type Build = fn(Chrome, &mut Window, &mut App) -> AnyView;

/// Builds each General pane from its named update state.
fn settings_builders() -> [(&'static str, Build); 15] {
    [
        ("updates-settings-idle", |ch, w, cx| {
            general(Case::Idle, ch, w, cx)
        }),
        ("updates-settings-off", |ch, w, cx| {
            general(Case::Off, ch, w, cx)
        }),
        ("updates-settings-checking", |ch, w, cx| {
            general(Case::Checking, ch, w, cx)
        }),
        ("updates-settings-downloading", |ch, w, cx| {
            general(Case::Downloading, ch, w, cx)
        }),
        ("updates-settings-ready", |ch, w, cx| {
            general(Case::Ready, ch, w, cx)
        }),
        ("updates-settings-installing", |ch, w, cx| {
            general(Case::Installing, ch, w, cx)
        }),
        ("updates-settings-failed", |ch, w, cx| {
            general(Case::Failed, ch, w, cx)
        }),
        ("updates-settings-retry", |ch, w, cx| {
            general(Case::Retry, ch, w, cx)
        }),
        ("updates-settings-blocked", |ch, w, cx| {
            general(Case::Blocked, ch, w, cx)
        }),
        ("updates-settings-translocated", |ch, w, cx| {
            general(Case::Translocated, ch, w, cx)
        }),
        ("updates-settings-rolled-back", |ch, w, cx| {
            general(Case::RolledBack, ch, w, cx)
        }),
        ("updates-settings-unsupported", |ch, w, cx| {
            general(Case::Unsupported, ch, w, cx)
        }),
        ("updates-settings-developer", |ch, w, cx| {
            general(Case::Developer, ch, w, cx)
        }),
        ("updates-settings-nix", |ch, w, cx| {
            general(Case::Nix, ch, w, cx)
        }),
        ("updates-settings-homebrew", |ch, w, cx| {
            general(Case::Homebrew, ch, w, cx)
        }),
    ]
}

/// Ready and blocked notices, and the busy restart question over the Main window.
pub(super) fn scenes() -> Vec<Scene> {
    let scene = |name, build| Scene {
        name,
        sizes: &SIZES,
        chromes: Chromes::Both,
        build,
    };
    vec![
        scene("updates-notice-ready", |ch, w, cx| {
            main(Case::Ready, false, ch, w, cx)
        }),
        scene("updates-notice-blocked", |ch, w, cx| {
            main(Case::Blocked, false, ch, w, cx)
        }),
        scene("updates-busy", |ch, w, cx| {
            main(Case::Ready, true, ch, w, cx)
        }),
        scene("updates-notice-chat", chat),
        scene("updates-notice-history", |ch, w, cx| {
            ready_over(super::shell::history_selected(ch, w, cx), cx)
        }),
        scene("updates-notice-board", |ch, w, cx| {
            ready_over(super::board::board_drag(ch, w, cx), cx)
        }),
        scene("updates-notice-linear", |ch, w, cx| {
            ready_over(super::integrations_linear::linear_view(ch, w, cx), cx)
        }),
        scene("updates-notice-conflict", |ch, w, cx| {
            ready_over(super::review::conflict(ch, w, cx), cx)
        }),
        scene("updates-notice-cutover", |ch, w, cx| {
            ready_over(super::cutover::ready(ch, w, cx), cx)
        }),
        scene("updates-notice-onboarding", |ch, w, cx| {
            ready_over(super::onboarding::welcome(ch, w, cx), cx)
        }),
    ]
}

/// `view`, another scene's Main window, with the ready update's toast up.
fn ready_over(view: AnyView, cx: &mut App) -> AnyView {
    if let Ok(main) = view.clone().downcast::<MainWindow>() {
        let app = main.read(cx).app().clone();
        app.update(cx, |app, cx| {
            app.preview_updates(Case::Ready.snapshot(), cx);
        });
    } else {
        tracing::warn!("a scene's root isn't the Main window");
    }
    view
}

/// The ready toast over an open chat: its timeline of every row kind and
/// its composer, to show the toast covers neither the tabs nor the composer.
fn chat(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    use super::chat::composer::{MakeTimeline, app_with, open_session, open_tab, three_tabs};
    use crate::model::chat::TabKey;
    use crate::state::chat::timeline::SessionTimeline;

    let app = cx.new(|_| app_with(three_tabs(), TabKey::Session(open_session()), None));
    app.update(cx, |app, cx| {
        app.preview_updates(Case::Ready.snapshot(), cx);
    });
    let layout = cx.new(|_| Layout::in_memory());
    let main = cx.new(|cx| MainWindow::new(app, layout, chrome, window, cx));
    let make: MakeTimeline = Box::new(|session, cx| {
        let rows = super::chat::fixtures::kinds();
        let detail = Some(ensemblr_client::SessionDetail::default());
        cx.new(|_| SessionTimeline::with_rows(session, rows, Vec::new(), detail))
    });
    open_tab(&main, Some(make), window, cx, |_, _, _, _| {});
    main.into()
}

/// Opens General on the App's `case` snapshot.
fn general(case: Case, chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    let app = cx.new(|_| crowded());
    app.update(cx, |app, cx| app.preview_updates(case.snapshot(), cx));
    settings::on_settings_in(
        &app,
        Pane::General,
        settings::snapshot(&settings::usual()),
        |_, _| {},
        chrome,
        window,
        cx,
    )
}

/// Draws the notice for `case`, with the busy prompt when `confirm` is set.
fn main(case: Case, confirm: bool, chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    let app = cx.new(|_| crowded());
    app.update(cx, |app, cx| app.preview_updates(case.snapshot(), cx));
    if confirm && let Some(updates) = app.read(cx).updates().cloned() {
        let handle = window.window_handle();
        window.defer(cx, move |_, cx| {
            updates.update(cx, |updates, cx| {
                updates.preview_confirmation(3, handle, cx);
            });
        });
    }
    let layout = cx.new(|_| Layout::in_memory());
    cx.new(|cx| MainWindow::new(app, layout, chrome, window, cx))
        .into()
}
