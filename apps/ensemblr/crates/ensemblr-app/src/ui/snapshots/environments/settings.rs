//! B5's scenes: the Environments pane, the Add dialog and its failure, `ssh`'s
//! two questions, Settings naming its Environment and the version-mismatch
//! message (phase 19, part B §10.5).

use std::path::{Path, PathBuf};

use ensemblr_client::{DaemonStatus, DialError, Older, SshTarget, WorkspacesEvent};
use ensemblr_core::EnvironmentId;
use ensemblr_core::paths::Places;
use ensemblr_core::product::Product;
use ensemblr_ui::snapshots::SIZES;
use ensemblr_ui::title_bar::Chrome;
use gpui::{AnyView, App, AppContext as _, Window};

use crate::model::Connection;
use crate::model::View;
use crate::model::environment::Reach;
use crate::model::issues::IssuesModel;
use crate::model::settings::{Pane, Route};
use crate::model::workspaces::Everything;
use crate::model::workspaces::testing::{project, project_id};
use crate::state::app::{AppState, Feed};
use crate::state::environments::EnvironmentConn;
use crate::state::environments::add::{Failure, Progress};
use crate::state::environments::askpass::{Context as AskContext, Incoming};
use crate::state::layout::Layout;
use crate::state::prefs::Prefs;
use crate::state::repo_settings::Merge;
use crate::ui::environments::{add, askpass};
use crate::ui::main_window::MainWindow;
use crate::ui::snapshots::fixtures::crowded;
use crate::ui::snapshots::repo_settings as repo;
use crate::ui::snapshots::settings as base;
use crate::ui::snapshots::{Chromes, Scene};

pub(super) fn scenes() -> Vec<Scene> {
    let scene = |name, build| Scene {
        name,
        sizes: &SIZES,
        chromes: Chromes::Both,
        build,
    };
    vec![
        scene("environment-settings-pane", pane),
        scene("environment-add", adding),
        scene("environment-add-failed", add_failed),
        scene("environment-askpass-password", askpass_password),
        scene("environment-askpass-host-key", askpass_host_key),
        scene("environment-settings-header", header),
        scene("environment-settings-remote", remote),
        scene("environment-settings-unreachable", unreachable),
        scene("environment-settings-repository", repository),
        scene("environment-mismatch", mismatched),
    ]
}

/// A fixed id.
pub(in crate::ui::snapshots) fn env(n: u128) -> EnvironmentId {
    EnvironmentId::from_uuid(uuid::Uuid::from_u128(n))
}

/// What a daemon says about itself.
pub(in crate::ui::snapshots) fn status(
    id: EnvironmentId,
    machine: &str,
    version: &str,
    addresses: &[&str],
) -> DaemonStatus {
    DaemonStatus {
        product: Product::built(),
        version: version.to_owned(),
        pid: 4242,
        places: Places::under(Path::new("/home/you/.local/share/dev.ensemblr.app")),
        environment: id,
        machine: machine.to_owned(),
        home: PathBuf::from("/home/you"),
        addresses: addresses.iter().filter_map(|a| a.parse().ok()).collect(),
    }
}

/// A saved Environment as it stands.
fn saved(
    n: u128,
    name: &str,
    host: &str,
    connection: Connection,
    state: impl FnOnce(&mut EnvironmentConn),
) -> EnvironmentConn {
    let target = SshTarget {
        host: host.to_owned(),
        user: Some("you".to_owned()),
        port: None,
        identity: None,
    };
    let mut conn = EnvironmentConn::saved(env(n), name.to_owned(), Reach::Ssh(target, None));
    conn.connection = connection;
    state(&mut conn);
    conn
}

/// This computer and three others: one answering, one that can't be reached
/// and one that needs an update.
pub(super) fn state() -> AppState {
    let ready = saved(2, "studio", "studio.local", Connection::Ready, |conn| {
        conn.status = Some(status(env(2), "studio", "0.3.0", &["192.168.1.20"]));
    });
    let unreachable = saved(
        3,
        "build-box",
        "build.example.com",
        Connection::Unreachable,
        |conn| {
            conn.failure = Some(Failure::of(
                "build-box",
                &ensemblr_client::ClientError::Unroutable(DialError::Ssh {
                    target: "ssh://you@build.example.com".to_owned(),
                    status: Some(255),
                    stderr: "ssh: connect to host build.example.com port 22: Operation timed out"
                        .to_owned(),
                }),
            ));
        },
    );
    let outdated = saved(
        4,
        "old-laptop",
        "old-laptop.local",
        Connection::Incompatible,
        |conn| {
            conn.older = Some(Older::Environment);
        },
    );
    crowded().with_environments(
        Some(status(
            env(1),
            "ci-mac",
            "0.3.0",
            &["192.168.1.10", "fd00::10"],
        )),
        vec![ready, unreachable, outdated],
    )
}

/// Returns the Main window on Settings at `pane`, over `app`, and the app's
/// state, in `chrome` and `window`, made through `cx`.
pub(in crate::ui::snapshots) fn on_pane(
    app: AppState,
    pane: Pane,
    chrome: Chrome,
    window: &mut Window,
    cx: &mut App,
) -> (AnyView, gpui::Entity<AppState>) {
    on_route(app, Route::to(pane), None, chrome, window, cx)
}

