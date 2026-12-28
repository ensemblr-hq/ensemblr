//! Scenes the guides picture for the start list: the empty states, the
//! sidebar's and History's menus and confirmations, the Base branch picker
//! and the narrow Board's menus.

mod board;
mod dialogs;
mod shell;
mod sidebar;

use ensemblr_ui::snapshots::SIZES;

use super::Chromes;
use super::surface::{Act, Build, Surface};

/// The one size the guides picture a scene at.
const WIDE: &[(&str, f32, f32)] = &[SIZES[2]];

/// Returns the guide scene `name`, which `build` makes and `act` then
/// drives, at the guides' one size in Linux's chrome and the Mac's.
fn guide(name: &'static str, build: Build, act: Option<Act>) -> Surface {
    Surface {
        name,
        sizes: WIDE,
        chromes: Chromes::Both,
        build,
        act,
    }
}

/// Returns the guide scenes of the start list.
pub(super) fn surfaces() -> Vec<Surface> {
    [
        shell::surfaces(),
        sidebar::surfaces(),
        dialogs::surfaces(),
        board::surfaces(),
    ]
    .into_iter()
    .flatten()
    .collect()
}
