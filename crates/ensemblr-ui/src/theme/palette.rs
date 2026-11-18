//! The colour-blind palettes (the design language, §2.5). Each swaps only
//! the hues of attention, Ensemblr's accent, failed, finished, diff add
//! and diff remove; neutrals, shapes, blur and layout stay. Attention is
//! yellow, the colour of "needs you", in both apps (ADR 0138); the
//! red-green palette moves it to magenta, away from its orange failed.

use gpui::{Hsla, rgb};
use serde_json::{Map, Value};

/// Which hues the status marks, pills and diff take.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Palette {
    /// The design language's own.
    #[default]
    Default,
    /// For protanopia and deuteranopia: blue against orange.
    ProtanDeutan,
    /// For tritanopia: blue against red and brown.
    Tritan,
}

/// The status and diff hues of one palette in one mode (the design
/// language, §2.3 to §2.5): a mark's colour, and the text colour where the
/// palette gives one of its own.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Hues {
    /// The accent's blue in Ensemblr (ADR 0136), Concierge's amber in
    /// Concierge: never a state mark's colour.
    pub needs: Hsla,
    /// Attention: needs you's bell, its edge and tint (ADR 0138). 3:1 on
    /// every surface, as a graphic.
    pub attention: Hsla,
    /// Attention, as text such as the Needs you count: 4.5:1.
    pub attention_text: Hsla,
    /// Failed: the triangle.
    pub failed: Hsla,
    /// Failed, as text.
    pub failed_text: Hsla,
    /// Finished: the check.
    pub finished: Hsla,
    /// Finished, as text.
    pub finished_text: Hsla,
    /// A diff's added side.
    pub diff_add: Hsla,
    /// A diff's removed side.
    pub diff_remove: Hsla,
    /// A merged pull request, Ensemblr 0.2's purple: its band, chip and
    /// words. The same in every palette, since its words and the merge
    /// mark always say it too.
    pub merged: Hsla,
}

/// The merged purple: `oklch(0.5 0.2 304)` in light mode, `oklch(0.76
/// 0.19 304)` in dark mode, clipped to sRGB. Both read as text at 4.5:1
/// on the chrome, the panel and the merged band's tint.
const fn merged(dark: bool) -> u32 {
    if dark { 0x00cc_8eff } else { 0x007d_37bd }
}

/// [`Hues`] as `0xrrggbb`, as the design language writes them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Hex {
    pub(super) needs: u32,
    pub(super) attention: u32,
    pub(super) attention_text: u32,
    pub(super) failed: u32,
    pub(super) failed_text: u32,
    pub(super) finished: u32,
    pub(super) finished_text: u32,
    pub(super) diff_add: u32,
    pub(super) diff_remove: u32,
}

impl Palette {
    /// Every one, in Appearance's order.
    pub const ALL: [Self; 3] = [Self::Default, Self::ProtanDeutan, Self::Tritan];

    /// Its hues in light or `dark` mode, as the §2.5 table has them.
    pub(super) const fn hex(self, dark: bool) -> Hex {
        match (self, dark) {
            (Self::Default, false) => Hex {
                needs: 0x0021_60d0,
                attention: 0x008a_6a00,
                attention_text: 0x006b_5200,
                failed: 0x00c4_242a,
                failed_text: 0x00b3_202a,
                finished: 0x002b_7a3a,
                finished_text: 0x0025_6b33,
                diff_add: 0x001c_6e37,
                diff_remove: 0x00b0_212e,
            },
            (Self::Default, true) => Hex {
                needs: 0x005c_9cf5,
                attention: 0x00f2_c230,
                attention_text: 0x00f2_c230,
                failed: 0x00f0_646c,
                failed_text: 0x00ff_7a83,
                finished: 0x0052_bd72,
                finished_text: 0x0052_bd72,
                diff_add: 0x006c_cf87,
                diff_remove: 0x00ff_8c92,
            },
            (Self::ProtanDeutan, false) => Hex {
                needs: 0x002b_64c3,
                attention: 0x00a0_3c8c,
                attention_text: 0x008c_3079,
                failed: 0x009a_5503,
                failed_text: 0x009a_5503,
                finished: 0x001b_575a,
                finished_text: 0x001b_575a,
                diff_add: 0x002b_64c3,
                diff_remove: 0x009a_5503,
            },
            // §2.5 gives needs you `#4693f1` / `#5f9df2`; one hue serves the
            // mark and its count, so it takes the lighter, which reads as text.
            (Self::ProtanDeutan, true) => Hex {
                needs: 0x005f_9df2,
                attention: 0x00f0_93dc,
                attention_text: 0x00f0_93dc,
                failed: 0x00e3_9849,
                failed_text: 0x00e3_9849,
                finished: 0x0070_c0c9,
                finished_text: 0x0070_c0c9,
                diff_add: 0x0046_93f1,
                diff_remove: 0x00e3_9849,
            },
            (Self::Tritan, false) => Hex {
                needs: 0x001d_4a93,
                attention: 0x008a_6a00,
                attention_text: 0x006b_5200,
                failed: 0x00b5_2f1f,
                failed_text: 0x00b5_2f1f,
                finished: 0x0075_3b07,
                finished_text: 0x0075_3b07,
                diff_add: 0x001d_4a93,
                diff_remove: 0x00b5_2f1f,
            },
            (Self::Tritan, true) => Hex {
                needs: 0x004e_bdf7,
                attention: 0x00f2_c230,
                attention_text: 0x00f2_c230,
                failed: 0x00f3_606a,
                failed_text: 0x00ff_7a83,
                finished: 0x00dd_ae6c,
                finished_text: 0x00dd_ae6c,
                diff_add: 0x004e_bdf7,
                diff_remove: 0x00f3_606a,
            },
        }
    }

