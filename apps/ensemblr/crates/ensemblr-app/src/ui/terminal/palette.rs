//! A terminal's colours (plan §5.4; the design language, §2.1 and §2.5):
//! its ground is the theme's sunken surface and its text the theme's ink,
//! colours 0 to 15 are tuned to 4.5:1 on that ground in each mode, red and
//! green take the colour-blind set's remove and add hues, 16 to 231 are
//! the 6×6×6 cube and 232 to 255 the greys. The same values go to the
//! daemon, which answers a program that asks for them.

use ensemblr_core::terminal::{Palette, TermColor};
use gpui::{Hsla, Rgba};

/// The colour-blind set the theme is in (phase 15's Appearance picks one).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) enum ColourSet {
    /// Red and green as they are.
    #[default]
    Default,
    /// Protanopia and deuteranopia: red is orange, green is blue.
    RedGreen,
    /// Tritanopia.
    BlueYellow,
}

impl ColourSet {
    /// The set of the palette Appearance applied.
    pub(crate) fn of(cx: &gpui::App) -> Self {
        match ensemblr_ui::theme::palette(cx) {
            ensemblr_ui::theme::Palette::Default => Self::Default,
            ensemblr_ui::theme::Palette::ProtanDeutan => Self::RedGreen,
            ensemblr_ui::theme::Palette::Tritan => Self::BlueYellow,
        }
    }
}

/// Light mode: the sunken surface, the ink, colours 0 to 15.
const LIGHT: ([u8; 3], [u8; 3], [[u8; 3]; 16]) = (
    [0xf3, 0xf2, 0xef],
    [0x1c, 0x1b, 0x19],
    [
        [0x1c, 0x1b, 0x19],
        [0xb3, 0x20, 0x2a],
        [0x25, 0x6b, 0x33],
        [0x7a, 0x5a, 0x00],
        [0x1d, 0x5f, 0xbf],
        [0x8a, 0x3f, 0xa0],
        [0x16, 0x70, 0x7a],
        [0x5c, 0x58, 0x52],
        [0x5f, 0x5b, 0x55],
        [0xc4, 0x24, 0x2a],
        [0x2b, 0x7a, 0x3a],
        [0x8a, 0x64, 0x00],
        [0x2b, 0x64, 0xc3],
        [0x9b, 0x4d, 0xb0],
        [0x18, 0x76, 0x80],
        [0x6e, 0x6a, 0x63],
    ],
);

/// Dark mode, likewise. Black stays dark: programs set it as a ground.
const DARK: ([u8; 3], [u8; 3], [[u8; 3]; 16]) = (
    [0x24, 0x23, 0x21],
    [0xeb, 0xea, 0xe7],
    [
        [0x4a, 0x48, 0x44],
        [0xf0, 0x64, 0x6c],
        [0x52, 0xbd, 0x72],
        [0xd9, 0xb4, 0x4a],
        [0x5c, 0x9c, 0xf5],
        [0xc5, 0x8a, 0xf0],
        [0x4f, 0xc1, 0xc9],
        [0xc9, 0xc5, 0xbe],
        [0x8f, 0x8b, 0x84],
        [0xff, 0x7a, 0x83],
        [0x6c, 0xcf, 0x87],
        [0xea, 0xd2, 0x7a],
        [0x7f, 0xb2, 0xff],
        [0xd7, 0xa6, 0xf7],
        [0x7d, 0xd8, 0xde],
        [0xeb, 0xea, 0xe7],
    ],
);

/// A colour-blind set's red and green, by mode: its diff remove and add
/// hues (the design language, §2.5).
const fn swapped(set: ColourSet, dark: bool) -> Option<([u8; 3], [u8; 3])> {
    match (set, dark) {
        (ColourSet::Default, _) => None,
        (ColourSet::RedGreen, false) => Some(([0x9a, 0x55, 0x03], [0x2b, 0x64, 0xc3])),
        (ColourSet::RedGreen, true) => Some(([0xe3, 0x98, 0x49], [0x46, 0x93, 0xf1])),
        (ColourSet::BlueYellow, false) => Some(([0xb5, 0x2f, 0x1f], [0x1d, 0x4a, 0x93])),
        (ColourSet::BlueYellow, true) => Some(([0xf0, 0x55, 0x60], [0x4e, 0xbd, 0xf7])),
    }
}

