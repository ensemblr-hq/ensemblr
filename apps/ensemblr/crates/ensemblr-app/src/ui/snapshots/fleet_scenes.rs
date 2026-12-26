//! D6's scenes: the Fleet section (not joined, with members, listening on
//! chosen addresses with a problem), the Remove confirmation, and an
//! Environment's card with "Add to My Fleet" and with "Not in this Fleet any
//! more" (phase 19, part D6 §7.4).

use std::collections::BTreeMap;
use std::net::{IpAddr, SocketAddr};

use ensemblr_client::{
    ClientError, DialError, FleetList, FleetMember, FleetView, Listen, ListenSetting, SshTarget,
    TunnelFailure,
};
use ensemblr_core::fleet::MachineKey;
use ensemblr_core::product::Channel;
use ensemblr_ui::snapshots::SIZES;
use ensemblr_ui::title_bar::Chrome;
use gpui::{AnyView, App, Window};

use super::environments::settings::{env, on_pane, status};
use super::surface::{Driver, Surface};
use super::{Chromes, Scene};
use crate::model::Connection;
use crate::model::environment::Reach;
use crate::model::fleet::Pick;
use crate::model::issues::IssuesModel;
use crate::model::settings::Pane;
use crate::state::app::AppState;
use crate::state::environments::EnvironmentConn;
use crate::state::environments::add::Failure;
use crate::ui::fleet::remove;
use crate::ui::snapshots::fixtures::crowded;

pub(super) fn scenes() -> Vec<Scene> {
    let scene = |name, build| Scene {
        name,
        sizes: &SIZES,
        chromes: Chromes::Both,
        build,
    };
    vec![
        scene("fleet-remove-confirm", remove_confirm),
        scene("fleet-share-remove", remove_shared),
        scene("fleet-share-remove-long", remove_shared_long),
        scene("environment-row-add-to-fleet", add_to_fleet),
        scene("environment-row-not-admitted", not_admitted),
    ]
}

/// What `Fleet…` does to the page, as a person's scroll: a headless window
/// never runs the next-frame callback the real scroll uses, so the scene
/// scrolls the Fleet section's top to the page's, a little below it.
pub(super) fn scroll_to_fleet(driver: &mut Driver<'_>) {
    const MARGIN: f32 = 24.;
    let fleet = driver.find("settings-fleet").top();
    let page = driver.find("settings-pane").top();
    driver.scroll_down("settings-pane", f32::from(fleet - page) - MARGIN);
}

/// Returns the scenes `Fleet…` opens, scrolled to the Fleet section, and
/// those of an Environment's card with its Details or its ⋯ menu open.
pub(super) fn surfaces() -> Vec<Surface> {
    let surface = |name, build| Surface {
        name,
        sizes: &SIZES,
        chromes: Chromes::Both,
        build,
        act: Some(scroll_to_fleet),
    };
    vec![
        surface("fleet-not-joined", not_joined),
        surface("fleet-members", members),
        surface("fleet-listen-chosen", listen_chosen),
        Surface {
            act: Some(open_reach),
            ..surface("fleet-reach-open", members)
        },
        Surface {
            act: Some(open_details),
            ..surface("environment-details-open", members)
        },
        Surface {
            act: Some(open_first_menu),
            ..surface("environment-menu-member", members)
        },
        Surface {
            act: Some(open_second_menu),
            ..surface("environment-menu-duplicate", duplicate)
        },
    ]
}

/// The first saved Environment's ⋯ menu, opened with `driver`.
fn open_first_menu(driver: &mut Driver<'_>) {
    driver.click("environment-more-Other(0)");
}

/// The second saved Environment's ⋯ menu, opened with `driver`.
fn open_second_menu(driver: &mut Driver<'_>) {
    driver.click("environment-more-Other(1)");
}

/// The Fleet section with its port and hostnames shown.
fn open_reach(driver: &mut Driver<'_>) {
    scroll_to_fleet(driver);
    driver.click("fleet-reach");
}

/// This computer's card with its Details shown: its version and addresses.
fn open_details(driver: &mut Driver<'_>) {
    driver.click("environment-details-Own");
}

/// Machine `n`'s key.
pub(super) fn key(n: u8) -> MachineKey {
    MachineKey([n; 32])
}

fn ip(text: &str) -> IpAddr {
    text.parse()
        .unwrap_or(IpAddr::V4(std::net::Ipv4Addr::UNSPECIFIED))
}

