//! A translucent fill on the translucent chrome, as the GPU stacks it.
//!
//! On Linux GPUI composites each fill over what is under it, so the content
//! panel at 0.78 on the chrome at 0.6 lets 8.8% of the blurred desktop
//! through. GPUI's Metal pipelines add the two alphas instead
//! (`docs/gpui.md`), so on macOS the same fill comes out opaque.
//! [`over_chrome`] works out the fill that, added, gives the pixel
//! compositing would have.

use gpui::{App, Hsla, Rgba};
use gpui_component::ActiveTheme as _;

use super::see_through;

/// `color` as the chrome under it should be painted with so that it shows
/// as it would composited over the chrome: on macOS a thinner fill, where
/// one gives that pixel. Where none does, as for a light panel on the light
/// chrome, and on Linux, it is `color` itself.
#[must_use]
pub fn over_chrome(color: Hsla, cx: &App) -> Hsla {
    if !cfg!(target_os = "macos") {
        return color;
    }
    let chrome = see_through(cx.theme().sidebar, cx);
    for_added_alpha(color, chrome).unwrap_or(color)
}

/// The fill that, blended with Metal's factors (colour: source alpha and one
/// minus it; alpha: one and one) over `under`, gives the pixel `color`
/// composited over `under` gives. `None` when that takes a colour out of
/// range.
fn for_added_alpha(color: Hsla, under: Hsla) -> Option<Hsla> {
    let (top, below) = (Rgba::from(color), Rgba::from(under));
    let (wanted, under_alpha) = (top.a, below.a);
    // Over an opaque fill, or as a clear one, both blends agree.
    if under_alpha >= 1. || wanted <= 0. {
        return Some(color);
    }
    // Composited, the pixel's alpha is wanted + under·(1 − wanted); added,
    // it is alpha + under.
    let alpha = wanted * (1. - under_alpha);
    // Each channel, premultiplied: composited it is top·wanted +
    // below·under·(1 − wanted); added, fill·alpha + below·under·(1 − alpha).
    let channel = |top: f32, below: f32| {
        let pixel = top * wanted + below * under_alpha * (1. - wanted);
        (pixel - below * under_alpha * (1. - alpha)) / alpha
    };
    let (r, g, b) = (
        channel(top.r, below.r),
        channel(top.g, below.g),
        channel(top.b, below.b),
    );
    [r, g, b]
        .iter()
        .all(|value| (0.0..=1.0).contains(value))
        .then(|| Hsla::from(Rgba { r, g, b, a: alpha }))
}

#[cfg(test)]
mod tests {
    use gpui::{Hsla, Rgba, rgba};

    use super::for_added_alpha;

    /// A premultiplied pixel: its colour and its alpha.
    type Pixel = ([f32; 3], f32);

    /// `top` blended over the chrome `below` on an empty surface: its
    /// alpha composited, or, where `adds`, added as Metal does.
    fn stack(top: Hsla, below: Hsla, adds: bool) -> Pixel {
        let (top, below) = (Rgba::from(top), Rgba::from(below));
        let floor = [below.r * below.a, below.g * below.a, below.b * below.a];
        let colour = [
            top.r * top.a + floor[0] * (1. - top.a),
            top.g * top.a + floor[1] * (1. - top.a),
            top.b * top.a + floor[2] * (1. - top.a),
        ];
        let alpha = if adds {
            (top.a + below.a).min(1.)
        } else {
            top.a + below.a * (1. - top.a)
        };
        (colour, alpha)
    }

    fn close(a: Pixel, b: Pixel) -> bool {
        let near = |x: f32, y: f32| (x - y).abs() < 1e-4;
        near(a.1, b.1) && a.0.iter().zip(b.0).all(|(x, y)| near(*x, y))
    }

    /// The dark theme's background and its chrome, `sidebar.background`.
    fn dark() -> (Hsla, Hsla) {
        (rgba(0x1b1a_19ff).into(), rgba(0x1c1b_1a99).into())
    }

    #[test]
    fn a_dark_panel_added_on_metal_shows_what_compositing_shows() {
        let (background, chrome) = dark();
        let panel = background.opacity(0.78);

        let fill = for_added_alpha(panel, chrome).unwrap();

        // Unchanged, it adds up to opaque.
        assert!((stack(panel, chrome, true).1 - 1.).abs() < f32::EPSILON);
        assert!(close(
            stack(fill, chrome, true),
            stack(panel, chrome, false)
        ));
    }

    #[test]
    fn a_light_panel_on_light_chrome_has_no_such_fill() {
        let background: Hsla = rgba(0xfcfc_fbff).into();
        let chrome: Hsla = rgba(0xf2f1_eeb3).into();

        assert_eq!(for_added_alpha(background.opacity(0.78), chrome), None);
    }

    #[test]
    fn over_opaque_chrome_or_as_a_clear_fill_nothing_changes() {
        let (background, chrome) = dark();
        let opaque = Hsla { a: 1., ..chrome };
        let panel = background.opacity(0.78);

        assert_eq!(for_added_alpha(panel, opaque), Some(panel));
        assert_eq!(
            for_added_alpha(background.opacity(0.), chrome),
            Some(background.opacity(0.))
        );
    }
}