/// The palette of a theme, light or `dark`, in `set`.
pub(crate) const fn palette(dark: bool, set: ColourSet) -> Palette {
    let (bg, fg, mut ansi) = if dark { DARK } else { LIGHT };
    if let Some((red, green)) = swapped(set, dark) {
        ansi[1] = red;
        ansi[9] = red;
        ansi[2] = green;
        ansi[10] = green;
    }
    Palette {
        dark,
        fg,
        bg,
        cursor: fg,
        ansi,
    }
}

/// The cube's six levels.
const LEVELS: [u8; 6] = [0, 95, 135, 175, 215, 255];

/// Indexed colour `index`'s value.
pub(crate) fn indexed(index: u8, palette: &Palette) -> [u8; 3] {
    match index {
        0..=15 => palette
            .ansi
            .get(usize::from(index))
            .copied()
            .unwrap_or_default(),
        16..=231 => {
            let at = index - 16;
            let level = |step: u8| {
                LEVELS
                    .get(usize::from(step % 6))
                    .copied()
                    .unwrap_or_default()
            };
            [level(at / 36), level(at / 6), level(at)]
        }
        232..=255 => {
            let grey = 8 + (index - 232) * 10;
            [grey, grey, grey]
        }
    }
}

/// `color` as drawn: `default` when the program left it to the theme.
pub(crate) fn resolve(color: TermColor, default: [u8; 3], palette: &Palette) -> [u8; 3] {
    match color {
        TermColor::Default => default,
        TermColor::Ansi(index) => indexed(index, palette),
        TermColor::Rgb(red, green, blue) => [red, green, blue],
    }
}

/// `rgb` as a GPUI colour, at `alpha`.
pub(crate) fn hsla(rgb: [u8; 3], alpha: f32) -> Hsla {
    let [red, green, blue] = rgb.map(|channel| f32::from(channel) / 255.);
    Rgba {
        r: red,
        g: green,
        b: blue,
        a: alpha,
    }
    .into()
}

#[cfg(test)]
mod tests {
    use ensemblr_core::terminal::TermColor;

    use super::{ColourSet, indexed, palette, resolve};

    /// WCAG's relative luminance.
    fn luminance(rgb: [u8; 3]) -> f64 {
        let channel = |value: u8| {
            let value = f64::from(value) / 255.;
            if value <= 0.039_28 {
                value / 12.92
            } else {
                ((value + 0.055) / 1.055).powf(2.4)
            }
        };
        0.2126 * channel(rgb[0]) + 0.7152 * channel(rgb[1]) + 0.0722 * channel(rgb[2])
    }

    fn contrast(a: [u8; 3], b: [u8; 3]) -> f64 {
        let (a, b) = (luminance(a), luminance(b));
        (a.max(b) + 0.05) / (a.min(b) + 0.05)
    }

    #[test]
    fn every_colour_reads_on_the_terminals_ground_in_every_set() {
        for dark in [false, true] {
            for set in [
                ColourSet::Default,
                ColourSet::RedGreen,
                ColourSet::BlueYellow,
            ] {
                let palette = palette(dark, set);
                assert!(contrast(palette.fg, palette.bg) >= 7., "{dark} {set:?} ink");
                for (index, color) in palette.ansi.iter().enumerate() {
                    // Black is a ground in dark mode, never text.
                    if dark && index == 0 {
                        continue;
                    }
                    let ratio = contrast(*color, palette.bg);
                    assert!(ratio >= 4.5, "{dark} {set:?} colour {index}: {ratio:.2}");
                }
            }
        }
    }

    #[test]
    fn colour_blind_sets_change_red_and_green_only() {
        let base = palette(false, ColourSet::Default);
        let swapped = palette(false, ColourSet::RedGreen);
        for index in 0..16 {
            let changed = base.ansi[index] != swapped.ansi[index];
            assert_eq!(changed, matches!(index, 1 | 2 | 9 | 10), "{index}");
        }
        assert_eq!(swapped.ansi[1], [0x9a, 0x55, 0x03]);
    }

    #[test]
    fn the_cube_and_the_greys_follow_xterm() {
        let palette = palette(true, ColourSet::Default);
        assert_eq!(indexed(16, &palette), [0, 0, 0]);
        assert_eq!(indexed(196, &palette), [255, 0, 0]);
        assert_eq!(indexed(231, &palette), [255, 255, 255]);
        assert_eq!(indexed(232, &palette), [8, 8, 8]);
        assert_eq!(indexed(255, &palette), [238, 238, 238]);
        assert_eq!(
            resolve(TermColor::Default, palette.fg, &palette),
            palette.fg
        );
        assert_eq!(
            resolve(TermColor::Rgb(1, 2, 3), palette.fg, &palette),
            [1, 2, 3]
        );
    }
}
