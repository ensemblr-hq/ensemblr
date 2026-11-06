//! Ensemblr's tray icon (phase 7 §2.8): its glyph, the wordmark's
//! dot-matrix E (ADR 0128), blue while a
//! Workspace needs the user (ADR 0119: blue only for needs you), and the
//! menu `model::tray` lays out, in the commands' own words.

use ensemblr_desktop::tray::{TrayEvent, TrayItem, TraySpec, TrayState};
use gpui::App;
use tokio::sync::watch;

use super::window::APP_ID;
use super::{Ensemblr, quit, show_main};
use crate::command::{self, CommandId, Ctx};
use crate::model::tray::{self as tray_model, Entry, Shown, Tray};
use crate::model::workspaces::Store;
use crate::runtime::Io;
use crate::strings;
use crate::ui::wordmark;

/// The glyph's colour while a Workspace needs the user: the needs-you blue
/// that reads on light and dark panels alike.
const ATTENTION_RGB: [u8; 3] = [0x46, 0x93, 0xf1];

/// The longest Workspace name the menu shows whole: a native menu grows to
/// its widest item, so a longer one ends in an ellipsis.
const NAME_CHARS: usize = 32;

/// How round a cell of the glyph is, as a share of its side.
const CELL_ROUND: f64 = 0.2;

/// What the icon is: the panel knows it by the app id.
fn spec() -> TraySpec {
    TraySpec {
        id: APP_ID,
        title: strings::tray::APP_NAME.to_owned(),
        glyph,
        attention_rgb: ATTENTION_RGB,
    }
}

/// What the tray shows for `tray`: each entry's label, a Workspace by its
/// name, and whether `live` says it can run now. A Workspace's item is
/// always live: the tray opens the window before it shows one.
pub(crate) fn state(
    tray: &Tray,
    generation: u16,
    store: &Store,
    live: impl Fn(CommandId) -> bool,
) -> TrayState {
    let menu = (0_u16..)
        .zip(&tray.entries)
        .map(|(index, entry)| (Shown::id(generation, index), entry))
        .map(|(id, entry)| match *entry {
            Entry::Separator => TrayItem::Separator,
            Entry::Command(CommandId::OpenWorkspaceById(workspace)) => TrayItem::Action {
                id,
                label: store
                    .workspace(workspace)
                    .map_or_else(String::new, |workspace| short(workspace.name.as_str())),
                enabled: true,
            },
            Entry::Command(command) => TrayItem::Action {
                id,
                label: strings::commands::label(command).to_owned(),
                enabled: live(command),
            },
        })
        .collect();
    TrayState {
        menu,
        attention: tray.waiting > 0,
        tooltip: strings::tray::waiting(tray.waiting),
    }
}

/// `name`, cut to [`NAME_CHARS`] with an ellipsis when it is longer.
fn short(name: &str) -> String {
    if name.chars().count() <= NAME_CHARS {
        return name.to_owned();
    }
    let mut short: String = name.chars().take(NAME_CHARS - 1).collect();
    short.push('\u{2026}');
    short
}

/// Puts up the tray and follows what it reports.
pub(super) fn start(io: &Io, cx: &mut App) {
    let (state, shown) = watch::channel(TrayState::default());
    let (mut events, icon) = ensemblr_desktop::tray::start(spec(), shown, cx);
    io.handle().spawn(icon);
    cx.global_mut::<Ensemblr>().tray_state = Some(state);
    refresh(cx);
    cx.spawn(async move |cx| {
        while let Some(event) = events.recv().await {
            cx.update(|cx| on_tray(event, cx));
        }
    })
    .detach();
}

/// Does what the tray asked for.
fn on_tray(event: TrayEvent, cx: &mut App) {
    match event {
        TrayEvent::Shown => cx.global_mut::<Ensemblr>().tray_shown = Some(true),
        TrayEvent::Unavailable(reason) => {
            tracing::warn!(%reason, "no tray: closing the window quits the app");
            cx.global_mut::<Ensemblr>().tray_shown = Some(false);
        }
        TrayEvent::Activated => {
            show_main(cx);
        }
        TrayEvent::Picked(index) => {
            let picked = cx.global::<Ensemblr>().tray.picked(index);
            if let Some(Entry::Command(id)) = picked {
                run_command(id, cx);
            }
        }
    }
}

/// Runs `id` from outside a window: the tray's items.
fn run_command(id: CommandId, cx: &mut App) {
    match id {
        CommandId::ShowMainWindow => {
            show_main(cx);
        }
        CommandId::Quit => quit::quit(cx),
        CommandId::StopAllAndQuit => quit::ask_to_stop_all(cx),
        id => cx.dispatch_action(command::action(id).as_ref()),
    }
}

