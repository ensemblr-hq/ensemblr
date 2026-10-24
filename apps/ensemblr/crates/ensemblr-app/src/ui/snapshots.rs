//! `just ui-snapshots` for Ensemblr (phase 7 §4; ADR 0116): every scene at
//! every size in `ensemblr_ui::snapshots::SIZES`, light and dark, in both
//! chromes, through `ensemblr_ui::snapshots::shoot`, into
//! `target/ui-snapshots/ensemblr/` (phase 7, Builder A runs it; each part
//! lists its scenes in its own file beside this one).

mod board;
mod fixtures;
mod shell;
mod sidebar;
mod tray;

use ensemblr_ui::title_bar::Chrome;
use gpui::{AnyView, App, Window};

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
    ]
    .into_iter()
    .flatten()
    .collect()
}

#[test]
#[ignore = "renders on the GPU into target/ui-snapshots; run with just ui-snapshots"]
#[expect(clippy::unimplemented, reason = "phase 7 step 0: Builder A implements")]
fn render_the_ensemblr_app() {
    let _ = scenes();
    unimplemented!("phase 7, Builder A")
}