/// Returns the Main window on Settings at `route`, over `app`, and the app's
/// state, in `chrome` and `window`, made through `cx`, with the usual config
/// and, when given, `issues` as the Issues view's answers.
pub(in crate::ui::snapshots) fn on_route(
    app: AppState,
    route: Route,
    issues: Option<IssuesModel>,
    chrome: Chrome,
    window: &mut Window,
    cx: &mut App,
) -> (AnyView, gpui::Entity<AppState>) {
    let app = cx.new(|_| app);
    Prefs::offline(&app, cx);
    if let Some(config) = Prefs::get(cx).map(|prefs| prefs.config.clone()) {
        config.update(cx, |config, cx| {
            config.receive(base::snapshot(&base::usual()), cx);
        });
    }
    if let Some(issues) = issues {
        app.update(cx, |app, cx| app.set_issues_fixture(issues, cx));
    }
    let layout = cx.new(|_| Layout::in_memory());
    let main = cx.new(|cx| MainWindow::new(app.clone(), layout, chrome, window, cx));
    app.update(cx, |app: &mut AppState, cx| {
        app.show(View::Settings(route), cx);
    });
    (main.into(), app)
}

/// Scripts of a repository this computer and `studio` both hold, so the
/// computer picker sits beside the title, over `window` with `chrome`.
fn repository(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    const ORIGIN: &str = "github.com/you/concierge";
    let mut app = crowded();
    let mut clone = project(101, "concierge");
    clone.origin = Some(ORIGIN.to_owned());
    if let Some(mut info) = app.store().project(project_id(repo::PROJECT)).cloned() {
        info.origin = Some(ORIGIN.to_owned());
        app.fold(Feed::Event(WorkspacesEvent::ProjectChanged(info)));
    }
    let app = app.with_own_environment(env(1)).with_ready_environment(
        env(2),
        "Studio server",
        Everything {
            projects: vec![clone],
            ..Everything::default()
        },
    );
    repo::framed(
        Pane::RepoScripts,
        app,
        repo::on_workspace(),
        Merge::Idle,
        chrome,
        window,
        cx,
    )
}

fn pane(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    on_pane(state(), Pane::Environments, chrome, window, cx).0
}

fn adding(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    let (view, app) = on_pane(state(), Pane::Environments, chrome, window, cx);
    window.defer(cx, move |window, cx| {
        let _view = add::open(&app, None, window, cx);
    });
    view
}

fn add_failed(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    let (view, app) = on_pane(state(), Pane::Environments, chrome, window, cx);
    window.defer(cx, move |window, cx| {
        let dialog = add::open(&app, None, window, cx);
        dialog.read(cx).host.clone().update(cx, |host, cx| {
            host.set_value("build.example.com", window, cx);
        });
        dialog.read(cx).adding.clone().update(cx, |adding, cx| {
            adding.show(
                Progress::Failed(Failure::of(
                    "build.example.com",
                    &ensemblr_client::ClientError::Unroutable(DialError::Ssh {
                        target: "ssh://build.example.com".to_owned(),
                        status: Some(255),
                        stderr: "you@build.example.com: Permission denied (publickey,password)."
                            .to_owned(),
                    }),
                )),
                cx,
            );
        });
    });
    view
}

fn asking(prompt: &'static str, chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    let (view, app) = on_pane(state(), Pane::Environments, chrome, window, cx);
    window.defer(cx, move |window, cx| {
        let context = AskContext {
            label: "build.example.com".to_owned(),
            env: None,
        };
        askpass::open(&app, Incoming::detached(context, prompt), window, cx);
    });
    view
}

fn askpass_password(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    asking("you@build.example.com's password: ", chrome, window, cx)
}

fn askpass_host_key(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    asking(
        "The authenticity of host 'build.example.com (203.0.113.7)' can't be established.\nED25519 key fingerprint is SHA256:Qb3kP0nVxC1m9mH0eU2aWc5ZlE8sT7yR4dJ6uF1gXhA.\nAre you sure you want to continue connecting (yes/no/[fingerprint])? ",
        chrome,
        window,
        cx,
    )
}

/// Settings on General, naming the Environment of the selected Workspace.
fn header(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    on_pane(state(), Pane::General, chrome, window, cx).0
}

/// Settings editing another Environment's General: its own values, with
/// the rows only this app reads greyed.
fn remote(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    cx.set_global(crate::ui::settings::header::StartEditing(env(2)));
    cx.set_global(crate::ui::settings::header::ElsewhereFixture(
        base::snapshot(&base::usual()),
    ));
    on_pane(state(), Pane::General, chrome, window, cx).0
}

/// Settings naming an Environment that can't be reached: one line in place
/// of its pane.
fn unreachable(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    cx.set_global(crate::ui::settings::header::StartEditing(env(3)));
    on_pane(state(), Pane::General, chrome, window, cx).0
}

/// The centre's message while this app is older than Ensemblr on another
/// computer.
fn mismatched(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    let app = cx.new(|_| crowded().with_own_mismatch(Older::App));
    Prefs::offline(&app, cx);
    let layout = cx.new(|_| Layout::in_memory());
    cx.new(|cx| MainWindow::new(app, layout, chrome, window, cx))
        .into()
}
