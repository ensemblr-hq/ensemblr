//! The states sheet (climb 3): every control type in every state, as
//! `ensemblr_ui::snapshots::states_sheet` draws it for both apps.

use ensemblr_ui::snapshots::SIZES;
use ensemblr_ui::snapshots::states_sheet::StatesSheet;
use ensemblr_ui::title_bar::Chrome;
use gpui::{AnyView, App, AppContext as _, Window};

use super::{Chromes, Scene};

pub(super) fn scenes() -> Vec<Scene> {
    vec![Scene {
        name: "states-sheet",
        sizes: &SIZES,
        // It draws no title band, so one chrome shows it all.
        chromes: Chromes::Linux,
        build: sheet,
    }]
}

fn sheet(_: Chrome, _: &mut Window, cx: &mut App) -> AnyView {
    cx.new(|_| StatesSheet).into()
}