/// Machine `n` of the Fleet, called `name`, added by Machine `added_by`,
/// with its `addresses` and hostnames.
pub(super) fn member(
    n: u8,
    name: &str,
    added_by: u8,
    addresses: &[&str],
    hostnames: &[&str],
) -> FleetMember {
    FleetMember {
        key: key(n),
        environment: env(u128::from(n)),
        name: name.to_owned(),
        added_by: key(added_by),
        revision: 1,
        addresses: addresses.iter().map(|text| ip(text)).collect(),
        hostnames: hostnames.iter().map(|text| (*text).to_owned()).collect(),
        port: PORT,
    }
}

/// The Release Channel's Fleet port, where no setting moves it.
const PORT: u16 = Channel::Release.fleet_port();

/// The Fleet this Machine, `ci-mac`, is in: the studio, which it added, and
/// a build box the studio added.
pub(super) fn view(joined: bool, setting: ListenSetting, problem: Option<&str>) -> FleetView {
    let port = setting.port.unwrap_or(PORT);
    let listening = match &setting.mode {
        Listen::Off => Vec::new(),
        Listen::All => vec![SocketAddr::new(ip("::"), port)],
        Listen::Addresses(addresses) => addresses
            .iter()
            .map(|address| SocketAddr::new(*address, port))
            .collect(),
    };
    // A failed bind leaves nothing bound: the daemon drops the old sockets
    // first.
    let bound = joined && problem.is_none();
    let listening = if bound { listening } else { Vec::new() };
    // What the daemon advertises for this Machine (its fleet/listen.rs
    // `reach`): only addresses something listens on, on the setting's port.
    let addresses = match &setting.mode {
        Listen::All if !listening.is_empty() => vec![ip("192.168.1.10"), ip("fd00::10")],
        _ => listening.iter().map(SocketAddr::ip).collect(),
    };
    let mine = FleetMember {
        addresses,
        port,
        ..member(1, "ci-mac", 1, &[], &["ci-mac.tailnet.ts.net"])
    };
    let all = [
        mine.clone(),
        member(2, "studio", 1, &["192.168.1.20"], &[]),
        member(3, "build-box", 2, &["203.0.113.7"], &["build.example.com"]),
    ];
    FleetView {
        me: joined.then_some(mine),
        list: FleetList {
            members: if joined {
                all.into_iter().map(|m| (m.key, m)).collect()
            } else {
                BTreeMap::new()
            },
            removed: BTreeMap::new(),
            ..FleetList::default()
        },
        listening,
        setting,
        listen_problem: problem.map(str::to_owned),
    }
}

fn ssh(host: &str) -> SshTarget {
    SshTarget {
        host: host.to_owned(),
        user: Some("you".to_owned()),
        port: None,
        identity: None,
    }
}

/// The saved Environment of Fleet member `n`, standing as `connection`,
/// with an SSH route too when `with_ssh`.
pub(super) fn fleet_entry(
    n: u8,
    name: &str,
    connection: Connection,
    with_ssh: bool,
) -> EnvironmentConn {
    let ssh = with_ssh.then(|| (ssh(&format!("{name}.local")), None));
    let mut conn = EnvironmentConn::saved(
        env(u128::from(n)),
        name.to_owned(),
        Reach::Fleet {
            member: Box::new(member(n, name, 1, &["192.168.1.20"], &[])),
            ssh,
        },
    );
    conn.connection = connection;
    conn
}

/// This Machine's daemon as it describes itself.
pub(super) fn own() -> ensemblr_client::DaemonStatus {
    status(env(1), "ci-mac", "0.3.0", &["192.168.1.10", "fd00::10"])
}

/// This Machine alone: nothing else to scroll past.
fn alone(fleet: FleetView) -> AppState {
    crowded()
        .with_environments(Some(own()), Vec::new())
        .with_fleet(fleet)
}

/// This Machine in the Fleet with the studio answering and the build box not.
fn with_members(fleet: FleetView) -> AppState {
    let mut studio = fleet_entry(2, "studio", Connection::Ready, true);
    studio.status = Some(status(env(2), "studio", "0.3.0", &["192.168.1.20"]));
    let build = fleet_entry(3, "build-box", Connection::Unreachable, false);
    crowded()
        .with_environments(Some(own()), vec![studio, build])
        .with_fleet(fleet)
}

