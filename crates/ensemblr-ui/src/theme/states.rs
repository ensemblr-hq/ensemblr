//! The interaction fills gpui-component paints from theme keys, set in one
//! place from the app's own state fills.
//!
//! A menu's highlighted row, under the pointer or the keyboard, is painted
//! with `accent.background`; so are a list's hovered row and a ghost
//! button's hover. It takes the selected row's fill
//! ([`crate::state::Fill::Selected`]) laid on the menu's surface,
//! opaque, so arrowing through a menu reads like selecting in the sidebar.
//! Where that would leave a choice's secondary line under 4.5:1, the fill
//! eases off until it holds. In Ensemblr's look it is a neutral grey, as
//! its opaque fills are ([`crate::state::laid`]).

use serde_json::{Map, Value};

use crate::state::Fill;

/// The state a menu's highlighted row shows.
const MENU_HIGHLIGHT: Fill = Fill::Selected;

/// How much more of the selected fill a dark menu's highlight takes: the
/// same white step reads about two thirds as strong on the menu's raised
/// grey as on the sidebar's near black, so the keyboard's row would barely
/// show.
const DARK_MENU_BOOST: f32 = 1.6;

/// What the secondary text a highlighted row must keep: a little over
/// 4.5:1, so rounding never lands it under.
const FLOOR: f64 = 4.6;

/// Sets one theme's `colors`' state fills, neutral grey when `neutral`. A
/// `dark` theme starts the menu highlight stronger.
pub(super) fn paint(colors: &mut Map<String, Value>, dark: bool, neutral: bool) {
    let color = |key: &str| colors.get(key).and_then(Value::as_str).and_then(parse);
    let (Some(fill), Some(surface), Some(secondary)) = (
        color("sidebar.accent.background"),
        color("popover.background"),
        color("muted.foreground"),
    ) else {
        return;
    };
    let boost = if dark { DARK_MENU_BOOST } else { 1. };
    let mut strength = MENU_HIGHLIGHT.strength() * boost;
    let highlight = loop {
        let laid = over(fill, strength, surface);
        let laid = if neutral { grey(laid) } else { laid };
        if strength <= 1. || contrast(secondary, laid) >= FLOOR {
            break laid;
        }
        strength -= 0.1;
    };
    colors.insert("accent.background".into(), Value::String(hex(highlight)));
}

/// An opaque colour, `[r, g, b]` from 0 to 1.
type Rgb = [f64; 3];

/// `#rrggbb` or `#rrggbbaa`: its colour and its alpha.
fn parse(text: &str) -> Option<(Rgb, f64)> {
    let digits = text.strip_prefix('#')?;
    let byte = |at: usize| {
        digits
            .get(at..at + 2)
            .and_then(|pair| u8::from_str_radix(pair, 16).ok())
            .map(|value| f64::from(value) / 255.)
    };
    let alpha = if digits.len() == 8 { byte(6)? } else { 1. };
    Some(([byte(0)?, byte(2)?, byte(4)?], alpha))
}

/// `color` at `strength` times its alpha, laid on the opaque `base`.
fn over((color, alpha): (Rgb, f64), strength: f32, (base, _): (Rgb, f64)) -> Rgb {
    let a = (alpha * f64::from(strength)).min(1.);
    let mix = |base: f64, color: f64| base * (1. - a) + color * a;
    let ([br, bg, bb], [cr, cg, cb]) = (base, color);
    [mix(br, cr), mix(bg, cg), mix(bb, cb)]
}

/// `color`'s grey: no hue, the same HSL lightness, as
/// [`crate::state::laid`] draws Ensemblr's.
fn grey(color: Rgb) -> Rgb {
    let (max, min) = color
        .iter()
        .fold((0_f64, 1_f64), |(max, min), &c| (max.max(c), min.min(c)));
    [f64::midpoint(max, min); 3]
}

/// `color` as `#rrggbb`.
fn hex(color: Rgb) -> String {
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "0 to 255"
    )]
    let byte = |value: f64| (value.clamp(0., 1.) * 255.).round() as u8;
    format!(
        "#{:02x}{:02x}{:02x}",
        byte(color[0]),
        byte(color[1]),
        byte(color[2])
    )
}

/// WCAG relative luminance.
fn luminance(color: Rgb) -> f64 {
    let linear = |c: f64| {
        if c <= 0.039_28 {
            c / 12.92
        } else {
            ((c + 0.055) / 1.055).powf(2.4)
        }
    };
    0.2126 * linear(color[0]) + 0.7152 * linear(color[1]) + 0.0722 * linear(color[2])
}

/// WCAG contrast between `(text, alpha)`, laid on `base`, and `base`.
fn contrast(text: (Rgb, f64), base: Rgb) -> f64 {
    let shown = over(text, 1., (base, 1.));
    let (one, other) = (luminance(shown), luminance(base));
    (one.max(other) + 0.05) / (one.min(other) + 0.05)
}

#[cfg(test)]
mod tests {
    use super::{contrast, grey, hex, over, parse};

    #[test]
    fn a_fill_laid_on_a_surface_blends_by_its_alpha() {
        let fill = parse("#00000080").unwrap();
        let white = parse("#ffffff").unwrap();
        assert_eq!(hex(over(fill, 1., white)), "#7f7f7f");
        assert_eq!(hex(over(fill, 4., white)), "#000000");
    }

    #[test]
    fn a_grey_keeps_its_lightness_and_drops_its_hue() {
        let warm = parse("#41403e").unwrap().0;
        assert_eq!(hex(grey(warm)), "#404040");
    }

    #[test]
    fn black_on_white_is_twenty_one_to_one() {
        let ratio = contrast(parse("#000000").unwrap(), [1., 1., 1.]);
        assert!((ratio - 21.).abs() < 0.01);
    }
}
