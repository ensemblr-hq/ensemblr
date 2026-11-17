//! Builder B's scenes: Open in's menu, the dialogs and the footer's setup popover (plan §3.6 #33–34, #40–41).

use std::path::{Path, PathBuf};

use ensemblr_client::settings::{CloneLine, GhRepo, OpenTargets};
use ensemblr_ui::snapshots::SIZES;
use ensemblr_ui::title_bar::Chrome;
use gpui::{AnyView, App, AppContext as _, Entity, Window};

use super::fixtures::{SELECTED, crowded};
use super::sidebar::health_open;
use super::{Chromes, Scene};
use crate::model::open_in::testing::targets;
use crate::model::setup::testing::report;
use crate::model::workspaces::testing::workspace_id;
use crate::state::app::AppState;
use crate::state::layout::Layout;
use crate::state::prefs::Prefs;
use crate::ui::main_window::MainWindow;
use crate::ui::{open_in, projects};

pub(super) fn scenes() -> Vec<Scene> {
    let scene = |name, build| Scene {
        name,
        sizes: &SIZES,
        chromes: Chromes::Both,
        build,
    };
    vec![
        scene("projects-github-dialog", github_dialog),
        scene("projects-github-cloning", github_cloning),
        scene("projects-quick-start", quick_start),
        scene("projects-quick-start-owners", quick_start_owners),
        scene("projects-quick-start-loading", quick_start_loading),
        scene("projects-github-offline", github_offline),
        scene("projects-quick-start-offline", quick_start_offline),
        scene("open-in-targets", open_in_targets),
        scene("open-in-menu", open_in_menu),
        scene("footer-setup-popover", footer_setup_popover),
    ]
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
    let dir = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../../../target/ui-snapshots/fixtures/open-in");
    if std::fs::create_dir_all(&dir).is_ok() {
        for (name, svg) in ICONS {
            let path = dir.join(format!("{name}.svg"));
            if std::fs::read_to_string(&path).ok().as_deref() != Some(svg) {
                let _written = std::fs::write(&path, svg);
            }
        }
    }
    dir
}

