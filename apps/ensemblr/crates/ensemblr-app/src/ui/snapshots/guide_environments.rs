//! The guide's scenes of Settings > Environments that no other part draws: a
//! card's log, the Add dialog connected, Edit, Remove, a Fleet member's menu,
//! a failed Add to My Fleet and the restore question over a moved copy. Each
//! is rendered at 1440x900 only.

use ensemblr_client::{ClientError, Failure, FleetFailure, ListenSetting, SshTarget};
use ensemblr_core::{MoveId, MovedTo};
use ensemblr_ui::snapshots::SIZES;
use ensemblr_ui::title_bar::Chrome;
use gpui::{AnyView, App, AppContext as _, Entity, Window};

use super::Chromes;
use super::environments::settings::{env, on_pane, status};
use super::fixtures::crowded;
use super::fleet_scenes::{fleet_entry, own, scroll_to_fleet, view};
use super::surface::{Act, Build, Driver, Surface};
use crate::model::Connection;
use crate::model::View;
use crate::model::environment::Reach;
use crate::model::settings::Pane;
use crate::model::workspaces::testing::workspace_id;
use crate::state::app::AppState;
use crate::state::environments::EnvironmentConn;
use crate::state::environments::add::{Found, Progress};
use crate::state::layout::Layout;
use crate::ui::environments::add;
use crate::ui::main_window::MainWindow;
use crate::ui::move_to::banner;

/// The one size the guide's pictures are taken at.
const GUIDE: [(&str, f32, f32); 1] = [SIZES[2]];

/// Returns this part's scenes.
pub(super) fn surfaces() -> Vec<Surface> {
    let surface = |name, build: Build, act: Option<Act>| Surface {
        name,
        sizes: &GUIDE,
        chromes: Chromes::Both,
        build,
        act,
    };
    vec![
        surface("guide-environment-log", studio_pane, Some(show_log)),
        surface("guide-environment-add-connected", connected, None),
        surface("guide-environment-edit", edit, None),
        surface("guide-environment-remove", studio_pane, Some(remove)),
        surface("guide-fleet-member-menu", members, Some(member_menu)),
        surface("guide-fleet-add-failed", add_failed, Some(scroll_to_fleet)),
        surface("guide-move-restore", restore, None),
    ]
}

/// Returns "studio" as an Environment reached over `ssh`, answering, with a
/// few lines of its daemon's log.
fn studio() -> EnvironmentConn {
    let target = SshTarget {
        host: "studio.local".to_owned(),
        user: Some("you".to_owned()),
        port: None,
        identity: None,
    };
    let mut conn = EnvironmentConn::saved(env(2), "studio".to_owned(), Reach::Ssh(target, None));
    conn.connection = Connection::Ready;
    conn.status = Some(status(env(2), "studio", "0.3.0", &["192.168.1.20"]));
    conn.down_log = [
        "2026-12-28T10:41:02.114233Z  INFO ensemblr_daemon::daemon: listening socket=/run/user/1000/ensemblr/daemon.sock",
        "2026-12-28T10:41:02.131870Z  INFO ensemblr_daemon::control::server: the control server listens port=41233",
        "2026-12-28T10:41:02.402516Z  INFO ensemblr_daemon::integrations::keyring: the secret store answers again",
        "2026-12-28T10:44:18.771004Z  INFO ensemblr_daemon::fleet::listen: listening for the Fleet address=192.0.2.20:7362",
    ]
    .map(str::to_owned)
    .to_vec();
    conn
}

/// Returns this computer and `studio`.
fn with_studio() -> AppState {
    crowded().with_environments(Some(own()), vec![studio()])
}

/// The Environments pane over this computer and `studio`, drawn with `chrome`
/// in `window`, built with `cx`.
fn studio_pane(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    on_pane(with_studio(), Pane::Environments, chrome, window, cx).0
}