    /// Its hues in light or `dark` mode.
    pub(super) fn hues(self, dark: bool) -> Hues {
        let hex = self.hex(dark);
        let color = |hex: u32| -> Hsla { rgb(hex).into() };
        Hues {
            needs: color(self.accent(dark)),
            attention: color(hex.attention),
            attention_text: color(hex.attention_text),
            failed: color(hex.failed),
            failed_text: color(hex.failed_text),
            finished: color(hex.finished),
            finished_text: color(hex.finished_text),
            diff_add: color(hex.diff_add),
            diff_remove: color(hex.diff_remove),
            merged: color(merged(dark)),
        }
    }

    /// Gives one theme's `colors` its hues: gpui-component's danger,
    /// success and info take failed, finished and needs you (§2.6), their
    /// foregrounds staying as the theme has them.
    pub(super) fn paint(self, colors: &mut Map<String, Value>, dark: bool) {
        let hex = self.hex(dark);
        for (key, value) in [
            ("danger.background", hex.failed),
            ("success.background", hex.finished),
            ("info.background", hex.needs),
        ] {
            colors.insert(key.to_owned(), Value::String(format!("#{value:06x}")));
        }
    }
}

/// `from` mixed toward `to` by `percent` hundredths, channel by channel, as
/// `0xrrggbb`.
fn mix(from: u32, to: u32, percent: u32) -> u32 {
    let channel = |shift: u32| {
        let (start, end) = ((from >> shift) & 0xff, (to >> shift) & 0xff);
        // Rounded to the nearest.
        let mixed = if end >= start {
            start + ((end - start) * percent + 50) / 100
        } else {
            start - ((start - end) * percent + 50) / 100
        };
        mixed << shift
    };
    channel(16) | channel(8) | channel(0)
}

/// WCAG 2's relative luminance of `0xrrggbb`.
fn luminance(hex: u32) -> f64 {
    let channel = |shift: u32| {
        let value = f64::from((hex >> shift) & 0xff) / 255.;
        if value <= 0.040_45 {
            value / 12.92
        } else {
            ((value + 0.055) / 1.055).powf(2.4)
        }
    };
    0.2126 * channel(16) + 0.7152 * channel(8) + 0.0722 * channel(0)
}

/// The label a primary action takes on `fill`: white where it reads at
/// 4.5:1, else the near-black of the dark theme's labels.
fn label_on(fill: u32) -> u32 {
    const WHITE: u32 = 0x00ff_ffff;
    const NEAR_BLACK: u32 = 0x0016_1514;
    // White's contrast is 1.05 / (L + 0.05).
    if 1.05 / (luminance(fill) + 0.05) >= 4.5 {
        WHITE
    } else {
        NEAR_BLACK
    }
}

/// How far toward white a deep dark-mode fill is lifted to read as text,
/// in hundredths.
const TEXT_LIFT: u32 = 30;

