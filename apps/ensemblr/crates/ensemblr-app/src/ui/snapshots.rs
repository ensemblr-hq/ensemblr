//! `just ui-snapshots` for Ensemblr (phase 7 §4; ADR 0116): every scene at
//! every size in `ensemblr_ui::snapshots::SIZES`, light and dark, in both
//! chromes, through `ensemblr_ui::snapshots::shoot_with`, into
//! `target/ui-snapshots/ensemblr/` (phase 7, Builder A runs it; each part
//! lists its scenes in its own file beside this one).

mod agent;
mod appearance;
mod automations;
mod board;
pub(crate) mod chat;
mod control;
mod dictation;
mod environments;
mod fix_scenes;
pub(crate) mod fixtures;
mod fleet_scenes;
mod fleet_share;
mod forge_scenes;
mod guide_environments;
mod guide_integrations;
mod guide_missing;
mod guide_orchestration;
mod guide_review;
mod guide_sessions;
mod guide_start;
mod integrations_secrets;
mod integrations_trackers;
pub(crate) mod issue_links;
pub(crate) mod issues_view;
mod kaneo;
mod linear_script;
mod memory;
mod move_scenes;
mod newer_version;
mod notifications;
mod onboarding;
mod open_in;
mod palette;
mod questions;
mod repo_settings;
mod repository_removal;
mod review;
mod settings;
mod settings_scrolled;
mod settings_sections;
mod setup_errors;
mod shell;
mod shortcuts;
mod sidebar;
mod star_invite;
mod states_sheet;
mod surface;
mod surfaces;
mod terminals;
mod tooltips;
mod tray;
mod updates;
mod worktrees;

use std::path::Path;

use ensemblr_ui::snapshots::{Shot, runner, shoot_with};
use ensemblr_ui::theme::Look;
use ensemblr_ui::title_bar::Chrome;
use gpui::{
    AnyView, App, AppContext as _, Context, IntoElement, Render, Window, WindowControls, px, size,
};
use gpui_component::ThemeMode;

/// Which chromes a scene is rendered in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Chromes {
    /// Linux's and the Mac's.
    Both,
    /// Linux's only: the title-band menu, which macOS doesn't have.
    Linux,
}

/// One scene: a view in a state.
pub(super) struct Scene {
    /// Its name, the start of each file's.
    pub(super) name: &'static str,
    /// The sizes it is rendered at: `ensemblr_ui::snapshots::SIZES`, or
    /// one fixed size, as the tray menu's.
    pub(super) sizes: &'static [(&'static str, f32, f32)],
    /// The chromes it is rendered in.
    pub(super) chromes: Chromes,
    /// Builds its view, in `chrome`, from fixtures alone: no runtime, no
    /// client, the clock frozen.
    pub(super) build: fn(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView,
}

/// The sizes where the ledger's opened tool line is on screen: at the
/// smallest the answer below it fills the timeline, and the line sits above
/// the view, out of the scroller's reach.
const LEDGER_SHOWN: [(&str, f32, f32); 4] = {
    use ensemblr_ui::snapshots::SIZES;
    [SIZES[1], SIZES[2], SIZES[3], SIZES[4]]
};

/// Returns the scene `name` that `build` builds, at every size in both
/// chromes.
fn scene(name: &'static str, build: fn(Chrome, &mut Window, &mut App) -> AnyView) -> Scene {
    Scene {
        name,
        sizes: &ensemblr_ui::snapshots::SIZES,
        chromes: Chromes::Both,
        build,
    }
}

/// Every scene, the surfaces' with what a person does to open each.
fn all() -> Vec<surface::Surface> {
    scenes()
        .into_iter()
        .map(surface::Surface::from)
        .chain(automations::surfaces())
        .chain(kaneo::surfaces())
        .chain(issue_links::surfaces())
        .chain(memory::surfaces())
        .chain(sidebar::menu_surfaces())
        .chain(fleet_scenes::surfaces())
        .chain(fleet_share::surfaces())
        .chain(surfaces::scenes())
        .chain(review::panel_widths::surfaces())
        .chain(settings_scrolled::surfaces())
        .chain(fix_scenes::surfaces())
        .chain(settings_sections::surfaces())
        .chain(linear_script::surfaces())
        .chain(updates::surfaces())
        .chain(tooltips::surfaces())
        .chain(newer_version::surfaces())
        .chain(agent::surfaces())
        .chain(chat::code::surfaces())
        .chain(chat::move_command::surfaces())
        .chain(chat::activity_rows::surfaces())
        .chain(dictation::surfaces())
        .chain(guide_orchestration::surfaces())
        .chain(guide_review::surfaces())
        .chain(guide_start::surfaces())
        .chain(guide_sessions::surfaces())
        .chain(guide_environments::surfaces())
        .chain(guide_integrations::surfaces())
        .chain(guide_missing::surfaces())
        .chain(review::guide_menus::surfaces())
        .collect()
}

