//! B6's scenes: the folder browser over another Environment's disk
//! (phase 19, part B §10.5).

use std::path::PathBuf;

use ensemblr_client::{FolderEntry, FolderEntryKind, FolderListing};
use ensemblr_core::EnvironmentId;
use ensemblr_ui::snapshots::SIZES;
use ensemblr_ui::title_bar::Chrome;
use gpui::{AnyView, App, AppContext as _, Entity, Window};

use crate::model::Connection;
use crate::model::folder_browser::Listing;
use crate::state::app::AppState;
use crate::state::environments::EnvironmentConn;
use crate::state::folders::{EnvChoice, FolderBrowser, Pick};
use crate::state::layout::Layout;
use crate::state::prefs::Prefs;
use crate::ui::folder_browser;
use crate::ui::main_window::MainWindow;
use crate::ui::projects;
use crate::ui::snapshots::fixtures::crowded;
use crate::ui::snapshots::open_in::no_targets;
use crate::ui::snapshots::{Chromes, Scene};

pub(super) fn scenes() -> Vec<Scene> {
    let scene = |name, build| Scene {
        name,
        sizes: &SIZES,
        chromes: Chromes::Both,
        build,
    };
    vec![
        scene("environment-folder-browser", browsing),
        scene("environment-folder-browser-files", choosing_files),
        scene("environment-folder-browser-denied", denied),
        scene("environment-quick-start", quick_start),
        scene("environment-github-clone", github_clone),
    ]
}

fn env(n: u128) -> EnvironmentId {
    EnvironmentId::from_uuid(uuid::Uuid::from_u128(n))
}

fn choices() -> Vec<EnvChoice> {
    vec![
        EnvChoice {
            id: env(1),
            name: "this mac".into(),
        },
        EnvChoice {
            id: env(2),
            name: "build-box".into(),
        },
    ]
}

fn entry(name: &str, kind: FolderEntryKind) -> FolderEntry {
    FolderEntry {
        name: name.to_owned(),
        kind,
        hidden: name.starts_with('.'),
    }
}

fn code_folder() -> Listing {
    Listing::Ready(FolderListing {
        path: PathBuf::from("/home/ci/code"),
        parent: Some(PathBuf::from("/home/ci")),
        entries: vec![
            entry("billing-dashboard", FolderEntryKind::Folder),
            entry("ensemblr", FolderEntryKind::Folder),
            entry("notes", FolderEntryKind::Folder),
            entry("scratch", FolderEntryKind::Link),
            entry(".cache", FolderEntryKind::Folder),
            entry("todo.md", FolderEntryKind::File),
            entry("Makefile", FolderEntryKind::File),
        ],
    })
}

fn open(
    chrome: Chrome,
    what: Pick,
    listing: Listing,
    chosen: Vec<PathBuf>,
    window: &mut Window,
    cx: &mut App,
) -> AnyView {
    let main = no_targets(chrome, window, cx);
    let browser = cx.new(|_| {
        let mut browser =
            FolderBrowser::fixture(env(2), choices(), what, PathBuf::from("/home/ci"), listing);
        browser.chosen = chosen;
        // The folder the user was in before the one that failed.
        if let Listing::Ready(ready) = code_folder() {
            browser.anchor = Some(ready);
        }
        browser
    });
    window.defer(cx, move |window, cx| {
        folder_browser::show(&browser, window, cx);
    });
    main
}

/// Two Environments Ready, so the choice shows; a folder chosen.
fn browsing(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    open(
        chrome,
        Pick::folder("Choose"),
        code_folder(),
        vec![PathBuf::from("/home/ci/code/ensemblr")],
        window,
        cx,
    )
}

/// Files too: the file rows are for choosing, none chosen yet.
fn choosing_files(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    let what = Pick {
        folders: false,
        files: true,
        multiple: true,
        accept: "Choose",
        pinned: false,
    };
    open(chrome, what, code_folder(), Vec::new(), window, cx)
}

/// A folder the daemon's user may not read.
fn denied(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    open(
        chrome,
        Pick::folder("Choose"),
        Listing::Failed("Ensemblr can't read that folder.".to_owned()),
        Vec::new(),
        window,
        cx,
    )
}

/// The window with this computer and "build-box" both Ready, so the
/// flows that add a Project offer the choice of Environment.
fn two_environments(
    chrome: Chrome,
    window: &mut Window,
    cx: &mut App,
) -> (Entity<AppState>, Entity<MainWindow>) {
    let status = ensemblr_client::DaemonStatus {
        product: ensemblr_core::product::Product::built(),
        version: "0".to_owned(),
        pid: 1,
        places: ensemblr_core::paths::Places::under(std::path::Path::new("/tmp/none")),
        environment: env(1),
        machine: "this mac".to_owned(),
        home: PathBuf::from("/Users/you"),
        addresses: Vec::new(),
    };
    let build_box = EnvironmentConn {
        id: Some(env(2)),
        name: Some("build-box".to_owned()),
        connection: Connection::Ready,
        ..EnvironmentConn::default()
    };
    let app = cx.new(|_| crowded().with_environments(Some(status), vec![build_box]));
    let layout = cx.new(|_| Layout::in_memory());
    Prefs::offline(&app, cx);
    let main = cx.new(|cx| MainWindow::new(app.clone(), layout, chrome, window, cx));
    (app, main)
}

/// Quick start with the choice of Environment at the top.
fn quick_start(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    let (app, main) = two_environments(chrome, window, cx);
    window.defer(cx, move |window, cx| {
        let dialog = projects::show_quick_start(&app, window, cx);
        dialog.update(cx, |dialog, cx| {
            dialog.fill(
                "billing-dashboard",
                PathBuf::from("/home/ci/code"),
                false,
                window,
                cx,
            );
        });
    });
    main.into()
}

/// Clone from GitHub with the choice of Environment at the top.
fn github_clone(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    let (app, main) = two_environments(chrome, window, cx);
    window.defer(cx, move |window, cx| {
        let dialog = projects::show_github(&app, window, cx);
        dialog.update(cx, |dialog, cx| {
            dialog.as_online(cx);
            dialog.receive(Vec::new(), cx);
            dialog.set_location(PathBuf::from("/home/ci/code"), cx);
        });
    });
    main.into()
}
