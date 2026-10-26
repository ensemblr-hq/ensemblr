//! The colour-blind palettes (the design language, §2.5). Each swaps only
//! the hues of needs you, failed, finished, diff add and diff remove;
//! neutrals, shapes, blur and layout stay, and blue means needs you in
//! every one.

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
    /// Needs you: the diamond, its count and its border.
    pub needs: Hsla,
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
}

/// [`Hues`] as `0xrrggbb`, as the design language writes them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Hex {
    pub(super) needs: u32,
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
                needs: 0x001d_5fbf,
                failed: 0x00c4_242a,
                failed_text: 0x00b3_202a,
                finished: 0x002b_7a3a,
                finished_text: 0x0025_6b33,
                diff_add: 0x001c_6e37,
                diff_remove: 0x00b0_212e,
            },
            (Self::Default, true) => Hex {
                needs: 0x005c_9cf5,
                failed: 0x00f0_646c,
                failed_text: 0x00ff_7a83,
                finished: 0x0052_bd72,
                finished_text: 0x0052_bd72,
                diff_add: 0x006c_cf87,
                diff_remove: 0x00ff_8c92,
            },
            (Self::ProtanDeutan, false) => Hex {
                needs: 0x002b_64c3,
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
                failed: 0x00e3_9849,
                failed_text: 0x00e3_9849,
                finished: 0x0070_c0c9,
                finished_text: 0x0070_c0c9,
                diff_add: 0x0046_93f1,
                diff_remove: 0x00e3_9849,
            },
            (Self::Tritan, false) => Hex {
                needs: 0x001d_4a93,
                failed: 0x00b5_2f1f,
                failed_text: 0x00b5_2f1f,
                finished: 0x0075_3b07,
                finished_text: 0x0075_3b07,
                diff_add: 0x001d_4a93,
                diff_remove: 0x00b5_2f1f,
            },
            (Self::Tritan, true) => Hex {
                needs: 0x004e_bdf7,
                failed: 0x00f0_5560,
                failed_text: 0x00ff_7a83,
                finished: 0x00dd_ae6c,
                finished_text: 0x00dd_ae6c,
                diff_add: 0x004e_bdf7,
                diff_remove: 0x00f0_5560,
            },
        }
    }

    /// Its hues in light or `dark` mode.
    pub(super) fn hues(self, dark: bool) -> Hues {
        let hex = self.hex(dark);
        let color = |hex: u32| -> Hsla { rgb(hex).into() };
        Hues {
            needs: color(hex.needs),
            failed: color(hex.failed),
            failed_text: color(hex.failed_text),
            finished: color(hex.finished),
            finished_text: color(hex.finished_text),
            diff_add: color(hex.diff_add),
            diff_remove: color(hex.diff_remove),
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

#[cfg(test)]
mod tests {
    use super::super::tests::{contrast, ensemblr_colors, hex_of};
    use super::{Hex, Palette};

    /// The §2.5 table, row by row, as the design language prints it: needs
    /// you, failed, finished, diff add, diff remove.
    #[test]
    fn each_palette_has_the_design_languages_hues() {
        let table = [
            (
                Palette::Default,
                false,
                ["#1d5fbf", "#c4242a", "#2b7a3a", "#1c6e37", "#b0212e"],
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
                ["#4ebdf7", "#f05560", "#ddae6c", "#4ebdf7", "#f05560"],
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

    /// Text on a filled danger, success or info pill stays readable whichever
    /// hue the palette gives it.
    #[test]
    fn the_filled_pills_keep_their_labels_readable() {
        for dark in [false, true] {
            let colors = ensemblr_colors(dark);
            for palette in Palette::ALL {
                let mut painted = colors.clone();
                palette.paint(&mut painted, dark);
                for key in ["danger", "success", "info"] {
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
            assert_eq!(painted, colors, "{dark}");
        }
    }
}