/// Ensemblr's accent keys (ADR 0129, 0140) from one palette's accent blue,
/// in light or `dark` mode: `(key, colour, alpha)`, alpha `0xff` for opaque.
///
/// A dark-mode blue deep enough to take a white label fills the primary
/// action as it is, and a lighter cut of it draws the text, the ring and
/// the caret, which must read on the dark surfaces; a lighter blue does
/// both and takes the near-black label.
pub(super) fn accent_keys(fill: u32, dark: bool) -> [(&'static str, u32, u32); 17] {
    let (white, black) = (0x00ff_ffff, 0);
    let label = label_on(fill);
    let deep = dark && label == white;
    let (hover, active, text, link, link_hover) = match (dark, deep) {
        (false, _) => (
            mix(fill, black, 10),
            mix(fill, black, 20),
            fill,
            fill,
            mix(fill, black, 20),
        ),
        (true, true) => {
            let text = mix(fill, white, TEXT_LIFT);
            (
                mix(fill, white, 6),
                mix(fill, black, 15),
                text,
                text,
                mix(fill, white, TEXT_LIFT + 15),
            )
        }
        (true, false) => (
            mix(fill, white, 15),
            mix(fill, black, 10),
            fill,
            mix(fill, white, 20),
            mix(fill, white, 35),
        ),
    };
    let (selection, tint) = if dark { (0x45, 0x1f) } else { (0x3d, 0x1a) };
    [
        ("ring", text, 0xff),
        ("caret", text, 0xff),
        ("drag.border", text, 0xff),
        ("progress.bar.background", fill, 0xff),
        // The info pill and the info toast's icon take the text cut: in deep
        // dark mode it reads on the popovers, with a near-black label, as the
        // other dark status fills do.
        ("info.background", text, 0xff),
        ("info.foreground", label_on(text), 0xff),
        ("primary.background", fill, 0xff),
        ("primary.hover.background", hover, 0xff),
        ("primary.active.background", active, 0xff),
        ("primary.foreground", label, 0xff),
        ("link", link, 0xff),
        ("link.hover", link_hover, 0xff),
        ("link.active", text, 0xff),
        ("selection.background", fill, selection),
        ("drop_target.background", fill, 0x1f),
        ("table.active.background", fill, tint),
        ("table.active.border", text, 0x80),
    ]
}

impl Palette {
    /// Ensemblr's accent in light or `dark` mode: ADR 0140's royal blue
    /// with the default palette, each colour-blind palette's own blue
    /// otherwise. The default palette's `needs` stays the shared info blue
    /// Concierge's toasts and notices draw.
    pub(super) const fn accent(self, dark: bool) -> u32 {
        match (self, dark) {
            (Self::Default, false) => 0x0023_57dc,
            (Self::Default, true) => 0x0028_62f7,
            _ => self.hex(dark).needs,
        }
    }

    /// Gives one of Ensemblr's themes its accent: every accent key from this
    /// palette's accent blue, so the ring, the primary action and the
    /// selection follow a colour-blind palette as the marks do.
    pub(super) fn paint_accent(self, colors: &mut Map<String, Value>, dark: bool) {
        for (key, color, alpha) in accent_keys(self.accent(dark), dark) {
            let value = if alpha == 0xff {
                format!("#{color:06x}")
            } else {
                format!("#{color:06x}{alpha:02x}")
            };
            colors.insert(key.to_owned(), Value::String(value));
        }
        // Warning is attention (D0). The default palette keeps the theme
        // file's warning, so only the colour-blind palettes repaint it.
        if self != Self::Default {
            let value = format!("#{:06x}", self.hex(dark).attention_text);
            colors.insert("warning.background".to_owned(), Value::String(value));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::{contrast, ensemblr_colors, hex_of};
    use super::{Hex, Palette};

    /// Ensemblr's theme file holds the default palette's accent, so a user
    /// who never opens Appearance sees what `paint_accent` would paint.
    #[test]
    fn the_theme_file_holds_the_default_accent() {
        for dark in [false, true] {
            let colors = ensemblr_colors(dark);
            let mut painted = colors.clone();
            Palette::Default.paint_accent(&mut painted, dark);
            for (key, value) in &painted {
                assert_eq!(colors.get(key), Some(value), "{dark}: {key}");
            }
        }
    }

    /// The §2.5 table, row by row, as the design language prints it: needs
    /// you, failed, finished, diff add, diff remove.
    #[test]
    fn each_palette_has_the_design_languages_hues() {
        let table = [
            (
                Palette::Default,
                false,
                ["#2160d0", "#c4242a", "#2b7a3a", "#1c6e37", "#b0212e"],
            ),
            (
                Palette::Default,
                true,
                ["#5c9cf5", "#f0646c", "#52bd72", "#6ccf87", "#ff8c92"],
            ),
            (
                Palette::ProtanDeutan,
                false,
                ["#2b64c3", "#9a5503", "#1b575a", "#2b64c3", "#9a5503"],
            ),
            (
                Palette::ProtanDeutan,
                true,
                ["#5f9df2", "#e39849", "#70c0c9", "#4693f1", "#e39849"],
            ),
            (
                Palette::Tritan,
                false,
                ["#1d4a93", "#b52f1f", "#753b07", "#1d4a93", "#b52f1f"],
            ),
            (
                Palette::Tritan,
                true,
                ["#4ebdf7", "#f3606a", "#ddae6c", "#4ebdf7", "#f3606a"],
            ),
        ];
        let written = |hex: u32| format!("#{hex:06x}");
        for (palette, dark, row) in table {
            let hex: Hex = palette.hex(dark);
            let hues = [
                hex.needs,
                hex.failed,
                hex.finished,
                hex.diff_add,
                hex.diff_remove,
            ];
            assert_eq!(hues.map(written), row, "{palette:?} {dark}");
        }
        let texts = [
            (Palette::Default, false, "#b3202a", "#256b33"),
            (Palette::Default, true, "#ff7a83", "#52bd72"),
            (Palette::Tritan, true, "#ff7a83", "#ddae6c"),
        ];
        for (palette, dark, failed, finished) in texts {
            let hex = palette.hex(dark);
            assert_eq!(written(hex.failed_text), failed, "{palette:?} {dark}");
            assert_eq!(written(hex.finished_text), finished, "{palette:?} {dark}");
        }
    }

    /// A state mark is a graphic: 3:1 against the panel's surface and the
    /// chrome painted opaque, in every palette and mode (WCAG 1.4.11).
    #[test]
    fn every_mark_reads_on_the_surface_and_the_chrome() {
        for dark in [false, true] {
            let colors = ensemblr_colors(dark);
            let surfaces = [
                hex_of(&colors, "background"),
                hex_of(&colors, "sidebar.background"),
            ];
            for palette in Palette::ALL {
                let hex = palette.hex(dark);
                for mark in [
                    hex.needs,
                    hex.attention,
                    hex.failed,
                    hex.finished,
                    hex.diff_add,
                    hex.diff_remove,
                ] {
                    for surface in surfaces {
                        let ratio = contrast(mark, surface);
                        assert!(
                            ratio >= 3.,
                            "{palette:?} {dark}: #{mark:06x} on #{surface:06x} is {ratio:.2}"
                        );
                    }
                }
            }
        }
    }

    /// The merged purple is text: 4.5:1 on the panel's surface and the
    /// chrome painted opaque, and on the merged band's 18% tint over each.
    #[test]
    fn the_merged_purple_reads_as_text_on_its_band() {
        for dark in [false, true] {
            let colors = ensemblr_colors(dark);
            let ink = super::merged(dark);
            for surface in [
                hex_of(&colors, "background"),
                hex_of(&colors, "sidebar.background"),
            ] {
                for under in [surface, super::mix(surface, ink, 18)] {
                    let ratio = contrast(ink, under);
                    assert!(
                        ratio >= 4.5,
                        "{dark}: #{ink:06x} on #{under:06x} is {ratio:.2}"
                    );
                }
            }
        }
    }

    /// What a viewer with `deficiency` sees of `hex`, as CIELAB: Machado,
    /// Oliveira and Fernandes' 2009 full-severity matrices on linear sRGB;
    /// `None` is normal vision.
    fn seen(hex: u32, deficiency: Option<[[f64; 3]; 3]>) -> [f64; 3] {
        let linear = |shift: u32| {
            let channel = f64::from((hex >> shift) & 0xff) / 255.;
            if channel <= 0.040_45 {
                channel / 12.92
            } else {
                ((channel + 0.055) / 1.055).powf(2.4)
            }
        };
        let rgb = [linear(16), linear(8), linear(0)];
        let [red, green, blue] = deficiency.map_or(rgb, |matrix| {
            matrix.map(|row| (row[0] * rgb[0] + row[1] * rgb[1] + row[2] * rgb[2]).clamp(0., 1.))
        });
        let cie_x = (0.4124 * red + 0.3576 * green + 0.1805 * blue) / 0.950_47;
        let cie_y = 0.2126 * red + 0.7152 * green + 0.0722 * blue;
        let cie_z = (0.0193 * red + 0.1192 * green + 0.9505 * blue) / 1.088_83;
        let lab = |part: f64| {
            if part > 0.008_856 {
                part.cbrt()
            } else {
                7.787 * part + 16. / 116.
            }
        };
        [
            116. * lab(cie_y) - 16.,
            500. * (lab(cie_x) - lab(cie_y)),
            200. * (lab(cie_y) - lab(cie_z)),
        ]
    }

    /// How far apart `one` and `other` look to a viewer with `deficiency`
    /// (CIE76 ΔE).
    fn apart(one: u32, other: u32, deficiency: Option<[[f64; 3]; 3]>) -> f64 {
        let (one, other) = (seen(one, deficiency), seen(other, deficiency));
        (0..3)
            .map(|at| (one[at] - other[at]).powi(2))
            .sum::<f64>()
            .sqrt()
    }

    /// Attention stays well apart from failed and from the working mark's
    /// ink for the viewers each palette is for (ADR 0138).
    #[test]
    fn attention_stays_apart_from_failed_and_ink_for_its_viewers() {
        const PROTAN: [[f64; 3]; 3] = [
            [0.152_286, 1.052_583, -0.204_868],
            [0.114_503, 0.786_281, 0.099_216],
            [-0.003_882, -0.048_116, 1.051_998],
        ];
        const DEUTAN: [[f64; 3]; 3] = [
            [0.367_322, 0.860_646, -0.227_968],
            [0.280_085, 0.672_501, 0.047_413],
            [-0.011_820, 0.042_940, 0.968_881],
        ];
        const TRITAN: [[f64; 3]; 3] = [
            [1.255_528, -0.076_749, -0.178_779],
            [-0.078_411, 0.930_809, 0.147_602],
            [0.004_733, 0.691_367, 0.303_900],
        ];
        const FLOOR: f64 = 20.;
        for dark in [false, true] {
            let ink = hex_of(&ensemblr_colors(dark), "foreground");
            for (palette, viewers) in [
                (Palette::Default, vec![None]),
                (Palette::ProtanDeutan, vec![Some(PROTAN), Some(DEUTAN)]),
                (Palette::Tritan, vec![Some(TRITAN)]),
            ] {
                let hex = palette.hex(dark);
                for viewer in viewers {
                    for (what, other) in [("failed", hex.failed), ("ink", ink)] {
                        let distance = apart(hex.attention, other, viewer);
                        assert!(
                            distance >= FLOOR,
                            "{palette:?} {dark}: attention and {what} are {distance:.1} apart"
                        );
                    }
                }
            }
        }
    }

    /// Text on a filled danger, success or info pill stays readable whichever
    /// hue the palette gives it.
    #[test]
    fn the_filled_pills_keep_their_labels_readable() {
        for dark in [false, true] {
            let colors = ensemblr_colors(dark);
            for palette in Palette::ALL {
                let mut painted = colors.clone();
                palette.paint(&mut painted, dark);
                palette.paint_accent(&mut painted, dark);
                for key in ["danger", "success", "info", "warning"] {
                    let fill = hex_of(&painted, &format!("{key}.background"));
                    let label = hex_of(&painted, &format!("{key}.foreground"));
                    let ratio = contrast(fill, label);
                    assert!(ratio >= 4.5, "{palette:?} {dark} {key}: {ratio:.2}");
                }
            }
        }
    }

    /// The default palette paints what the theme file already has.
    #[test]
    fn the_default_palette_changes_nothing() {
        for dark in [false, true] {
            let colors = ensemblr_colors(dark);
            let mut painted = colors.clone();
            Palette::Default.paint(&mut painted, dark);
            Palette::Default.paint_accent(&mut painted, dark);
            assert_eq!(painted, colors, "{dark}");
        }
    }

    /// Under the colour-blind palettes warning is the attention hue; the
    /// default palette keeps the theme file's.
    #[test]
    fn warning_follows_attention_in_the_colour_blind_palettes() {
        for dark in [false, true] {
            let colors = ensemblr_colors(dark);
            for palette in Palette::ALL {
                let mut painted = colors.clone();
                palette.paint_accent(&mut painted, dark);
                let warning = hex_of(&painted, "warning.background");
                if palette == Palette::Default {
                    assert_eq!(warning, hex_of(&colors, "warning.background"));
                } else {
                    assert_eq!(
                        warning,
                        palette.hex(dark).attention_text,
                        "{palette:?} {dark}"
                    );
                }
            }
        }
    }
}
