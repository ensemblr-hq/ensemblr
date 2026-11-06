//! The three inks text takes, from loudest to quietest: a name or title in
//! the foreground, a secondary line (a status, a description) in the muted
//! foreground, and metadata in [`meta`]: IDs, a Project's name on a card,
//! counts, ages, authors, paths and small tags. Hierarchy within a size
//! comes from these, never from another size or a lighter weight.

use gpui::{App, Hsla, Rgba};
use gpui_component::ActiveTheme as _;

use crate::theme::{self, Contrast};

/// How far [`meta`] moves the muted ink toward the page, light and dark:
/// one visible step quieter, still 4.5:1 on every surface text sits on.
const TOWARD_PAGE: [f32; 2] = [0.12, 0.2];

/// The ink for metadata. Under Increased contrast it is the muted ink.
#[must_use]
pub fn meta(cx: &App) -> Hsla {
    let theme = cx.theme();
    if theme::contrast(cx) == Contrast::Increased {
        return theme.muted_foreground;
    }
    toward(
        theme.muted_foreground,
        theme.background,
        TOWARD_PAGE[usize::from(theme.is_dark())],
    )
}

/// `from` moved `share` of the way to `to`, channel by channel, opaque.
fn toward(from: Hsla, to: Hsla, share: f32) -> Hsla {
    let (from, to) = (Rgba::from(from), Rgba::from(to));
    let mix = |a: f32, b: f32| a + (b - a) * share;
    Rgba {
        r: mix(from.r, to.r),
        g: mix(from.g, to.g),
        b: mix(from.b, to.b),
        a: 1.,
    }
    .into()
}

#[cfg(test)]
mod tests {
    use serde_json::{Map, Value};

    use super::TOWARD_PAGE;
    use crate::theme::{Contrast, Look, Palette, painted};

    /// `#rrggbb[aa]` painted over `base`, as `[r, g, b]`.
    fn over(color: &str, base: [f64; 3]) -> [f64; 3] {
        let digits = color.trim_start_matches('#');
        let byte = |at: usize| f64::from(u8::from_str_radix(&digits[at..at + 2], 16).unwrap());
        let alpha = digits.get(6..8).map_or(1., |_| byte(6) / 255.);
        [0, 2, 4].map(|at| byte(at) * alpha + base[at / 2] * (1. - alpha))
    }

    fn contrast(one: [f64; 3], other: [f64; 3]) -> f64 {
        let luminance = |color: [f64; 3]| {
            let [r, g, b] = color.map(|channel| {
                let value = channel / 255.;
                if value <= 0.040_45 {
                    value / 12.92
                } else {
                    ((value + 0.055) / 1.055).powf(2.4)
                }
            });
            0.2126 * r + 0.7152 * g + 0.0722 * b
        };
        let (one, other) = (luminance(one), luminance(other));
        (one.max(other) + 0.05) / (one.min(other) + 0.05)
    }

    /// Every theme either app can show, with its colours.
    fn themes() -> Vec<(String, bool, Map<String, Value>)> {
        let mut all = Vec::new();
        for look in [Look::Concierge, Look::Ensemblr] {
            for palette in Palette::ALL {
                let set = painted(look, palette, Contrast::Normal).unwrap();
                for theme in set["themes"].as_array().unwrap() {
                    let dark = theme["mode"] == "dark";
                    let name = format!("{look:?} {palette:?} {}", theme["mode"]);
                    all.push((name, dark, theme["colors"].as_object().unwrap().clone()));
                }
            }
        }
        all
    }

    /// The surfaces metadata sits on, opaque: the page, a card or popover,
    /// the secondary and muted fills, the sidebar and a row hovered in it.
    fn surfaces(colors: &Map<String, Value>) -> Vec<(&'static str, [f64; 3])> {
        let color = |key: &str| colors[key].as_str().unwrap().to_owned();
        let page = over(&color("background"), [255.; 3]);
        let sidebar = over(&color("sidebar.background"), page);
        vec![
            ("background", page),
            ("popover", over(&color("popover.background"), page)),
            ("secondary", over(&color("secondary.background"), page)),
            ("muted", over(&color("muted.background"), page)),
            ("sidebar", sidebar),
            (
                "sidebar accent",
                over(&color("sidebar.accent.background"), sidebar),
            ),
        ]
    }

    #[test]
    fn metadata_reads_at_four_and_a_half_to_one_on_every_surface() {
        for (name, dark, colors) in themes() {
            let page = over(colors["background"].as_str().unwrap(), [255.; 3]);
            let muted = over(colors["muted.foreground"].as_str().unwrap(), page);
            let share = f64::from(TOWARD_PAGE[usize::from(dark)]);
            let meta = [0, 1, 2].map(|at| muted[at] + (page[at] - muted[at]) * share);
            for (surface, under) in surfaces(&colors) {
                let ratio = contrast(meta, under);
                assert!(ratio >= 4.5, "{name}: meta on {surface} is {ratio:.2}");
            }
        }
    }

    #[test]
    fn metadata_is_a_visible_step_under_the_secondary_ink() {
        for (name, dark, colors) in themes() {
            let page = over(colors["background"].as_str().unwrap(), [255.; 3]);
            let muted = over(colors["muted.foreground"].as_str().unwrap(), page);
            let share = f64::from(TOWARD_PAGE[usize::from(dark)]);
            let meta = [0, 1, 2].map(|at| muted[at] + (page[at] - muted[at]) * share);
            let (secondary, quiet) = (contrast(muted, page), contrast(meta, page));
            assert!(
                secondary / quiet >= 1.3,
                "{name}: secondary {secondary:.2} against meta {quiet:.2}"
            );
        }
    }
}
