//! Ensemblr's wordmark, from the 2026-11 brand (ADR 0137), in the theme's
//! colours. The brand never sets the e mark beside the name, so the
//! welcome screen and onboarding show the wordmark alone. The kit sets it
//! in a face the app doesn't ship, so it is the kit's render, one per
//! display scale, each drawn at exactly its size so no pixel is resampled.

use std::sync::{Arc, LazyLock};

use gpui::{Context, Image, ImageFormat, IntoElement, Render, Styled as _, Window, img, px};
use gpui_component::ActiveTheme as _;

/// The wordmark's width over its height, as the kit draws it.
const WORD_ASPECT: f32 = 1036. / 186.;

/// The wordmark's height at which the kit's renders were made. The hero
/// wordmark starts at 64 px tall; below that its three bands close up.
pub(crate) const WORD_HEIGHT: f32 = 64.;

/// The kit's renders, for dark then light, at 1x, 2x and 3x.
const SOURCES: [&[u8]; 6] = [
    include_bytes!("../../assets/brand/wordmark-dark@1x.png"),
    include_bytes!("../../assets/brand/wordmark-dark@2x.png"),
    include_bytes!("../../assets/brand/wordmark-dark@3x.png"),
    include_bytes!("../../assets/brand/wordmark-light@1x.png"),
    include_bytes!("../../assets/brand/wordmark-light@2x.png"),
    include_bytes!("../../assets/brand/wordmark-light@3x.png"),
];

/// The renders as images, made once.
static PICTURES: LazyLock<[Arc<Image>; 6]> = LazyLock::new(|| {
    SOURCES.map(|bytes| Arc::new(Image::from_bytes(ImageFormat::Png, bytes.to_vec())))
});

/// Where in [`SOURCES`] the render for a `dark` theme at display `scale`
/// sits: the smallest at or above the scale, 3x at most.
fn source(dark: bool, scale: f32) -> usize {
    let theme = if dark { 0 } else { 3 };
    let step = match scale {
        s if s <= 1. => 0,
        s if s <= 2. => 1,
        _ => 2,
    };
    theme + step
}

/// The wordmark's width and height.
pub(crate) fn extent() -> (f32, f32) {
    (WORD_HEIGHT * WORD_ASPECT, WORD_HEIGHT)
}

/// The wordmark alone; whoever places it centres or aligns it.
pub(crate) struct Lockup;

impl Lockup {
    /// The wordmark.
    pub(crate) const fn word() -> Self {
        Self
    }
}

impl Render for Lockup {
    fn render(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
        let picture = PICTURES
            .get(source(cx.theme().is_dark(), window.scale_factor()))
            .cloned();
        // Every source has its picture (a test holds it); none draws nothing.
        match picture {
            Some(word) => img(word)
                .w(px(WORD_HEIGHT * WORD_ASPECT))
                .h(px(WORD_HEIGHT))
                .into_any_element(),
            None => gpui::Empty.into_any_element(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{SOURCES, WORD_ASPECT, WORD_HEIGHT, extent, source};

    /// A PNG's width and height, from its header.
    fn size(png: &[u8]) -> (u32, u32) {
        let word = |at: usize| u32::from_be_bytes([png[at], png[at + 1], png[at + 2], png[at + 3]]);
        (word(16), word(20))
    }

    #[test]
    fn each_render_is_drawn_at_exactly_its_scale() {
        let (word_height, aspect) = (f64::from(WORD_HEIGHT), f64::from(WORD_ASPECT));
        for dark in [true, false] {
            for (scale, step) in [(1., 1.), (2., 2.), (3., 3.)] {
                let (w, h) = size(SOURCES[source(dark, scale)]);
                assert!((f64::from(h) - word_height * step).abs() < 0.5);
                assert!((f64::from(w) - word_height * aspect * step).abs() <= 1.);
            }
        }
    }

    #[test]
    fn a_fractional_scale_takes_the_next_render_up() {
        assert_eq!(source(true, 1.25), source(true, 2.));
        assert_eq!(source(false, 2.5), source(false, 3.));
        assert_ne!(source(true, 2.), source(false, 2.));
    }

    #[test]
    fn the_wordmark_stands_alone_at_the_hero_size() {
        let (width, height) = extent();
        assert!((width - 356.5).abs() < 1.);
        assert!((height - WORD_HEIGHT).abs() < f32::EPSILON);
    }
}