/// Picks Show Log in studio's ⋯ menu with `driver`.
fn show_log(driver: &mut Driver<'_>) {
    driver.click("environment-more-Other(0)");
    driver.keys("down enter");
}

/// Picks Remove… in studio's ⋯ menu with `driver`.
fn remove(driver: &mut Driver<'_>) {
    driver.click("environment-more-Other(0)");
    driver.keys("down down down enter");
}

/// Puts `dialog` where a good dial of `studio` leaves it.
fn show_connected(dialog: &Entity<add::AddView>, cx: &mut App) {
    let found = Found {
        id: env(2),
        machine: "studio".to_owned(),
        version: "0.3.0".to_owned(),
    };
    dialog.read(cx).adding.clone().update(cx, |adding, cx| {
        adding.show(Progress::Connected(found), cx);
    });
}

/// The Add dialog after a good dial of `studio`, over the pane, drawn with
/// `chrome` in `window`, built with `cx`.
fn connected(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    let (view, app) = on_pane(with_studio(), Pane::Environments, chrome, window, cx);
    window.defer(cx, move |window, cx| {
        let dialog = add::open(&app, None, window, cx);
        dialog.read(cx).host.clone().update(cx, |host, cx| {
            host.set_value("studio.local", window, cx);
        });
        show_connected(&dialog, cx);
    });
    view
}

/// The Edit dialog of `studio` after a good dial, over the pane, drawn with `chrome` in
/// `window`, built with `cx`.
fn edit(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    let (view, app) = on_pane(with_studio(), Pane::Environments, chrome, window, cx);
    window.defer(cx, move |window, cx| {
        let entry = app.read(cx).saved_environments().first().cloned();
        if let Some(entry) = entry {
            let dialog = add::open(&app, Some((0, entry)), window, cx);
            show_connected(&dialog, cx);
        }
    });
    view
}

/// The Environments pane over a Fleet with `studio` and `build-box`, drawn
/// with `chrome` in `window`, built with `cx`.
fn members(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    let app = crowded()
        .with_environments(
            Some(own()),
            vec![
                fleet_entry(2, "studio", Connection::Ready, true),
                fleet_entry(3, "build-box", Connection::Unreachable, false),
            ],
        )
        .with_fleet(view(true, ListenSetting::default(), None));
    on_pane(app, Pane::Environments, chrome, window, cx).0
}

/// Opens the last Fleet member's ⋯ menu with `driver`.
fn member_menu(driver: &mut Driver<'_>) {
    scroll_to_fleet(driver);
    driver.click("fleet-member-more");
}

/// The pane after Add to My Fleet met a `studio` with no keyring, drawn with
/// `chrome` in `window`, built with `cx`.
fn add_failed(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    let refused = ClientError::Daemon(Failure::Fleet(FleetFailure::Keyring {
        reason: "no keyring answers".to_owned(),
    }));
    let app = with_studio()
        .with_fleet(view(false, ListenSetting::default(), None))
        .with_fleet_notice(crate::strings::fleet::add_failed("studio", false, &refused));
    on_pane(app, Pane::Environments, chrome, window, cx).0
}

/// History with the question asked before restoring a copy that lives on
/// "Studio server" now, drawn with `chrome` in `window`, built with `cx`.
fn restore(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    let state = crowded();
    let summary = state.store().workspace(workspace_id(52)).cloned();
    let app = cx.new(|_| state);
    let layout = cx.new(|_| Layout::in_memory());
    let main = cx.new(|cx| MainWindow::new(app.clone(), layout, chrome, window, cx));
    app.update(cx, |app, cx| app.show(View::History, cx));
    if let Some(mut summary) = summary {
        summary.moved_to = Some(MovedTo {
            environment: env(2),
            machine: "Studio server".to_owned(),
            mv: MoveId::from_uuid(uuid::Uuid::from_u128(77)),
        });
        window.defer(cx, move |window, cx| {
            let _asked = banner::restore_ask(&app, &summary, window, cx);
        });
    }
    main.into()
}
