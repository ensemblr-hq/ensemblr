//! Ensemblr's tray icon (phase 7 §2.8): its glyph, the brand's symbolic e
//! (ADR 0137), blue while a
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

/// The longest Workspace name the menu shows whole: a native menu grows to
/// its widest item, so a longer one ends in an ellipsis.
const NAME_CHARS: usize = 32;

/// The brand's glyph (ADR 0137, 0213), one alpha byte per pixel, at each
/// side it is drawn for: a solid open e at 16, two lines at 24, 32 and 48.
/// Each keeps its own clear border, and none has a partial pixel.
const TIERS: [(u32, &[u8]); 4] = [
    (16, include_bytes!("../../assets/brand/tray-16.a8")),
    (24, include_bytes!("../../assets/brand/tray-24.a8")),
    (32, include_bytes!("../../assets/brand/tray-32.a8")),
    (48, include_bytes!("../../assets/brand/tray-48.a8")),
];

/// What the icon is: the panel knows it by the app id.
fn spec() -> TraySpec {
    TraySpec {
        id: APP_ID,
        title: strings::tray::APP_NAME.to_owned(),
        glyph,
        attention_rgb: ensemblr_ui::theme::ATTENTION_TRAY_RGB,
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
    ensemblr_ui::parts::ellipsized(name, NAME_CHARS)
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
    let key = (
        app.store().revision(),
        app.connection(),
        window_open,
        ensemblr_lang::current(),
    );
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
/// every side: the drawing whose side is nearest the room inside the
/// margin, among those that fit, centred and never scaled, so its pixels
/// stay whole. The macOS menu bar gets the two-line 32, a 16 px panel the
/// solid e. Below 16 the 16 is sampled down.
fn glyph(size: u32, margin: f64) -> Vec<u8> {
    let inner = f64::from(size) * (1. - 2. * margin);
    let nearest = TIERS
        .iter()
        .filter(|(width, _)| *width <= size)
        .min_by(|(a, _), (b, _)| {
            (f64::from(*a) - inner)
                .abs()
                .total_cmp(&(f64::from(*b) - inner).abs())
                .then(b.cmp(a))
        });
    let Some(&(width, alpha)) = nearest else {
        return sampled(size);
    };
    let offset = (size - width) / 2;
    let at = |x: u32, y: u32| -> u8 {
        match (x.checked_sub(offset), y.checked_sub(offset)) {
            (Some(x), Some(y)) if x < width && y < width => {
                alpha.get((y * width + x) as usize).copied().unwrap_or(0)
            }
            _ => 0,
        }
    };
    (0..size * size)
        .map(|pixel| at(pixel % size, pixel / size))
        .collect()
}

/// The smallest drawing sampled down to `size`, nearest pixel.
fn sampled(size: u32) -> Vec<u8> {
    let (width, alpha) = TIERS[0];
    (0..size * size)
        .map(|pixel| {
            let (x, y) = (pixel % size * width / size, pixel / size * width / size);
            alpha.get((y * width + x) as usize).copied().unwrap_or(0)
        })
        .collect()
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
    fn each_hand_drawn_glyph_is_a_square_of_whole_pixels() {
        for (side, alpha) in TIERS {
            assert_eq!(alpha.len(), (side * side) as usize, "{side} px");
            assert!(alpha.iter().all(|&pixel| pixel == 0 || pixel == u8::MAX));
            assert!(alpha.contains(&u8::MAX), "{side} px draws something");
        }
    }

    #[test]
    fn each_hand_drawn_glyph_keeps_a_sixteenth_of_its_side_clear() {
        for (side, alpha) in TIERS {
            let clear = side.div_ceil(16);
            let inside = |at: u32| (clear..side - clear).contains(&at);
            for pixel in 0..side * side {
                let (x, y) = (pixel % side, pixel / side);
                if !(inside(x) && inside(y)) {
                    assert_eq!(alpha[pixel as usize], 0, "{side} px at {x}, {y}");
                }
            }
        }
    }

    #[test]
    fn the_menu_bar_draws_the_two_line_32_unscaled() {
        // macOS asks for 44 px with 3/22 clear: 32 inside.
        let alpha = glyph(44, 3. / 22.);
        let (_, drawn) = TIERS[2];
        for y in 0..44_u32 {
            for x in 0..44_u32 {
                let inside = (6..38).contains(&x) && (6..38).contains(&y);
                let want = if inside {
                    drawn[((y - 6) * 32 + x - 6) as usize]
                } else {
                    0
                };
                assert_eq!(alpha[(y * 44 + x) as usize], want, "at {x}, {y}");
            }
        }
    }

    #[test]
    fn every_panel_size_draws_a_hand_drawn_glyph_whole_and_inside_its_margin() {
        for size in [16_u32, 22, 24, 32, 48, 64] {
            let alpha = glyph(size, 1. / 16.);
            assert_eq!(alpha.len(), (size * size) as usize);
            assert!(alpha.iter().all(|&pixel| pixel == 0 || pixel == u8::MAX));
            let edge = |x: u32, y: u32| x == 0 || y == 0 || x == size - 1 || y == size - 1;
            assert!(
                (0..size * size)
                    .filter(|&pixel| edge(pixel % size, pixel / size))
                    .all(|pixel| alpha[pixel as usize] == 0),
                "{size} px keeps its edge clear"
            );
            assert!(alpha.contains(&u8::MAX), "{size} px draws the e");
        }
        // The sizes the guide draws are used as drawn.
        assert_eq!(glyph(16, 1. / 16.), TIERS[0].1);
        assert_eq!(glyph(48, 1. / 16.), TIERS[3].1);
    }

    #[test]
    fn below_the_smallest_drawing_the_glyph_is_sampled_down() {
        let alpha = glyph(8, 0.);
        assert_eq!(alpha.len(), 64);
        assert!(alpha.contains(&u8::MAX));
    }
}
