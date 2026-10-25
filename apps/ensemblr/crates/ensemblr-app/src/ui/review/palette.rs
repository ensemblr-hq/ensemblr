//! The diff's colours (DL §2.4) and their colour-blind swaps (DL §2.5):
//! the gutter sign and counts, the line backgrounds, the changed words.
//! The diff sits on the opaque surface, so these hold whatever is behind
//! the window. Only the hues change between sets; phase 15's Appearance
//! picks the set with [`DiffSet`], a global, as the user's palette says.

use gpui::{App, Global, Hsla, rgb};
use gpui_component::ActiveTheme as _;

/// Which colour-blind set the diff wears.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
#[expect(dead_code, reason = "phase 15's Appearance picks the colour-blind set")]
pub(crate) enum DiffSet {
    /// The default greens and reds.
    #[default]
    Default,
    /// Protanopia and deuteranopia: blue and orange.
    RedGreen,
    /// Tritanopia: blue and red.
    Tritan,
}

impl Global for DiffSet {}

/// A diff's colours in one mode.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct DiffColors {
    /// An added line's sign and counts.
    pub(crate) add: Hsla,
    /// An added line's background.
    pub(crate) add_line: Hsla,
    /// An added word's background.
    pub(crate) add_word: Hsla,
    /// A removed line's sign and counts.
    pub(crate) remove: Hsla,
    /// A removed line's background.
    pub(crate) remove_line: Hsla,
    /// A removed word's background.
    pub(crate) remove_word: Hsla,
}

/// The hues of one set and mode: sign, line, word for each side.
type Hues = [u32; 6];

/// DL §2.4's default set, light then dark.
const DEFAULT: [Hues; 2] = [
    [
        0x001c_6e37,
        0x00e6_eee7,
        0x00cb_ddd0,
        0x00b0_212e,
        0x00f4_e6e6,
        0x00eb_ccce,
    ],
    [
        0x006c_cf87,
        0x0028_372b,
        0x0033_503a,
        0x00ff_8c92,
        0x003f_2c2c,
        0x005f_3c3d,
    ],
];

/// DL §2.5's protan and deutan set: the signs from the table, the line
/// and word tints the same mix of each over the surface as the default's.
const RED_GREEN: [Hues; 2] = [
    [
        0x002b_64c3,
        0x00e4_eaf4,
        0x00c6_d4ec,
        0x009a_5503,
        0x00f3_ebe1,
        0x00e7_d4bf,
    ],
    [
        0x0046_93f1,
        0x0023_2f3e,
        0x002c_4361,
        0x00e3_9849,
        0x003a_2f24,
        0x0055_412c,
    ],
];

/// DL §2.5's tritan set, made the same way.
const TRITAN: [Hues; 2] = [
    [
        0x001d_4a93,
        0x00e3_e8f0,
        0x00c3_cfe2,
        0x00b5_2f1f,
        0x00f5_e6e3,
        0x00ec_cbc6,
    ],
    [
        0x004e_bdf7,
        0x0022_343f,
        0x002a_4c60,
        0x00f0_5560,
        0x003e_2a2b,
        0x005f_393b,
    ],
];

/// The diff's colours now: the set the user chose, in the theme's mode.
pub(crate) fn colors(cx: &App) -> DiffColors {
    let set = cx.try_global::<DiffSet>().copied().unwrap_or_default();
    let table = match set {
        DiffSet::Default => &DEFAULT,
        DiffSet::RedGreen => &RED_GREEN,
        DiffSet::Tritan => &TRITAN,
    };
    let [light, dark] = table;
    let hues = if cx.theme().is_dark() { dark } else { light };
    let [add, add_line, add_word, remove, remove_line, remove_word] =
        hues.map(|hue| -> Hsla { rgb(hue).into() });
    DiffColors {
        add,
        add_line,
        add_word,
        remove,
        remove_line,
        remove_word,
    }
}

#[cfg(test)]
mod tests {
    use super::{DEFAULT, RED_GREEN, TRITAN};

    /// The relative luminance of `hex`, WCAG's.
    fn luminance(hex: u32) -> f32 {
        let channel = |shift: u32| {
            #[expect(clippy::cast_precision_loss, reason = "a byte")]
            let value = ((hex >> shift) & 0xff) as f32 / 255.;
            if value <= 0.039_28 {
                value / 12.92
            } else {
                ((value + 0.055) / 1.055).powf(2.4)
            }
        };
        0.0722f32.mul_add(
            channel(0),
            0.2126f32.mul_add(channel(16), 0.7152 * channel(8)),
        )
    }

    fn contrast(a: u32, b: u32) -> f32 {
        let (a, b) = (luminance(a), luminance(b));
        (a.max(b) + 0.05) / (a.min(b) + 0.05)
    }

    #[test]
    fn line_text_reads_on_every_tint_of_every_set() {
        // Light text #1c1b19, dark text #ebeae7 (DL §2.1).
        for set in [DEFAULT, RED_GREEN, TRITAN] {
            for &tint in &set[0][1..3] {
                assert!(contrast(0x001c_1b19, tint) >= 4.5, "light {tint:06x}");
            }
            for &tint in &set[0][4..6] {
                assert!(contrast(0x001c_1b19, tint) >= 4.5, "light {tint:06x}");
            }
            for &tint in set[1][1..3].iter().chain(&set[1][4..6]) {
                assert!(contrast(0x00eb_eae7, tint) >= 4.5, "dark {tint:06x}");
            }
        }
    }

    #[test]
    fn the_signs_hold_three_to_one_on_the_surface() {
        // Light surface #fcfcfb, dark #1b1a19 (DL §2.1).
        for set in [DEFAULT, RED_GREEN, TRITAN] {
            for sign in [set[0][0], set[0][3]] {
                assert!(contrast(sign, 0x00fc_fcfb) >= 3., "light {sign:06x}");
            }
            for sign in [set[1][0], set[1][3]] {
                assert!(contrast(sign, 0x001b_1a19) >= 3., "dark {sign:06x}");
            }
        }
    }
}
