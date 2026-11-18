//! A code colour lifted to read on the code block's surface: at least
//! [`FLOOR`] against it (WCAG 1.4.3), keeping its hue and saturation, moved
//! no further than it must, darker on a light surface and lighter on a dark
//! one.

use gpui::{HighlightStyle, Hsla};

/// The least contrast a code colour has on the code block's surface.
pub(crate) const FLOOR: f32 = 4.5;

/// How many halvings the search for the lightness takes: well under one
/// step of eight-bit colour.
const STEPS: usize = 16;

/// `style` with its colour lifted to [`FLOOR`] on `surface`.
pub(super) fn on(style: HighlightStyle, surface: Hsla) -> HighlightStyle {
    HighlightStyle {
        color: style.color.map(|color| readable(color, surface)),
        ..style
    }
}

/// `color`, or the nearest lightness of it that reads at [`FLOOR`] on
/// `surface`. Alpha is kept and treated as opaque.
#[must_use]
pub fn readable(color: Hsla, surface: Hsla) -> Hsla {
    if ratio(color, surface) >= FLOOR {
        return color;
    }
    // Black reads on a light surface and white on a dark one, so the
    // search between the colour and that end always finds one.
    let darker = luminance(surface) > 0.18;
    let (mut near, mut far) = (color.l, if darker { 0. } else { 1. });
    for _ in 0..STEPS {
        let middle = f32::midpoint(near, far);
        if ratio(Hsla { l: middle, ..color }, surface) >= FLOOR {
            far = middle;
        } else {
            near = middle;
        }
    }
    Hsla { l: far, ..color }
}

/// WCAG 2's contrast ratio between two colours, alpha ignored.
pub(crate) fn ratio(one: Hsla, other: Hsla) -> f32 {
    let (one, other) = (luminance(one), luminance(other));
    (one.max(other) + 0.05) / (one.min(other) + 0.05)
}

/// WCAG 2's relative luminance.
fn luminance(color: Hsla) -> f32 {
    let rgb = color.to_rgb();
    let linear = |channel: f32| {
        if channel <= 0.040_45 {
            channel / 12.92
        } else {
            ((channel + 0.055) / 1.055).powf(2.4)
        }
    };
    0.0722f32.mul_add(
        linear(rgb.b),
        0.2126f32.mul_add(linear(rgb.r), 0.7152 * linear(rgb.g)),
    )
}

#[cfg(test)]
mod tests {
    use gpui::{Hsla, Rgba};

    use super::{FLOOR, ratio, readable};

    fn hex(value: u32) -> Hsla {
        gpui::rgb(value).into()
    }

    #[test]
    fn a_colour_that_reads_is_left_alone() {
        let (ink, paper) = (hex(0x1f_1e1c), hex(0xf3_f2ef));
        assert_eq!(readable(ink, paper), ink);
    }

    #[test]
    fn a_faint_colour_is_darkened_on_light_and_lightened_on_dark_keeping_its_hue() {
        // Catppuccin Latte's yellow on the light code block, and a dim blue
        // on the dark one.
        for (color, surface) in [
            (hex(0xdf_8e1d), hex(0xf3_f2ef)),
            (hex(0x30_4060), hex(0x24_2321)),
        ] {
            let lifted = readable(color, surface);
            let got = ratio(lifted, surface);
            assert!(got >= FLOOR, "{got}");
            assert!(got < FLOOR + 0.2, "moved further than it must: {got}");
            assert!((lifted.h - color.h).abs() < f32::EPSILON);
            assert!((lifted.s - color.s).abs() < f32::EPSILON);
            let dark_surface = surface.l < 0.5;
            assert_eq!(lifted.l > color.l, dark_surface);
        }
        let _: Rgba = hex(0).to_rgb();
    }
}