fn all_interfaces() -> ListenSetting {
    ListenSetting::default()
}

fn not_joined(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    let app = alone(view(false, all_interfaces(), None));
    on_pane(app, Pane::Environments, chrome, window, cx).0
}

fn members(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    let app = with_members(view(true, all_interfaces(), None));
    on_pane(app, Pane::Environments, chrome, window, cx).0
}

/// Returns the Environments pane's view, drawn with `chrome` in `window` and
/// built with `cx`, with the studio listed twice: over the Fleet or `ssh`,
/// and again over the Fleet alone.
fn duplicate(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    let mut studio = fleet_entry(2, "studio", Connection::Ready, true);
    studio.status = Some(status(env(2), "studio", "0.3.0", &["192.168.1.20"]));
    let mut twin = fleet_entry(2, "studio", Connection::Connecting, false);
    twin.status = Some(status(env(2), "studio", "0.3.0", &["192.168.1.20"]));
    twin.duplicate_of = Some(env(2));
    let app = crowded()
        .with_environments(Some(own()), vec![studio, twin])
        .with_fleet(view(true, all_interfaces(), None));
    on_pane(app, Pane::Environments, chrome, window, cx).0
}

fn listen_chosen(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    let setting = ListenSetting {
        mode: Listen::Addresses(vec![ip("192.168.1.10")]),
        port: Some(7800),
    };
    let problem = "Couldn't listen on 192.168.1.10:7800: Address already in use.";
    let app = alone(view(true, setting, Some(problem)));
    on_pane(app, Pane::Environments, chrome, window, cx).0
}

fn remove_confirm(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    let app = with_members(view(true, all_interfaces(), None));
    let (view, app) = on_pane(app, Pane::Environments, chrome, window, cx);
    window.defer(cx, move |window, cx| {
        remove::confirm(
            &app,
            key(2),
            "studio",
            &["build-box".to_owned()],
            window,
            cx,
        );
    });
    view
}

/// Returns the removal dialog over shared accounts and rows, drawn with
/// `chrome` in `window` and built with `cx`.
fn remove_shared(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    remove_over(super::fleet_share::shared_model(), &[], chrome, window, cx)
}

/// Returns the removal dialog at its longest: eight Linear accounts, long
/// names, and a Machine that added another. Drawn with `chrome` in `window`
/// and built with `cx`.
fn remove_shared_long(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    let model = super::fleet_share::crowded_model();
    remove_over(model, &["build-box".to_owned()], chrome, window, cx)
}

/// Returns the removal dialog of "studio", which `added` others, over the
/// accounts of `model`, drawn with `chrome` in `window` and built with `cx`.
fn remove_over(
    model: IssuesModel,
    added: &[String],
    chrome: Chrome,
    window: &mut Window,
    cx: &mut App,
) -> AnyView {
    let app = with_members(view(true, all_interfaces(), None));
    let (view, app) = on_pane(app, Pane::Environments, chrome, window, cx);
    app.update(cx, |app, cx| app.set_issues_fixture(model, cx));
    let added = added.to_vec();
    window.defer(cx, move |window, cx| {
        remove::confirm(&app, key(2), "studio", &added, window, cx);
    });
    view
}

fn add_to_fleet(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    let mut studio = EnvironmentConn::saved(
        env(2),
        "studio".to_owned(),
        Reach::Ssh(ssh("studio.local"), None),
    );
    studio.connection = Connection::Ready;
    studio.status = Some(status(env(2), "studio", "0.3.0", &["192.168.1.20"]));
    let app = crowded()
        .with_environments(Some(own()), vec![studio])
        .with_fleet(view(false, all_interfaces(), None));
    let (view, state) = on_pane(app, Pane::Environments, chrome, window, cx);
    state.update(cx, |app, cx| {
        app.pick_in_fleet(Pick::Environment(env(2)), cx);
    });
    view
}

fn not_admitted(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    let mut build = fleet_entry(3, "build-box", Connection::Unreachable, false);
    build.failure = Some(Failure::of(
        "build-box",
        &ClientError::Unroutable(DialError::Fleet {
            target: "fleet://build-box".to_owned(),
            failure: TunnelFailure::NotAdmitted,
        }),
    ));
    let app = crowded()
        .with_environments(Some(own()), vec![build])
        .with_fleet(view(true, all_interfaces(), None));
    on_pane(app, Pane::Environments, chrome, window, cx).0
}
