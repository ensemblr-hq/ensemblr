//! What a Fleet shares (phase 32): Settings → Integrations with the shared
//! line and a Linear account that waits, and a repository's Secret rows,
//! one of them marked "Only on this Machine".

use ensemblr_client::integrations::{
    FleetSharing, KeyringState, LinearAccountInfo, LinkOrigin, SecretRowReach, TrackerAccountState,
};
use ensemblr_ui::snapshots::SIZES;
use ensemblr_ui::title_bar::Chrome;
use gpui::{AnyView, App, AppContext as _, Window};

use super::Chromes;
use super::fixtures::crowded;
use super::surface::Surface;
use crate::model::View;
use crate::model::issues::IssuesModel;
use crate::model::secrets::RowScope;
use crate::model::settings::{Pane, Route};
use crate::model::workspaces::testing::project_id;
use crate::state::layout::Layout;
use crate::state::prefs::Prefs;
use crate::ui::main_window::MainWindow;

/// Returns the four scenes, each scrolled to what it is about.
pub(super) fn surfaces() -> Vec<Surface> {
    let surface = |name, build, act| Surface {
        name,
        sizes: &SIZES,
        chromes: Chromes::Both,
        build,
        act,
    };
    vec![
        surface(
            "fleet-share-linear",
            integrations,
            Some(|d| d.scroll_into_view("linear-waiting", "settings-pane")),
        ),
        surface(
            "fleet-share-kaneo",
            integrations,
            Some(|d| d.scroll_into_view("kaneo-accounts", "settings-pane")),
        ),
        surface(
            "fleet-share-infisical",
            integrations,
            Some(|d| d.scroll_into_view("infisical-add-from-settings", "settings-pane")),
        ),
        surface(
            "fleet-share-rows",
            rows,
            Some(|d| d.scroll_into_view("secret-row-add", "settings-pane")),
        ),
    ]
}

/// Returns [`shared_model`] with eight Linear accounts and long names in
/// every service.
pub(super) fn crowded_model() -> IssuesModel {
    const ORGANIZATIONS: [&str; 8] = [
        "Acme",
        "Northstar Logistics International",
        "Halvorsen & Partners",
        "Blue Ridge Observatory",
        "Municipal Water Authority",
        "Kestrel",
        "Fjord Robotics Research",
        "Old Harbour Printing Cooperative",
    ];
    let mut model = shared_model();
    if let Some(info) = model.info.as_mut() {
        if let Some(first) = info.linear.first().cloned() {
            info.linear = ORGANIZATIONS
                .iter()
                .map(|name| LinearAccountInfo {
                    organization_name: (*name).to_owned(),
                    ..first.clone()
                })
                .collect();
        }
        if let Some(account) = info.kaneo.first_mut() {
            account.instance_name = Some("Northstar Logistics International Planning".to_owned());
        }
        if let Some(account) = info.infisical.first_mut() {
            account.label = String::from("Production deployments, Frankfurt and Dublin");
        }
    }
    model
}

/// Returns accounts of an Environment in a Fleet, its second Linear account
/// waiting for it.
pub(super) fn shared_model() -> IssuesModel {
    let mut model = super::issues_view::mixed_fixture(None);
    if let Some(info) = model.info.as_mut() {
        info.keyring = KeyringState::Keychain;
        info.fleet = Some(FleetSharing {
            shared_rows: 4,
            synced: false,
        });
        info.infisical = super::integrations_secrets::fixture(LinkOrigin::Detected)
            .info
            .infisical;
        if let Some(account) = info.linear.get_mut(1) {
            account.state = TrackerAccountState::WaitingForFleet;
        }
    }
    model
}

/// Returns Settings → Integrations inside a Fleet, drawn with `chrome` in
/// `window` and built with `cx`.
fn integrations(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    framed(Pane::Integrations, None, chrome, window, cx)
}

/// Returns a repository's Secrets pane with a shared and two marked rows,
/// drawn with `chrome` in `window` and built with `cx`.
fn rows(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    framed(Pane::RepoSecrets, Some(project_id(2)), chrome, window, cx)
}

/// Returns `pane` about `project` in a Main window, over the shared accounts
/// and rows. `chrome`, `window` and `cx` build it.
fn framed(
    pane: Pane,
    project: Option<ensemblr_core::ProjectId>,
    chrome: Chrome,
    window: &mut Window,
    cx: &mut App,
) -> AnyView {
    let model = shared_model();
    let mut fixture = super::integrations_secrets::fixture(LinkOrigin::Detected);
    if let Some(info) = model.info.clone() {
        fixture.info = info;
    }
    if let Some(rows) = fixture.rows.get_mut(&RowScope::Repository) {
        let reaches = [
            SecretRowReach::Shared,
            SecretRowReach::OnlyHere {
                covers_shared: true,
            },
        ];
        for (row, reach) in rows.iter_mut().zip(reaches) {
            row.reach = reach;
        }
    }
    cx.set_global(fixture);
    let app = cx.new(|_| crowded());
    Prefs::offline(&app, cx);
    if let Some(config) = Prefs::get(cx).map(|prefs| prefs.config.clone()) {
        config.update(cx, |config, cx| {
            config.receive(super::settings::snapshot(&super::settings::usual()), cx);
        });
    }
    app.update(cx, |app, cx| app.set_issues_fixture(model, cx));
    let layout = cx.new(|_| Layout::in_memory());
    let main = cx.new(|cx| MainWindow::new(app.clone(), layout, chrome, window, cx));
    app.update(cx, |app, cx| {
        app.show(View::Settings(Route { pane, project }), cx);
    });
    main.into()
}
