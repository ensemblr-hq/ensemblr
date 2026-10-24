//! Ensemblr's tray icon (phase 7 §2.8): its glyph, the Ensemblr mark drawn
//! from a worktree's branching (the design language, §6 Q8), blue while a
//! Workspace needs the user (ADR 0119: blue only for needs you), and the
//! menu `model::tray` lays out, in the commands' own words.

use ensemblr_desktop::tray::{TrayEvent, TrayItem, TraySpec, TrayState};
use gpui::App;
use tokio::sync::watch;

use super::window::APP_ID;
use super::{Ensemblr, open_workspace, quit, show_main};
use crate::command::{self, CommandId, Ctx};
use crate::model::tray::{self as tray_model, Entry, Tray};
use crate::model::workspaces::Store;
use crate::runtime::Io;
use crate::strings;

/// The glyph's colour while a Workspace needs the user: the needs-you blue
/// that reads on light and dark panels alike.
const ATTENTION_RGB: [u8; 3] = [0x46, 0x93, 0xf1];

/// The nodes of the glyph, in a unit square: the trunk's two ends and the
/// branch's tip.
const ROOT: (f64, f64) = (0.30, 0.82);
const TOP: (f64, f64) = (0.30, 0.18);
const TIP: (f64, f64) = (0.72, 0.30);
/// The longest Workspace name the menu shows whole: a native menu grows to
/// its widest item, so a longer one ends in an ellipsis.
const NAME_CHARS: usize = 32;

/// Where the branch leaves the trunk.
const FORK: (f64, f64) = (0.30, 0.64);
/// A node's radius, and half a line's width.
const NODE: f64 = 0.13;
const HALF_LINE: f64 = 0.055;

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
pub(crate) fn state(tray: &Tray, store: &Store, live: impl Fn(CommandId) -> bool) -> TrayState {
    let menu = (0_u32..)
        .zip(&tray.entries)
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
            let picked = usize::try_from(index)
                .ok()
                .and_then(|index| cx.global::<Ensemblr>().tray.entries.get(index).copied());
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
        CommandId::OpenWorkspaceById(workspace) => open_workspace(workspace, cx),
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
    let ctx = Ctx::of(app, ensemblr.layout.read(cx).saved(), window_open);
    let tray = tray_model::tray(command::COMMANDS, app.store());
    let next = state(&tray, app.store(), |id| {
        command::availability(id, &ctx).is_live()
    });
    sender.send_if_modified(|now| {
        let changed = *now != next;
        if changed {
            *now = next;
        }
        changed
    });
    let ensemblr = cx.global_mut::<Ensemblr>();
    ensemblr.tray = tray;
    ensemblr.tray_key = Some(key);
}

/// The glyph's coverage in a `size` square with `margin` of it clear on
/// every side: a trunk with a node at each end and a branch leaving it for
/// a third node, antialiased over one pixel.
fn glyph(size: u32, margin: f64) -> Vec<u8> {
    let full = f64::from(size);
    let inner = full * (1. - 2. * margin);
    (0..size * size)
        .map(|pixel| {
            let x = (f64::from(pixel % size) + 0.5 - full * margin) / inner;
            let y = (f64::from(pixel / size) + 0.5 - full * margin) / inner;
            let distance = [
                circle((x, y), ROOT),
                circle((x, y), TOP),
                circle((x, y), TIP),
                segment((x, y), ROOT, TOP) - HALF_LINE,
                segment((x, y), FORK, TIP) - HALF_LINE,
            ]
            .into_iter()
            .fold(f64::INFINITY, f64::min);
            coverage(distance * inner)
        })
        .collect()
}

/// How far `point` is outside the node at `centre`.
fn circle(point: (f64, f64), centre: (f64, f64)) -> f64 {
    (point.0 - centre.0).hypot(point.1 - centre.1) - NODE
}

/// How far `point` is from the segment `from`–`to`.
fn segment(point: (f64, f64), from: (f64, f64), to: (f64, f64)) -> f64 {
    let (dx, dy) = (to.0 - from.0, to.1 - from.1);
    let along = (((point.0 - from.0) * dx + (point.1 - from.1) * dy) / dx.mul_add(dx, dy * dy))
        .clamp(0., 1.);
    (point.0 - along.mul_add(dx, from.0)).hypot(point.1 - along.mul_add(dy, from.1))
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
        assert_eq!(at(ROOT.0, ROOT.1), u8::MAX);
        assert_eq!(at(TIP.0, TIP.1), u8::MAX);
        assert_eq!(at(0.02, 0.02), 0);
        assert_eq!(at(0.97, 0.97), 0);
        assert!(
            alpha.iter().any(|&pixel| pixel > 0 && pixel < u8::MAX),
            "antialiased"
        );
    }
}
