//! Builder B's scenes: Open in's menu, the dialogs and the footer's setup popover (plan §3.6 #33–34, #40–41).

use std::path::{Path, PathBuf};

use ensemblr_client::WorkspacesEvent;
use ensemblr_client::settings::{ForgeOwners, OpenTarget, OpenTargets};
use ensemblr_core::EnvironmentId;
use ensemblr_core::desktop_entry::TargetKind;
use ensemblr_core::setup::{Check, CheckId, CheckProblem, CheckState, SetupReport};
use ensemblr_ui::snapshots::SIZES;
use ensemblr_ui::title_bar::Chrome;
use gpui::{AnyView, App, AppContext as _, Entity, Window};

use super::fixtures::crowded;
use super::sidebar::health_open;
use super::{Chromes, Scene};
use crate::model::Connection;
use crate::model::environment::Reach;
use crate::model::open_in::testing::targets;
use crate::model::setup::testing::report;
use crate::model::workspaces::testing::{project, workspace, workspace_id};
use crate::state::app::AppState;
use crate::state::environments::EnvironmentConn;
use crate::state::layout::Layout;
use crate::state::prefs::Prefs;
use crate::ui::main_window::MainWindow;
use crate::ui::{open_in, projects};

mod repository;

pub(super) fn scenes() -> Vec<Scene> {
    let scene = |name, build| Scene {
        name,
        sizes: &SIZES,
        chromes: Chromes::Both,
        build,
    };
    let mut all = vec![
        scene("projects-quick-start", quick_start),
        scene("projects-quick-start-owners", quick_start_owners),
        scene("projects-quick-start-loading", quick_start_loading),
        scene("projects-quick-start-gitlab", gitlab_quick_start),
        scene("projects-quick-start-both", quick_start_both),
        scene("projects-quick-start-local-only", quick_start_local_only),
        scene("projects-quick-start-offline", quick_start_offline),
        scene("open-in-targets", open_in_targets),
        scene("open-in-no-ssh", open_in_no_ssh),
        scene("footer-setup-popover", footer_setup_popover),
        scene("footer-setup-popover-ready", footer_setup_popover_ready),
    ];
    all.extend(repository::scenes());
    all
}

/// The five targets' icons, as each app might draw its own, written where
/// the scenes read them.
const ICONS: [(&str, &str); 5] = [
    (
        "code",
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 48 48"><rect width="48" height="48" rx="10" fill="#1f6fd1"/><path d="M30 10 18 24l12 14M18 10l-8 14 8 14" fill="none" stroke="#fff" stroke-width="5" stroke-linecap="round" stroke-linejoin="round"/></svg>"##,
    ),
    (
        "zed",
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 48 48"><rect width="48" height="48" rx="10" fill="#1b1b1f"/><path d="M13 14h22L13 34h22" fill="none" stroke="#f5f5f5" stroke-width="5" stroke-linejoin="round"/></svg>"##,
    ),
    (
        "kate",
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 48 48"><rect width="48" height="48" rx="10" fill="#6d4bc4"/><path d="M12 15h24M12 24h18M12 33h22" stroke="#fff" stroke-width="4" stroke-linecap="round"/></svg>"##,
    ),
    (
        "konsole",
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 48 48"><rect width="48" height="48" rx="10" fill="#232629"/><path d="m12 16 9 8-9 8M25 33h11" fill="none" stroke="#3daee9" stroke-width="4" stroke-linecap="round" stroke-linejoin="round"/></svg>"##,
    ),
    (
        "dolphin",
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 48 48"><path d="M6 14a4 4 0 0 1 4-4h10l4 5h14a4 4 0 0 1 4 4v19a4 4 0 0 1-4 4H10a4 4 0 0 1-4-4Z" fill="#3d8be0"/></svg>"##,
    ),
];

