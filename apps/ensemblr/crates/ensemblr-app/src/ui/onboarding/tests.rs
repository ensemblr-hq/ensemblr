//! The wizard against fakes (phase 15 §5 C1–C3), and the title band that
//! stays over it.

use ensemblr_core::config::spec::SettingId;
use gpui::{AppContext as _, Entity, TestAppContext};
use serde_json::json;

use crate::model::View;
use crate::model::onboarding::testing::{codex_only, snapshot};
use crate::model::onboarding::{Start, Step};
use crate::runtime::{self, Io};
use crate::state::app::AppState;
use crate::state::config::ConfigModel;
use crate::state::fake_daemon::{FakeDaemon, done, subscribed, wait_until};
use crate::state::onboarding::Onboarding;
use crate::state::prefs::Prefs;
use crate::ui::testing::{open_window, settle};

/// The wizard's and the config's entities, offline, the config fed
/// `completed_at`.
fn offline(
    completed_at: Option<&str>,
    cx: &mut TestAppContext,
) -> (Entity<AppState>, Entity<ConfigModel>, Entity<Onboarding>) {
    let app = cx.new(|_| AppState::offline());
    cx.update(|cx| Prefs::offline(&app, cx));
    let (config, onboarding) = cx.read(|cx| {
        let prefs = Prefs::get(cx).expect("the test made it");
        (prefs.config.clone(), prefs.onboarding.clone())
    });
    config.update(cx, |config, cx| config.receive(snapshot(completed_at), cx));
    (app, config, onboarding)
}

/// A connected app's runtime, fake daemon, app and wizard, the daemon
/// answering with `completed_at` as `app.onboarding.completedAt`.
fn connected(
    completed_at: Option<&str>,
    cx: &mut TestAppContext,
) -> (
    tokio::runtime::Runtime,
    FakeDaemon,
    Entity<AppState>,
    Entity<Onboarding>,
) {
    FakeDaemon::allow(cx);
    let config = serde_json::to_value(snapshot(completed_at)).expect("a snapshot serializes");
    let fake = FakeDaemon::start(move |request| match request["type"].as_str() {
        Some("subscribe_workspaces") => subscribed(&json!([]), &json!([])),
        Some("subscribe_config") => {
            json!({"ok": {"type": "config_subscribed", "snapshot": config}})
        }
        _ => done(),
    });
    let runtime = runtime::start().expect("the runtime starts");
    let io = Io::new(runtime.handle().clone());
    let app = cx.new(|cx| {
        AppState::connect(
            &io,
            crate::state::app::tests::places_in("ensemblr-app-test-wizard", fake.socket()),
            cx,
        )
    });
    cx.update(|cx| Prefs::start(&app, &io, cx));
    let onboarding = cx.read(|cx| {
        Prefs::get(cx)
            .expect("the start made it")
            .onboarding
            .clone()
    });
    (runtime, fake, app, onboarding)
}

#[gpui::test]
fn a_first_launch_opens_the_wizard(cx: &mut TestAppContext) {
    let (_runtime, _fake, app, onboarding) = connected(None, cx);
    cx.update(|cx| ensemblr_ui::theme::init_with(ensemblr_ui::theme::Look::Ensemblr, cx));
    let window = open_window(app.clone(), cx);

    settle(window, |window| {
        app.read_with(window, |app, _| app.view() == View::Onboarding)
    });

    assert!(!onboarding.read_with(window, |onboarding, _| onboarding.done_before_this_run()));
}

#[gpui::test]
fn a_finished_setup_stays_closed(cx: &mut TestAppContext) {
    let (_runtime, _fake, app, onboarding) = connected(Some("2026-10-01T09:30:00Z"), cx);
    cx.update(|cx| ensemblr_ui::theme::init_with(ensemblr_ui::theme::Look::Ensemblr, cx));
    let window = open_window(app.clone(), cx);

    settle(window, |window| {
        onboarding.read_with(window, |onboarding, _| onboarding.done_before_this_run())
    });

    assert_eq!(app.read_with(window, |app, _| app.view()), View::Workspace);
}