/// The crowded window with phase 15's state, its Open in targets found.
fn window_with_targets(
    chrome: Chrome,
    window: &mut Window,
    cx: &mut App,
) -> (Entity<AppState>, Entity<MainWindow>) {
    let app = cx.new(|_| crowded());
    let layout = cx.new(|_| Layout::in_memory());
    Prefs::offline(&app, cx);
    let shown = Prefs::get(cx).map(|prefs| (prefs.open_in.clone(), prefs.setup.clone()));
    if let Some((open_in, setup)) = shown {
        let found = targets(&icons())
            .into_iter()
            .map(|mut target| {
                target.icon = target.icon.map(|icon| icon.with_extension("svg"));
                target
            })
            .collect();
        open_in.update(cx, |open_in, cx| {
            open_in.receive(
                OpenTargets {
                    targets: found,
                    primary: Some("code.desktop".to_owned()),
                },
                cx,
            );
        });
        setup.update(cx, |setup, cx| setup.receive(report(), cx));
    }
    let main = cx.new(|cx| MainWindow::new(app.clone(), layout, chrome, window, cx));
    (app, main)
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

/// The split button's menu open: five targets with their icons and keys 1
/// to 5, then Copy path and Refresh.
fn open_in_menu(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    let (app, main) = window_with_targets(chrome, window, cx);
    window.defer(cx, move |window, cx| {
        if let Some(state) = Prefs::get(cx).map(|prefs| prefs.open_in.clone()) {
            open_in::show_menu(&app, &state, workspace_id(SELECTED), window, cx);
        }
    });
    main.into()
}

/// The footer's health popover with the setup rollup: GitHub signed out,
/// the keyring's warning, and Open Diagnostics.
fn footer_setup_popover(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    let (_, main) = window_with_targets(chrome, window, cx);
    health_open(main, cx)
}

/// 120 repositories, newest first, a Location chosen.
fn github_dialog(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    let (app, main) = window_with_targets(chrome, window, cx);
    window.defer(cx, move |window, cx| {
        let dialog = projects::show_github(&app, window, cx);
        dialog.update(cx, |dialog, cx| {
            dialog.as_online(cx);
            dialog.receive(repositories(), cx);
            dialog.set_location(PathBuf::from("/home/you/code"), cx);
        });
    });
    main.into()
}

/// No daemon to ask `gh`: the list says so instead of loading for ever.
fn github_offline(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    let (app, main) = window_with_targets(chrome, window, cx);
    window.defer(cx, move |window, cx| {
        projects::show_github(&app, window, cx);
    });
    main.into()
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

/// The dialog cloning its third row: the command, then git's progress,
/// whose 12% the 45% replaced.
fn github_cloning(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    let (app, main) = window_with_targets(chrome, window, cx);
    window.defer(cx, move |window, cx| {
        let dialog = projects::show_github(&app, window, cx);
        dialog.update(cx, |dialog, cx| {
            dialog.as_online(cx);
            dialog.receive(repositories(), cx);
            dialog.set_location(PathBuf::from("/home/you/code"), cx);
            dialog.show_cloning(2, clone_log(), cx);
        });
    });
    main.into()
}

/// A clone's log so far, as the daemon sends it.
fn clone_log() -> Vec<CloneLine> {
    let line = |text: &str, open, problem| CloneLine {
        text: text.to_owned(),
        open,
        problem,
    };
    vec![
        line(
            "gh repo clone ensemblr-hq/website /home/you/code/website -- --progress",
            false,
            false,
        ),
        line("Cloning into '/home/you/code/website'...", false, false),
        line("remote: Enumerating objects: 4211, done.", false, false),
        line(
            "remote: Counting objects: 100% (4211/4211), done.",
            false,
            false,
        ),
        line("Receiving objects:  12% (506/4211)", true, false),
        line(
            "Receiving objects:  45% (1895/4211), 12.40 MiB | 8.10 MiB/s",
            true,
            false,
        ),
    ]
}

/// 120 repositories: some private, some with no description.
fn repositories() -> Vec<GhRepo> {
    let names = [
        "ensemblr",
        "concierge",
        "website",
        "infra",
        "mobile-app",
        "design-system",
        "docs",
        "billing-service",
        "data-pipeline",
        "playground",
        "dotfiles",
        "nixfiles",
    ];
    let describe = [
        Some("The desktop app for running coding agents side by side"),
        Some("Claude for work outside code repositories"),
        None,
        Some("Terraform for the production cluster"),
        Some("iOS and Android client"),
        None,
    ];
    (0..120_usize)
        .map(|n| {
            let owner = ["you", "ensemblr-hq", "ledgerline"][n % 3];
            let name = names[n % names.len()];
            let suffix = if n < names.len() {
                String::new()
            } else {
                format!("-{}", n / names.len())
            };
            GhRepo {
                name_with_owner: format!("{owner}/{name}{suffix}"),
                description: describe[n % describe.len()].map(str::to_owned),
                private: n % 4 != 1,
                updated_at: Some(updated(n)),
            }
        })
        .collect()
}

/// `n` days before the frozen clock's 2026-10-14, as GitHub writes it.
fn updated(n: usize) -> String {
    let (month, day) = if n < 13 {
        (10, 13 - n)
    } else {
        (9 - (n - 13) / 30, 30 - (n - 13) % 30)
    };
    format!("2026-{month:02}-{day:02}T09:00:00Z")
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
                dialog.receive(projects::testing_owners(), cx);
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

/// Part B's scenes alone, as `render_the_ensemblr_app` renders every one:
/// the palette, the reference, Open in, the dialogs and the popover, for a
/// quicker look while working on them.
#[test]
#[ignore = "renders on the GPU into target/ui-snapshots; run by hand"]
fn render_part_b_scenes() {
    use ensemblr_ui::snapshots::{Shot, shoot};
    use ensemblr_ui::theme::Look;
    use gpui::{px, size};
    use gpui_component::ThemeMode;

    let dir =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../../target/ui-snapshots/ensemblr");
    let scenes = [
        scenes(),
        super::palette::scenes(),
        super::shortcuts::scenes(),
    ];
    for scene in scenes.into_iter().flatten() {
        for &(size_name, width, height) in scene.sizes {
            for (mode_name, mode) in [("light", ThemeMode::Light), ("dark", ThemeMode::Dark)] {
                for (chrome_name, chrome) in scene.chromes.each() {
                    let name = format!("{}-{size_name}-{mode_name}-{chrome_name}", scene.name);
                    let shot = Shot {
                        name: &name,
                        size: size(px(width), px(height)),
                        mode,
                        chrome,
                    };
                    shoot(&dir, &shot, Look::Ensemblr, |window, cx| {
                        super::keys_follow(chrome, cx);
                        let view = (scene.build)(chrome, window, cx);
                        cx.new(|_| super::Shown(view))
                    });
                }
            }
        }
    }
}