/// Where the fixture icons go: under the snapshots' own folder.
fn icons() -> PathBuf {
    let written = ICONS.map(|(name, svg)| {
        super::fixtures::fixture_file(&format!("open-in/{name}.svg"), svg.as_bytes())
    });
    written[0]
        .parent()
        .map(Path::to_path_buf)
        .unwrap_or_default()
}

/// A Mac's targets as the daemon names them, with the fixture icons under
/// `icons`: three editors, two terminals and Finder. Returns them.
fn mac_targets(icons: &Path) -> Vec<OpenTarget> {
    [
        (
            "com.microsoft.VSCode",
            "Visual Studio Code",
            TargetKind::Editor,
            "code",
        ),
        ("dev.zed.Zed", "Zed", TargetKind::Editor, "zed"),
        ("com.apple.dt.Xcode", "Xcode", TargetKind::Editor, "kate"),
        (
            "com.apple.Terminal",
            "Terminal",
            TargetKind::Terminal,
            "konsole",
        ),
        (
            "com.mitchellh.ghostty",
            "Ghostty",
            TargetKind::Terminal,
            "konsole",
        ),
        (
            "com.apple.finder",
            "Finder",
            TargetKind::FileManager,
            "dolphin",
        ),
    ]
    .into_iter()
    .map(|(id, name, kind, icon)| OpenTarget {
        id: id.to_owned(),
        name: name.to_owned(),
        kind,
        icon: Some(icons.join(format!("{icon}.svg"))),
        ssh: false,
    })
    .collect()
}

/// Returns the setup report of the platform `chrome` draws. The keyring check
/// is Linux's alone, so on a Mac a Linear account to sign in to again is what
/// wants a look instead.
fn setup_of(chrome: Chrome) -> SetupReport {
    let report = report();
    if !matches!(chrome, Chrome::Mac { .. }) {
        return report;
    }
    let checks = report
        .checks
        .into_iter()
        .filter(|check| check.id != CheckId::Keyring)
        .map(|check| match check.id {
            CheckId::Linear => Check {
                state: CheckState::Warning(CheckProblem::LinearReconnect { count: 1 }),
                ..check
            },
            _ => check,
        })
        .collect();
    SetupReport { checks, ..report }
}

/// The crowded Main window with phase 15's state, made in `window` by `cx`, its
/// Open in targets found: those of the platform `chrome` draws. Returns the
/// state and the window's view.
fn window_with_targets(
    chrome: Chrome,
    window: &mut Window,
    cx: &mut App,
) -> (Entity<AppState>, Entity<MainWindow>) {
    let app = cx.new(|_| crowded());
    let layout = cx.new(|_| Layout::in_memory());
    offer_targets(&app, chrome, cx);
    let main = cx.new(|cx| MainWindow::new(app.clone(), layout, chrome, window, cx));
    (app, main)
}

/// Gives `app` phase 15's state with its Open in targets found: those of the
/// platform `chrome` draws. `cx` holds it.
pub(super) fn offer_targets(app: &Entity<AppState>, chrome: Chrome, cx: &mut App) {
    Prefs::offline(app, cx);
    let shown = Prefs::get(cx).map(|prefs| (prefs.open_in.clone(), prefs.setup.clone()));
    if let Some((open_in, setup)) = shown {
        let (found, primary) = if matches!(chrome, Chrome::Mac { .. }) {
            (mac_targets(&icons()), "com.microsoft.VSCode")
        } else {
            let found = targets(&icons())
                .into_iter()
                .map(|mut target| {
                    target.icon = target.icon.map(|icon| icon.with_extension("svg"));
                    target
                })
                .collect();
            (found, "code.desktop")
        };
        open_in.update(cx, |open_in, cx| {
            open_in.receive(
                OpenTargets {
                    targets: found,
                    primary: Some(primary.to_owned()),
                },
                cx,
            );
        });
        setup.update(cx, |setup, cx| setup.receive(setup_of(chrome), cx));
    }
}