/// Sends the tray what it shows now, when its summaries, the connection or
/// the window changed since it last did.
pub(super) fn refresh(cx: &mut App) {
    let ensemblr = cx.global::<Ensemblr>();
    let Some(sender) = ensemblr.tray_state.clone() else {
        return;
    };
    let app = ensemblr.app.read(cx);
    let window_open = ensemblr.main.is_some();
    let key = (app.store().revision(), app.connection(), window_open);
    if ensemblr.tray_key == Some(key) {
        return;
    }
    let tray = tray_model::tray(command::COMMANDS, app.store());
    let generation = cx.global_mut::<Ensemblr>().tray.show(&tray.entries);
    let ensemblr = cx.global::<Ensemblr>();
    let app = ensemblr.app.read(cx);
    let ctx = Ctx::of(app, ensemblr.layout.read(cx).saved(), window_open, cx);
    let next = state(&tray, generation, app.store(), |id| {
        command::availability(id, &ctx).is_live()
    });
    sender.send_if_modified(|now| {
        let changed = *now != next;
        if changed {
            *now = next;
        }
        changed
    });
    cx.global_mut::<Ensemblr>().tray_key = Some(key);
}

/// The glyph's coverage in a `size` square with `margin` of it clear on
/// every side: the wordmark's dot-matrix E (ADR 0128), its rounded cells
/// antialiased over one pixel.
fn glyph(size: u32, margin: f64) -> Vec<u8> {
    let full = f64::from(size);
    let inner = full * (1. - 2. * margin);
    let cells = e_cells();
    (0..size * size)
        .map(|pixel| {
            let x = (f64::from(pixel % size) + 0.5 - full * margin) / inner;
            let y = (f64::from(pixel / size) + 0.5 - full * margin) / inner;
            let distance = cells
                .iter()
                .map(|cell| cell_distance((x, y), *cell))
                .fold(f64::INFINITY, f64::min);
            coverage(distance * inner)
        })
        .collect()
}

/// The E's lit cells in the unit square, as (centre, half side): seven rows
/// tall, five columns wide and centred across.
fn e_cells() -> Vec<((f64, f64), f64)> {
    #[expect(clippy::cast_precision_loss, reason = "the matrix is seven rows tall")]
    let rows = wordmark::ROWS as f64;
    let fill = f64::from(wordmark::FILL);
    let pitch = 1. / (rows - 1. + fill);
    let half = pitch * fill / 2.;
    let left = (1. - (4. * pitch + pitch * fill)) / 2.;
    (0..wordmark::ROWS)
        .flat_map(|row| (0..5).map(move |column| (column, row)))
        .filter(|&(column, row)| wordmark::lit(wordmark::E, column, row))
        .map(|(column, row)| {
            #[expect(
                clippy::cast_precision_loss,
                reason = "a cell's column and row are under eight"
            )]
            let (column, row) = (column as f64, row as f64);
            ((left + column * pitch + half, row * pitch + half), half)
        })
        .collect()
}

/// How far `point` is outside the rounded square centred at `centre` with
/// sides `2 × half`.
fn cell_distance(point: (f64, f64), (centre, half): ((f64, f64), f64)) -> f64 {
    let round = half * 2. * CELL_ROUND;
    let qx = (point.0 - centre.0).abs() - (half - round);
    let qy = (point.1 - centre.1).abs() - (half - round);
    qx.max(0.).hypot(qy.max(0.)) + qx.max(qy).min(0.) - round
}

/// A pixel's alpha `pixels` outside the shape's edge (inside when
/// negative).
fn coverage(pixels: f64) -> u8 {
    let alpha = (0.5 - pixels).clamp(0., 1.) * 255.;
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "alpha is clamped to 0..=255"
    )]
    let alpha = alpha.round() as u8;
    alpha
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_long_name_ends_in_an_ellipsis_at_the_menus_width() {
        let long = "a-very-long-workspace-name-that-goes-on-and-on";

        assert_eq!(short("tray-icon"), "tray-icon");
        assert_eq!(short(&long[..NAME_CHARS]), &long[..NAME_CHARS]);
        assert_eq!(short(long), format!("{}\u{2026}", &long[..NAME_CHARS - 1]));
        assert_eq!(short(long).chars().count(), NAME_CHARS);
    }

    #[test]
    fn the_glyph_covers_its_nodes_and_leaves_its_corners_clear() {
        let alpha = glyph(64, 0.);
        let at = |x: f64, y: f64| {
            // Pixel indices of a point in the unit square.
            #[expect(
                clippy::cast_possible_truncation,
                clippy::cast_sign_loss,
                reason = "the test's points are inside the square"
            )]
            let (column, row) = ((x * 64.) as usize, (y * 64.) as usize);
            alpha[row * 64 + column]
        };

        assert_eq!(alpha.len(), 64 * 64);
        // The E's top-left and bottom-right cells, and the gap right of
        // its middle bar.
        let cells = e_cells();
        let first = cells.first().map(|cell| cell.0).unwrap();
        let last = cells.last().map(|cell| cell.0).unwrap();
        assert_eq!(at(first.0, first.1), u8::MAX);
        assert_eq!(at(last.0, last.1), u8::MAX);
        assert_eq!(at(last.0, 0.5), 0);
        assert_eq!(at(0.02, 0.02), 0);
        assert_eq!(at(0.97, 0.5), 0);
        assert!(
            alpha.iter().any(|&pixel| pixel > 0 && pixel < u8::MAX),
            "antialiased"
        );
    }
}
