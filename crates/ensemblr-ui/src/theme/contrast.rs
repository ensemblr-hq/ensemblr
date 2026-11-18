//! Increased contrast (phase 15 §1.9; the design language, §6 Q9): control
//! edges at 3:1 against every opaque surface (WCAG 1.4.11), secondary text
//! at 7:1 on them, and the chrome opaque, so nothing behind the window
//! shows through it. The text greys already hold 7:1, so only the edges
//! and the chrome change.

use serde_json::{Map, Value};

/// How strongly edges and text stand out.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Contrast {
    /// The design language's own.
    #[default]
    Normal,
    /// Stronger edges, opaque chrome.
    Increased,
}

/// The edge of a control under increased contrast: the design language's
/// disabled grey, the lightest of its warm greys that holds 3:1 on sunken
/// surfaces (light) and the darkest that does (dark).
pub(super) const fn edge(dark: bool) -> &'static str {
    if dark { "#77736c" } else { "#8a867f" }
}

/// [`edge`] as a colour.
pub(super) fn edge_color(dark: bool) -> gpui::Hsla {
    let hex = u32::from_str_radix(edge(dark).trim_start_matches('#'), 16).unwrap_or_default();
    gpui::rgb(hex).into()
}

/// The keys that draw a control's edge or its resting track.
const EDGES: [&str; 4] = [
    "border",
    "input.border",
    "switch.background",
    "sidebar.border",
];

impl Contrast {
    /// Gives one theme's `colors` this contrast.
    pub(super) fn raise(self, colors: &mut Map<String, Value>, dark: bool) {
        if self == Self::Normal {
            return;
        }
        for key in EDGES {
            colors.insert(key.to_owned(), Value::String(edge(dark).to_owned()));
        }
        // The chrome's tint, opaque: `#rrggbbaa` loses its alpha.
        if let Some(Value::String(chrome)) = colors.get_mut("sidebar.background") {
            chrome.truncate(7);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::{contrast, ensemblr_colors, hex_of};
    use super::Contrast;

    /// The opaque surfaces text and controls sit on: the panel's, the
    /// sunken wells', the popovers' and the chrome painted opaque.
    const SURFACES: [&str; 4] = [
        "background",
        "muted.background",
        "popover.background",
        "sidebar.background",
    ];

    fn raised(dark: bool) -> serde_json::Map<String, serde_json::Value> {
        let mut colors = ensemblr_colors(dark);
        Contrast::Increased.raise(&mut colors, dark);
        colors
    }

    #[test]
    fn edges_reach_three_to_one_on_every_surface() {
        for dark in [false, true] {
            let colors = raised(dark);
            for edge in [
                "border",
                "input.border",
                "switch.background",
                "sidebar.border",
            ] {
                for surface in SURFACES {
                    let ratio = contrast(hex_of(&colors, edge), hex_of(&colors, surface));
                    assert!(ratio >= 3., "{dark}: {edge} on {surface} is {ratio:.2}");
                }
            }
        }
    }

    #[test]
    fn secondary_text_reaches_seven_to_one_on_every_surface() {
        for dark in [false, true] {
            let colors = raised(dark);
            for text in [
                "muted.foreground",
                "table.head.foreground",
                "tab.foreground",
            ] {
                for surface in SURFACES {
                    let ratio = contrast(hex_of(&colors, text), hex_of(&colors, surface));
                    assert!(ratio >= 7., "{dark}: {text} on {surface} is {ratio:.2}");
                }
            }
        }
    }

    #[test]
    fn the_chrome_goes_opaque() {
        for dark in [false, true] {
            let chrome = raised(dark)["sidebar.background"].clone();
            assert_eq!(chrome.as_str().map(str::len), Some(7), "{dark}: {chrome}");
        }
    }

    #[test]
    fn normal_contrast_changes_nothing() {
        for dark in [false, true] {
            let colors = ensemblr_colors(dark);
            let mut same = colors.clone();
            Contrast::Normal.raise(&mut same, dark);
            assert_eq!(same, colors);
        }
    }
}