/// The crowded window with phase 15's state and no app found to open a
/// Workspace in: the split button's surface clicks it.
pub(super) fn no_targets(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    let app = cx.new(|_| crowded());
    let layout = cx.new(|_| Layout::in_memory());
    Prefs::offline(&app, cx);
    cx.new(|cx| MainWindow::new(app, layout, chrome, window, cx))
        .into()
}

/// The split button at rest, with VS Code as the primary.
fn open_in_targets(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    window_with_targets(chrome, window, cx).1.into()
}

/// The menu of a Workspace on a computer the app has no SSH details for: why
/// nothing opens it, Copy Path and Refresh. Drawn with `chrome` in `window`
/// and built with `cx`.
fn open_in_no_ssh(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    let (app, main) = window_with_targets(chrome, window, cx);
    let remote = workspace_id(90);
    app.update(cx, |app, _| {
        let mut conn = EnvironmentConn::saved(
            EnvironmentId::from_uuid(uuid::Uuid::from_u128(9)),
            "studio".to_owned(),
            Reach::Removed,
        );
        conn.connection = Connection::Ready;
        let own = std::mem::replace(app, AppState::offline());
        *app = own.with_environments(None, vec![conn]);
        app.fold_into_saved(0, WorkspacesEvent::ProjectChanged(project(9, "studio")));
        app.fold_into_saved(0, WorkspacesEvent::WorkspaceChanged(workspace(90, 9, "w")));
    });
    window.defer(cx, move |window, cx| {
        if let Some(state) = Prefs::get(cx).map(|prefs| prefs.open_in.clone()) {
            open_in::show_menu(&app, &state, remote, window, cx);
        }
    });
    main.into()
}

/// The footer's health popover with the setup rollup: GitHub signed out,
/// the keyring's warning, and Open Diagnostics, with Codex's models
/// unreadable.
fn footer_setup_popover(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    let (app, main) = window_with_targets(chrome, window, cx);
    app.update(cx, |app, _| {
        app.fold(crate::state::app::Feed::Event(
            WorkspacesEvent::HarnessesChanged(super::setup_errors::unreadable_harnesses()),
        ));
    });
    health_open(main, cx)
}

/// The footer's health popover when Ensemblr is ready and neither Linear nor
/// Kaneo was ever connected: no check listed or counted. Drawn with `chrome`
/// in `window` and built with `cx`.
fn footer_setup_popover_ready(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    let (_, main) = window_with_targets(chrome, window, cx);
    if let Some(setup) = Prefs::get(cx).map(|prefs| prefs.setup.clone()) {
        setup.update(cx, |setup, cx| {
            setup.receive(ready_without_trackers(chrome), cx);
        });
    }
    health_open(main, cx)
}

/// [`setup_of`] with every check passed but Linear and Kaneo, neither of them
/// ever connected.
fn ready_without_trackers(chrome: Chrome) -> SetupReport {
    let report = setup_of(chrome);
    let mut checks: Vec<Check> = report
        .checks
        .into_iter()
        .filter(|check| check.id != CheckId::Kaneo)
        .map(|check| Check {
            state: CheckState::Passed,
            ..check
        })
        .collect();
    let trackers: Vec<Check> = checks
        .iter()
        .find(|check| check.id == CheckId::Linear)
        .map(|linear| {
            [
                (CheckId::Linear, CheckProblem::LinearNotConnected),
                (CheckId::Kaneo, CheckProblem::KaneoNotConnected),
            ]
            .map(|(id, problem)| Check {
                id,
                state: CheckState::Warning(problem),
                ..linear.clone()
            })
            .into()
        })
        .unwrap_or_default();
    checks.retain(|check| check.id != CheckId::Linear);
    checks.extend(trackers);
    SetupReport {
        ready: true,
        checks,
        ..report
    }
}

/// Quick start with no daemon to ask for the owners: the line says why
/// the Project stays on this computer.
fn quick_start_offline(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    let (app, main) = window_with_targets(chrome, window, cx);
    quick_start_filled(app, main, "/home/you/code", window, cx)
}