/// The local setup flow reaches Ready and records its completion on the fake daemon.
#[gpui::test]
fn wizard_completes_against_fakes(cx: &mut TestAppContext) {
    let (_runtime, fake, app, onboarding) = connected(None, cx);
    cx.update(|cx| ensemblr_ui::theme::init_with(ensemblr_ui::theme::Look::Ensemblr, cx));
    let window = open_window(app.clone(), cx);
    settle(window, |window| {
        app.read_with(window, |app, _| app.view() == View::Onboarding)
    });
    onboarding.update(cx, |onboarding, cx| {
        onboarding.pick(Some(Start::New), cx);
        onboarding.proceed(cx);
        assert_eq!(onboarding.wizard().step, Step::Harness);
        onboarding.set_report(codex_only(), cx);
        onboarding.proceed(cx);
        assert_eq!(onboarding.wizard().step, Step::Forge);
        onboarding.proceed(cx);
        assert_eq!(onboarding.wizard().step, Step::Forge);
        onboarding.defer(cx);
        onboarding.proceed(cx);
        assert_eq!(onboarding.wizard().step, Step::Ready);
    });
    let start = onboarding.update(cx, |onboarding, cx| onboarding.finish(true, cx));

    assert_eq!(start, Some(Start::New), "Ready opens Quick start");
    wait_until(cx, |_| fake.requests("finish_onboarding").len() == 1);
    assert_eq!(app.read_with(cx, |app, _| app.view()), View::Workspace);
}

#[gpui::test]
fn skip_setup_finishes_onboarding(cx: &mut TestAppContext) {
    let (app, config, onboarding) = offline(None, cx);
    onboarding.update(cx, Onboarding::first_run);
    assert_eq!(app.read_with(cx, |app, _| app.view()), View::Onboarding);

    let start = onboarding.update(cx, |onboarding, cx| onboarding.finish(false, cx));

    assert_eq!(start, None);
    assert_eq!(config.read_with(cx, |config, _| config.finished()), 1);
    assert_eq!(app.read_with(cx, |app, _| app.view()), View::Workspace);
}

#[gpui::test]
fn rerun_doesnt_clear_completed_at(cx: &mut TestAppContext) {
    let at = "2026-10-01T09:30:00Z";
    let (app, config, onboarding) = offline(Some(at), cx);
    onboarding.update(cx, Onboarding::rerun);
    assert_eq!(app.read_with(cx, |app, _| app.view()), View::Onboarding);
    assert!(onboarding.read_with(cx, |onboarding, _| onboarding.wizard().rerun));

    onboarding.update(cx, |onboarding, cx| {
        onboarding.pick(Some(Start::Folder), cx);
        onboarding.proceed(cx);
        onboarding.defer(cx);
        onboarding.defer(cx);
        onboarding.proceed(cx);
        onboarding.finish(false, cx);
    });

    config.read_with(cx, |config, _| {
        assert_eq!(config.finished(), 0, "a rerun marks nothing done again");
        assert_eq!(config.pending(SettingId::OnboardingCompletedAt), None);
        let kept = config
            .snapshot()
            .and_then(|snapshot| {
                snapshot
                    .values
                    .iter()
                    .find(|resolved| resolved.id == SettingId::OnboardingCompletedAt)
            })
            .map(|resolved| resolved.value.clone());
        assert_eq!(kept, Some(json!(at)));
    });
}

#[gpui::test]
fn the_title_band_stays_over_the_wizard(cx: &mut TestAppContext) {
    cx.update(|cx| ensemblr_ui::theme::init_with(ensemblr_ui::theme::Look::Ensemblr, cx));
    let (app, _, onboarding) = offline(None, cx);
    let cx = open_window(app.clone(), cx);
    onboarding.update(cx, Onboarding::first_run);
    cx.run_until_parked();

    assert!(cx.debug_bounds("title-first").is_some(), "the band shows");
    assert!(
        cx.debug_bounds("wizard").is_some(),
        "the wizard shows under it"
    );
}
