//! Kaneo connect, account health and Setup check scenes at every size and chrome.
use super::{Chromes, Scene};
use crate::{
    model::{issues::IssuesModel, settings::Pane},
    state::prefs::Prefs,
};
use ensemblr_client::integrations::{
    IntegrationsInfo, KaneoAccountInfo, KaneoAccountState, KeyringState,
};
use ensemblr_core::{
    integrations::{IssueCapabilities, KaneoAccountId, Person},
    setup::{CheckId, CheckProblem, CheckState},
};
use ensemblr_ui::{snapshots::SIZES, title_bar::Chrome};
use gpui::{AnyView, App, AppContext as _, Window};

/// Returns Kaneo scenes for each connect and account state.
pub(super) fn scenes() -> Vec<Scene> {
    vec![
        scene("kaneo-account-mixed", |c, w, x| {
            let notice = crate::strings::integrations::kaneo::notice(
                &ensemblr_client::integrations::IntegrationsNotice::KaneoSignInTimedOut,
            );
            let mut model = super::issues_view::mixed_fixture(Some(notice));
            model.kaneo_notice_fails = true;
            settings(model, false, c, w, x)
        }),
        scene("kaneo-issues-mixed", super::issues_view::issues_view_mixed),
        scene(
            "kaneo-issues-mixed-chosen",
            super::issues_view::issues_view_mixed_chosen,
        ),
        scene(
            "kaneo-issues-mixed-menu",
            super::issues_view::issues_view_mixed_chosen,
        ),
        scene("kaneo-connect", |c, w, x| build(None, true, c, w, x)),
        scene("kaneo-connect-invalid", |c, w, x| {
            let view = build(None, false, c, w, x);
            invalid(w, x);
            view
        }),
        scene("kaneo-account-connected", |c, w, x| {
            build(Some(KaneoAccountState::Connected), false, c, w, x)
        }),
        scene("kaneo-account-reconnect", |c, w, x| {
            build(Some(KaneoAccountState::ReconnectRequired), false, c, w, x)
        }),
        scene("kaneo-account-unreachable", |c, w, x| {
            build(Some(KaneoAccountState::Unreachable), false, c, w, x)
        }),
        scene("kaneo-account-spec-refused", |c, w, x| {
            build(
                Some(KaneoAccountState::SpecRefused {
                    missing: vec!["GET /api/task/by-ticket-id/{id}".into()],
                    floor: "v2.29.3".into(),
                }),
                false,
                c,
                w,
                x,
            )
        }),
        scene("setup-kaneo", |c, w, x| {
            setup(CheckProblem::KaneoNotConnected, c, w, x)
        }),
        scene("setup-kaneo-reconnect", |c, w, x| {
            setup(CheckProblem::KaneoReconnect, c, w, x)
        }),
        scene("setup-kaneo-spec-refused", |c, w, x| {
            setup(CheckProblem::KaneoSpecRefused, c, w, x)
        }),
    ]
}

/// Builds the `name` scene with `build`; returns its standard size and chrome configuration.
fn scene(name: &'static str, build: fn(Chrome, &mut Window, &mut App) -> AnyView) -> Scene {
    Scene {
        name,
        build,
        sizes: &SIZES,
        chromes: Chromes::Both,
    }
}

/// Builds a Kaneo account fixture with `state`; returns public account data only.
pub(crate) fn account(state: KaneoAccountState) -> KaneoAccountInfo {
    KaneoAccountInfo {
        id: KaneoAccountId::from_uuid(uuid::Uuid::from_u128(30)),
        address: "https://cloud.kaneo.app".into(),
        api_address: "https://cloud.kaneo.app/api".into(),
        user: Person {
            id: "person-30".into(),
            name: "Alex".into(),
        },
        instance_name: None,
        organizations: vec![],
        state,
        expires_at: Some(1_801_000_000_000),
        capabilities: IssueCapabilities::default(),
    }
}

/// Renders Settings with optional `state` and `dialog` in `chrome`, `window` and `cx`.
fn build(
    state: Option<KaneoAccountState>,
    dialog: bool,
    chrome: Chrome,
    window: &mut Window,
    cx: &mut App,
) -> AnyView {
    let model = IssuesModel {
        info: Some(IntegrationsInfo {
            kaneo: state.map(account).into_iter().collect(),
            linear: vec![],
            infisical: vec![],
            keyring: KeyringState::Memory,
            linear_client_id: true,
            fleet: None,
        }),
        ..Default::default()
    };
    settings(model, dialog, chrome, window, cx)
}

/// Renders Settings → Integrations over `model`, the connect `dialog` open
/// when asked, in `chrome`, `window` and `cx`.
fn settings(
    model: IssuesModel,
    dialog: bool,
    chrome: Chrome,
    window: &mut Window,
    cx: &mut App,
) -> AnyView {
    let app = cx.new(|_| super::fixtures::empty());
    app.update(cx, |app, cx| app.set_issues_fixture(model, cx));
    let view = super::settings::on_settings_in(
        &app,
        Pane::Integrations,
        super::settings::snapshot(&super::settings::usual()),
        |_, _| {},
        chrome,
        window,
        cx,
    );
    if dialog {
        window.defer(cx, move |window, cx| {
            crate::ui::integrations::kaneo::open(&app, None, window, cx);
        });
    }
    view
}

/// Opens a validation refusal in `window` and `cx`; returns nothing.
fn invalid(window: &mut Window, cx: &mut App) {
    let app = cx.new(|_| super::fixtures::empty());
    window.defer(cx, move |window, cx| {
        crate::ui::integrations::kaneo::invalid_fixture(&app, window, cx);
    });
}

/// Shows each Kaneo warning or refusal using `chrome`, `window` and `cx`; returns Diagnostics.
fn setup(problem: CheckProblem, chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    let app = cx.new(|_| super::fixtures::empty());
    let view = super::settings::on_settings_in(
        &app,
        Pane::Diagnostics,
        super::settings::snapshot(&super::settings::usual()),
        |_, _| {},
        chrome,
        window,
        cx,
    );
    if let Some(setup) = Prefs::get(cx).map(|p| p.setup.clone()) {
        let mut report = ensemblr_core::setup::SetupReport::default();
        report.checks.push(ensemblr_core::setup::Check {
            id: CheckId::Kaneo,
            state: CheckState::Warning(problem),
            role: ensemblr_core::setup::Role::Optional,
            relevant: true,
            fixes: vec![],
            facts: vec![],
            checked_at_ms: None,
        });
        setup.update(cx, |setup, cx| setup.receive(report, cx));
    }
    view
}

/// Returns Kaneo surfaces with account rows scrolled into the Settings pane.
pub(super) fn surfaces() -> Vec<super::surface::Surface> {
    scenes()
        .into_iter()
        .map(|scene| {
            let account = scene.name.starts_with("kaneo-account-");
            let mut surface = super::surface::Surface::from(scene);
            if surface.name == "kaneo-issues-mixed-menu" {
                surface.act = Some(|driver| driver.click("issues-account-filter"));
            } else if account {
                surface.act =
                    Some(|driver| driver.scroll_into_view("kaneo-accounts", "settings-pane"));
            }
            surface
        })
        .collect()
}
