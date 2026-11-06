//! Ensemblr's lockup, from the 2026-11 brand (ADR 0137): the three-line e
//! above the banded wordmark, in the theme's colours. The kit sets the
//! wordmark in a face the app doesn't ship, so both pieces are the kit's
//! renders, one per display scale, each drawn at exactly its size so no
//! pixel is resampled. The proportions are the guide's stacked lockup.

use std::sync::{Arc, LazyLock};

use gpui::{
    Context, Image, ImageFormat, IntoElement, ParentElement as _, Render, Styled as _, Window, img,
    px,
};
use gpui_component::{ActiveTheme as _, v_flex};

/// The wordmark's width over its height, as the kit draws it.
const WORD_ASPECT: f32 = 1036. / 186.;

/// The mark's side, as a share of the wordmark's height: the guide's
/// stacked lockup sets the mark 0.323 times the word's width tall.
const MARK_SHARE: f32 = 0.323 * WORD_ASPECT;

/// The gap between the mark and the word, as a share of the word's height:
/// one line plus one gap of the mark, 27 of its 256 units.
const GAP_SHARE: f32 = MARK_SHARE * 27. / 256.;

/// The wordmark's height at which the kit's renders were made. The hero
/// wordmark starts at 64 px tall; below that its three bands close up.
pub(crate) const WORD_HEIGHT: f32 = 64.;

/// The kit's renders: the mark and the word, for dark then light, at 1x,
/// 2x and 3x.
const SOURCES: [&[u8]; 12] = [
    include_bytes!("../../assets/brand/mark-dark@1x.png"),
    include_bytes!("../../assets/brand/mark-dark@2x.png"),
    include_bytes!("../../assets/brand/mark-dark@3x.png"),
    include_bytes!("../../assets/brand/mark-light@1x.png"),
    include_bytes!("../../assets/brand/mark-light@2x.png"),
    include_bytes!("../../assets/brand/mark-light@3x.png"),
    include_bytes!("../../assets/brand/wordmark-dark@1x.png"),
    include_bytes!("../../assets/brand/wordmark-dark@2x.png"),
    include_bytes!("../../assets/brand/wordmark-dark@3x.png"),
    include_bytes!("../../assets/brand/wordmark-light@1x.png"),
    include_bytes!("../../assets/brand/wordmark-light@2x.png"),
    include_bytes!("../../assets/brand/wordmark-light@3x.png"),
];

/// The renders as images, made once.
static PICTURES: LazyLock<[Arc<Image>; 12]> = LazyLock::new(|| {
    SOURCES.map(|bytes| Arc::new(Image::from_bytes(ImageFormat::Png, bytes.to_vec())))
});

/// A piece of the lockup.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Piece {
    Mark,
    Word,
}

/// Where in [`SOURCES`] the `piece` for a `dark` theme at display `scale`
/// sits: the smallest render at or above the scale, 3x at most.
fn source(piece: Piece, dark: bool, scale: f32) -> usize {
    let piece = match piece {
        Piece::Mark => 0,
        Piece::Word => 6,
    };
    let theme = if dark { 0 } else { 3 };
    let step = match scale {
        s if s <= 1. => 0,
        s if s <= 2. => 1,
        _ => 2,
    };
    piece + theme + step
}

/// The lockup's width and height.
pub(crate) fn extent() -> (f32, f32) {
    let mark = WORD_HEIGHT * MARK_SHARE;
    (
        WORD_HEIGHT * WORD_ASPECT,
        mark + WORD_HEIGHT * GAP_SHARE + WORD_HEIGHT,
    )
}

/// The mark above the wordmark, centred on each other; or, where room is
/// short, the wordmark alone at its column's start.
pub(crate) struct Lockup {
    word_only: bool,
}

impl Lockup {
    /// The mark above the wordmark, centred.
    pub(crate) const fn stacked() -> Self {
        Self { word_only: false }
    }

    /// The wordmark alone, at the start of its column.
    pub(crate) const fn word() -> Self {
        Self { word_only: true }
    }
}

impl Render for Lockup {
    fn render(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
        let dark = cx.theme().is_dark();
        let scale = window.scale_factor();
        let picture = |piece| PICTURES.get(source(piece, dark, scale)).cloned();
        // Every source has its picture (a test holds it); none draws nothing.
        let (Some(word), Some(mark_picture)) = (picture(Piece::Word), picture(Piece::Mark)) else {
            return gpui::Empty.into_any_element();
        };
        let word = img(word)
            .w(px(WORD_HEIGHT * WORD_ASPECT))
            .h(px(WORD_HEIGHT));
        if self.word_only {
            return word.into_any_element();
        }
        let mark = WORD_HEIGHT * MARK_SHARE;
        v_flex()
            .gap(px(WORD_HEIGHT * GAP_SHARE))
            .items_center()
            .child(img(mark_picture).size(px(mark)))
            .child(word)
            .into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use super::{Piece, SOURCES, WORD_ASPECT, WORD_HEIGHT, extent, source};

    /// A PNG's width and height, from its header.
    fn size(png: &[u8]) -> (u32, u32) {
        let word = |at: usize| u32::from_be_bytes([png[at], png[at + 1], png[at + 2], png[at + 3]]);
        (word(16), word(20))
    }

    #[test]
    fn each_render_is_drawn_at_exactly_its_scale() {
        let mark = f64::from(WORD_HEIGHT * super::MARK_SHARE).round();
        let (word_height, aspect) = (f64::from(WORD_HEIGHT), f64::from(WORD_ASPECT));
        for dark in [true, false] {
            for (scale, step) in [(1., 1.), (2., 2.), (3., 3.)] {
                let (w, h) = size(SOURCES[source(Piece::Mark, dark, scale)]);
                assert_eq!((f64::from(w), f64::from(h)), (mark * step, mark * step));
                let (w, h) = size(SOURCES[source(Piece::Word, dark, scale)]);
                assert!((f64::from(h) - word_height * step).abs() < 0.5);
                assert!((f64::from(w) - word_height * aspect * step).abs() <= 1.);
            }
        }
    }

    #[test]
    fn a_fractional_scale_takes_the_next_render_up() {
        assert_eq!(
            source(Piece::Word, true, 1.25),
            source(Piece::Word, true, 2.)
        );
        assert_eq!(
            source(Piece::Word, false, 2.5),
            source(Piece::Word, false, 3.)
        );
        assert_ne!(
            source(Piece::Mark, true, 2.),
            source(Piece::Mark, false, 2.)
        );
    }

    #[test]
    fn the_wordmark_stays_at_the_hero_size_and_the_mark_above_it() {
        let (width, height) = extent();
        assert!((width - 356.5).abs() < 1.);
        assert!(height > WORD_HEIGHT * 2.5 && height < WORD_HEIGHT * 3.2);
    }
}