#[test]
fn every_shot_has_a_file_of_its_own() {
    // Builds every scene's list, which also finds each scene a surface
    // opens over by its name.
    let mut seen = std::collections::BTreeSet::new();
    for scene in all() {
        for (size_name, ..) in scene.sizes {
            let file = format!("{}-{size_name}", scene.name);
            assert!(seen.insert(file.clone()), "two scenes write {file}-*.png");
        }
    }
}

/// Returns every part's scenes. Phase 15's are C's settings, onboarding and
/// appearance, A's `repo_settings`, and B's palette, shortcuts and
/// `open_in`.
fn scenes() -> Vec<Scene> {
    [
        shell::scenes(),
        sidebar::scenes(),
        notifications::scenes(),
        board::scenes(),
        tray::scenes(),
        terminals::scenes(),
        review::scenes(),
        settings::scenes(),
        repo_settings::scenes(),
        onboarding::scenes(),
        fix_scenes::scenes(),
        forge_scenes::scenes(),
        setup_errors::scenes(),
        newer_version::scenes(),
        appearance::scenes(),
        palette::scenes(),
        shortcuts::scenes(),
        open_in::scenes(),
        chat::scenes(),
        agent::scenes(),
        control::scenes(),
        star_invite::scenes(),
        updates::scenes(),
        issues_view::scenes(),
        integrations_secrets::scenes(),
        integrations_trackers::scenes(),
        questions::scenes(),
        dictation::scenes(),
        worktrees::scenes(),
        states_sheet::scenes(),
        environments::scenes(),
        move_scenes::scenes(),
        fleet_scenes::scenes(),
        repository_removal::scenes(),
    ]
    .into_iter()
    .flatten()
    .collect()
}

impl Chromes {
    /// Each chrome, by the name its files end in. Linux draws every control
    /// its desktop could offer; the Mac draws placeholders where AppKit
    /// puts the lights.
    fn each(self) -> Vec<(&'static str, Chrome)> {
        let linux = Chrome::Linux {
            controls: WindowControls {
                fullscreen: true,
                maximize: true,
                minimize: true,
                window_menu: true,
            },
            decorated: true,
        };
        let mac = Chrome::Mac {
            full_screen: false,
            placeholders: true,
        };
        match self {
            Self::Both => vec![("linux", linux), ("mac", mac)],
            Self::Linux => vec![("linux", linux)],
        }
    }
}

/// The view a scene built, as the window's root: `shoot_with` notifies it
/// after the theme changes.
struct Shown(AnyView);

impl Render for Shown {
    fn render(&mut self, _: &mut Window, _: &mut Context<'_, Self>) -> impl IntoElement {
        self.0.clone()
    }
}

/// Every scene at each of its sizes, light and dark, in its chromes, into
/// `target/ui-snapshots/ensemblr/`, each rendered twice and the two the
/// same; then how many files changed since the last run.
/// `ENSEMBLR_SCENES=settings-,palette-` renders only the scenes whose
/// names start with one of its comma-separated prefixes.
/// `ENSEMBLR_PACK=core` renders only the design council's core pack (1440x900
/// on the Mac, light and dark), `ENSEMBLR_PACK=full` adds its full-pack shots
/// (the minimum, 2560x1440 and 1440x900 on Linux, in dark).
/// `ENSEMBLR_PACK=review` renders the sizes a change is checked at: the
/// minimum, 1440x900 and 2560x1440 on the Mac, light and dark;
/// `ENSEMBLR_PACK=language` the minimum and 1440x900 on the Mac, light, for
/// a language's layout pass. `UI_SNAPSHOTS_LANGUAGE` renders the run in one
/// language, into `target/ui-snapshots/ensemblr-<code>/` (ADR 0212).
/// `ensemblr_ui::snapshots::runner` adds rendering once, shards and a list
/// of the shots that failed.
pub(crate) fn run() {
    if runner::fan_out() {
        return;
    }
    let folder = runner::language().map_or_else(
        || "ensemblr".to_owned(),
        |language| format!("ensemblr-{}", language.code()),
    );
    let dir = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../../../target/ui-snapshots")
        .join(folder);
    let only = std::env::var("ENSEMBLR_SCENES").unwrap_or_default();
    let wanted = |name: &str| only.is_empty() || only.split(',').any(|p| name.starts_with(p));
    let pack = std::env::var("ENSEMBLR_PACK").unwrap_or_default();
    // The runner keeps the files and hashes for its summary.
    for scene in all().into_iter().filter(|scene| wanted(scene.name)) {
        render_scene(&dir, &scene, &pack);
    }
    runner::finish();
}

