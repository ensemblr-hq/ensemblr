//! `just ui-snapshots` for Ensemblr (phase 7 §4; ADR 0116): every scene at
//! every size in `ensemblr_ui::snapshots::SIZES`, light and dark, in both
//! chromes, through `ensemblr_ui::snapshots::shoot`, into
//! `target/ui-snapshots/ensemblr/` (phase 7, Builder A runs it; each part
//! lists its scenes in its own file beside this one).

mod agent;
mod appearance;
mod board;
pub(crate) mod chat;
mod control;
mod cutover;
pub(crate) mod fixtures;
mod integrations_linear;
mod integrations_secrets;
mod integrations_trackers;
mod onboarding;
mod open_in;
mod palette;
mod questions;
mod repo_settings;
mod review;
mod settings;
mod shell;
mod shortcuts;
mod sidebar;
mod sync;
mod terminals;
mod tooltips;
mod tray;

use std::path::Path;

use ensemblr_ui::snapshots::{Shot, read_manifest, shoot};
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

/// Every part's scenes.
fn scenes() -> Vec<Scene> {
    [
        shell::scenes(),
        sidebar::scenes(),
        board::scenes(),
        tray::scenes(),
        terminals::scenes(),
        review::scenes(),
        // Phase 15's: C's settings, onboarding and appearance, A's
        // repo_settings, B's palette, shortcuts and open_in.
        settings::scenes(),
        repo_settings::scenes(),
        onboarding::scenes(),
        appearance::scenes(),
        palette::scenes(),
        shortcuts::scenes(),
        open_in::scenes(),
        chat::scenes(),
        agent::scenes(),
        control::scenes(),
        cutover::scenes(),
        integrations_linear::scenes(),
        integrations_secrets::scenes(),
        integrations_trackers::scenes(),
        sync::scenes(),
        questions::scenes(),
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

/// The view a scene built, as the window's root: `shoot` notifies it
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
/// A scene a pointer acts in: renders its files into the directory and
/// answers each one's name and hash.
type ActedScene = fn(&Path) -> Vec<(String, String)>;

pub(crate) fn run() {
    let dir =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../../target/ui-snapshots/ensemblr");
    let before = read_manifest(&dir);
    let only = std::env::var("ENSEMBLR_SCENES").unwrap_or_default();
    let wanted = |name: &str| only.is_empty() || only.split(',').any(|p| name.starts_with(p));
    let (mut taken, mut changed) = (0_usize, 0_usize);
    for scene in scenes().into_iter().filter(|scene| wanted(scene.name)) {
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
                    let hash = shoot(&dir, &shot, Look::Ensemblr, |window, cx| {
                        let view = (scene.build)(chrome, window, cx);
                        cx.new(|_| Shown(view))
                    });
                    taken += 1;
                    if before.get(&format!("{name}.png")) != Some(&hash) {
                        changed += 1;
                    }
                }
            }
        }
    }
    // The scenes a pointer acts in render apart from the table.
    let acted: [(&str, ActedScene); 2] = [
        (tooltips::NAME, tooltips::render),
        (chat::code::NAME, chat::code::render),
    ];
    for (_, render) in acted.into_iter().filter(|(name, _)| wanted(name)) {
        let files = render(&dir);
        taken += files.len();
        changed += files
            .iter()
            .filter(|(file, hash)| before.get(file) != Some(hash))
            .count();
    }
    println!(
        "{taken} snapshots in {}; {changed} changed since the last run",
        dir.display()
    );
}

#[test]
#[ignore = "renders on the GPU into target/ui-snapshots; run with just ui-snapshots"]
fn render_the_ensemblr_app() {
    run();
}