/// `main` with the Quick start dialog open and filled in with `parent`.
pub(super) fn quick_start_filled(
    app: Entity<AppState>,
    main: Entity<MainWindow>,
    parent: &str,
    window: &mut Window,
    cx: &mut App,
) -> AnyView {
    let parent = PathBuf::from(parent);
    window.defer(cx, move |window, cx| {
        let dialog = projects::show_quick_start(&app, window, cx);
        dialog.update(cx, |dialog, cx| {
            dialog.fill("billing-dashboard", parent, false, window, cx);
        });
    });
    main.into()
}

/// Quick start with a name typed, the owner chosen and a Parent folder.
fn quick_start(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    quick_start_with(false, true, chrome, window, cx)
}

/// The same while `gh` is asked for the owners: the select's place holds a
/// spinner, and Create waits.
fn quick_start_loading(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    quick_start_with(false, false, chrome, window, cx)
}

/// The same with the owner menu open: the user, two organizations, one of
/// them Owners only.
fn quick_start_owners(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    quick_start_with(true, true, chrome, window, cx)
}

fn quick_start_with(
    menu: bool,
    owners: bool,
    chrome: Chrome,
    window: &mut Window,
    cx: &mut App,
) -> AnyView {
    let (app, main) = window_with_targets(chrome, window, cx);
    window.defer(cx, move |window, cx| {
        let dialog = projects::show_quick_start(&app, window, cx);
        dialog.update(cx, |dialog, cx| {
            dialog.as_online(cx);
            if owners {
                dialog.receive(&projects::testing_owners(), cx);
            }
            dialog.fill(
                "billing-dashboard",
                PathBuf::from("/home/you/code"),
                menu,
                window,
                cx,
            );
        });
    });
    main.into()
}

/// The hosts `glab` is signed in to in the scenes.
const GITLAB_HOSTS: [&str; 2] = ["gitlab.com", "git.corp.example"];

/// Quick start signed in to GitLab alone: the owner menu open over nested
/// groups, one of them closed to new projects. In `chrome` and `window`,
/// through `cx`.
fn gitlab_quick_start(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    let hosts = vec![(GITLAB_HOSTS[0], projects::testing_gitlab_owners())];
    quick_start_signed_in(None, hosts, true, chrome, window, cx)
}

/// Quick start signed in to GitHub, gitlab.com and a self-managed GitLab:
/// one owner menu, open, with a heading for each host. In `chrome` and
/// `window`, through `cx`.
fn quick_start_both(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    let hosts = vec![
        (GITLAB_HOSTS[0], projects::testing_gitlab_owners()),
        (GITLAB_HOSTS[1], projects::testing_self_managed_owners()),
    ];
    let github = Some(projects::testing_owners());
    quick_start_signed_in(github, hosts, true, chrome, window, cx)
}

/// Quick start with neither forge signed in: the Project can only stay on
/// this computer, and the dialog says how to change that. In `chrome` and
/// `window`, through `cx`.
fn quick_start_local_only(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    quick_start_signed_in(None, Vec::new(), false, chrome, window, cx)
}

/// Returns a filled Quick start, signed in to GitHub with `github`'s owners
/// and to each GitLab host of `gitlab` with its own, the owner menu open
/// when `menu`; in `chrome` and `window`, through `cx`.
fn quick_start_signed_in(
    github: Option<ForgeOwners>,
    gitlab: Vec<(&'static str, ForgeOwners)>,
    menu: bool,
    chrome: Chrome,
    window: &mut Window,
    cx: &mut App,
) -> AnyView {
    let (app, main) = window_with_targets(chrome, window, cx);
    window.defer(cx, move |window, cx| {
        let dialog = projects::show_quick_start(&app, window, cx);
        dialog.update(cx, |dialog, cx| {
            dialog.as_signed_in(github, gitlab, cx);
            dialog.fill(
                "billing-dashboard",
                PathBuf::from("/home/you/code"),
                menu,
                window,
                cx,
            );
        });
    });
    main.into()
}