/// `scene`'s shots in `pack`, into `dir`.
fn render_scene(dir: &Path, scene: &surface::Surface, pack: &str) {
    for &(size_name, width, height) in scene.sizes {
        for (mode_name, mode) in [("light", ThemeMode::Light), ("dark", ThemeMode::Dark)] {
            for (chrome_name, chrome) in scene.chromes.each() {
                if !in_pack(pack, size_name, mode_name, chrome_name) {
                    continue;
                }
                let name = format!("{}-{size_name}-{mode_name}-{chrome_name}", scene.name);
                let shot = Shot {
                    name: &name,
                    size: size(px(width), px(height)),
                    mode,
                    chrome,
                };
                let (build, act) = (scene.build, scene.act);
                let _hash = shoot_with(
                    dir,
                    &shot,
                    Look::Ensemblr,
                    |window, cx| {
                        ensemblr_ui::probe::clear();
                        keys_follow(chrome, cx);
                        dictation::install(cx);
                        let view = build(chrome, window, cx);
                        cx.new(|_| Shown(view))
                    },
                    |cx, window| {
                        if let Some(act) = act {
                            act(&mut surface::Driver::new(&name, cx, window));
                        }
                    },
                );
            }
        }
    }
}

/// Whether a shot belongs to `pack`: everything when it is empty, else the
/// design council's core or full pack.
fn in_pack(pack: &str, size: &str, mode: &str, chrome: &str) -> bool {
    let core = size == "1440x900" && chrome == "mac";
    let full = mode == "dark"
        && matches!(
            (size, chrome),
            ("min" | "2560x1440", "mac") | ("1440x900", "linux")
        );
    let review = chrome == "mac" && matches!(size, "min" | "1440x900" | "2560x1440");
    let language = chrome == "mac" && mode == "light" && matches!(size, "min" | "1440x900");
    match pack {
        "core" => core,
        "full" => core || full,
        "review" => review,
        "language" => language,
        _ => true,
    }
}

#[test]
fn the_full_pack_holds_the_core_pack_and_the_dark_extremes() {
    assert!(in_pack("", "min", "light", "linux"));
    assert!(in_pack("core", "1440x900", "light", "mac"));
    assert!(!in_pack("core", "1440x900", "dark", "linux"));
    assert!(in_pack("full", "1440x900", "dark", "linux"));
    assert!(in_pack("full", "2560x1440", "dark", "mac"));
    assert!(!in_pack("full", "2560x1440", "light", "mac"));
    assert!(!in_pack("full", "1920x1080", "dark", "mac"));
    assert!(in_pack("review", "min", "light", "mac"));
    assert!(!in_pack("review", "1280x800", "dark", "mac"));
    assert!(!in_pack("review", "2560x1440", "dark", "linux"));
}

#[test]
#[ignore = "renders on the GPU into target/ui-snapshots; run with just ui-snapshots"]
fn render_the_ensemblr_app() {
    run();
}

/// Keycaps and chords follow `chrome`, as they follow the platform in a
/// real window. Every renderer calls it before it builds its scene.
pub(super) fn keys_follow(chrome: Chrome, cx: &mut App) {
    let mac = matches!(chrome, Chrome::Mac { .. });
    cx.set_global(ensemblr_ui::keys::KeyStyle { mac });
    crate::strings::commands::name_keys_for_mac(mac);
}
