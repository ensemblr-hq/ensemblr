//! Ensemblr's wordmark and its coloured e, from the 2026-11 brand (ADR
//! 0137), in the theme's colours. The title band always shows the e
//! (ADR 0166); welcome and onboarding heroes show the wordmark alone.
//! The kit sets the word in a face the app doesn't ship, and the two-line e
//! (ADR 0213) in two blues `svg()` can't paint, so both are renders, one
//! per display scale, each drawn at exactly its size so no pixel is
//! resampled.
//! The app's icon is here too.
//! The dark wordmark wears the guide's CRT bloom and scanlines (ADR 0149).

use std::sync::{Arc, LazyLock};

use gpui::{
    AnyElement, App, Context, Image, ImageFormat, IntoElement, ParentElement as _, Pixels, Render,
    Styled as _, Window, div, img, px,
};
use gpui_component::ActiveTheme as _;

/// The wordmark's width over its height, as the kit draws it.
const WORD_ASPECT: f32 = 1036. / 186.;

/// The wordmark's height at which the kit's renders were made. The hero
/// wordmark starts at 64 px tall; below that its three bands close up.
pub(crate) const WORD_HEIGHT: f32 = 64.;

/// The display scales the wordmark has a render for, every quarter from 1x
/// to 3x. Each is drawn 1:1, so its scanlines fall on whole device rows and
/// never beat.
const SCALES: [f32; 9] = [1., 1.25, 1.5, 1.75, 2., 2.25, 2.5, 2.75, 3.];

/// The room the dark wordmark's bloom takes on every side of the letters:
/// past it the bloom is fully clear, so no edge shows. The light one is
/// flat and takes none.
const BLOOM: f32 = 64.;

/// The dark wordmark, with the CRT bloom and scanlines, one per [`SCALES`].
const DARK: [&[u8]; 9] = [
    include_bytes!("../../assets/brand/wordmark-dark@1x.png"),
    include_bytes!("../../assets/brand/wordmark-dark@1.25x.png"),
    include_bytes!("../../assets/brand/wordmark-dark@1.5x.png"),
    include_bytes!("../../assets/brand/wordmark-dark@1.75x.png"),
    include_bytes!("../../assets/brand/wordmark-dark@2x.png"),
    include_bytes!("../../assets/brand/wordmark-dark@2.25x.png"),
    include_bytes!("../../assets/brand/wordmark-dark@2.5x.png"),
    include_bytes!("../../assets/brand/wordmark-dark@2.75x.png"),
    include_bytes!("../../assets/brand/wordmark-dark@3x.png"),
];

/// The light wordmark, flat, one per [`SCALES`].
const LIGHT: [&[u8]; 9] = [
    include_bytes!("../../assets/brand/wordmark-light@1x.png"),
    include_bytes!("../../assets/brand/wordmark-light@1.25x.png"),
    include_bytes!("../../assets/brand/wordmark-light@1.5x.png"),
    include_bytes!("../../assets/brand/wordmark-light@1.75x.png"),
    include_bytes!("../../assets/brand/wordmark-light@2x.png"),
    include_bytes!("../../assets/brand/wordmark-light@2.25x.png"),
    include_bytes!("../../assets/brand/wordmark-light@2.5x.png"),
    include_bytes!("../../assets/brand/wordmark-light@2.75x.png"),
    include_bytes!("../../assets/brand/wordmark-light@3x.png"),
];

/// The renders as images, made once: dark then light.
static PICTURES: LazyLock<[[Arc<Image>; 9]; 2]> = LazyLock::new(|| {
    [DARK, LIGHT].map(|renders| {
        renders.map(|bytes| Arc::new(Image::from_bytes(ImageFormat::Png, bytes.to_vec())))
    })
});

/// The app's icon, as the desktop shows it.
static APP_ICON: LazyLock<Arc<Image>> = LazyLock::new(|| {
    Arc::new(Image::from_bytes(
        ImageFormat::Png,
        include_bytes!("../../../../../../packaging/linux/ensemblr-icons/256.png").to_vec(),
    ))
});

/// The app's icon drawn `side` big, for About and the star invite.
pub(crate) fn app_icon(side: Pixels) -> AnyElement {
    img(APP_ICON.clone())
        .flex_none()
        .size(side)
        .into_any_element()
}

/// The room a theme's wordmark takes on every side of the letters.
const fn room(dark: bool) -> f32 {
    if dark { BLOOM } else { 0. }
}

/// The coloured e's side in the title band: the symbolic two-line e in
/// sky and ultramarine (dark) or the light mark's inner and outer blues
/// (light), filling about nine tenths of its box, so it stands a little
/// taller than the name beside it.
pub(crate) const MARK: f32 = 18.;

/// The e's renders, for dark then light, at 1x, 2x and 3x of [`MARK`].
const MARK_SOURCES: [&[u8]; 6] = [
    include_bytes!("../../assets/brand/mark-dark@1x.png"),
    include_bytes!("../../assets/brand/mark-dark@2x.png"),
    include_bytes!("../../assets/brand/mark-dark@3x.png"),
    include_bytes!("../../assets/brand/mark-light@1x.png"),
    include_bytes!("../../assets/brand/mark-light@2x.png"),
    include_bytes!("../../assets/brand/mark-light@3x.png"),
];

/// The e's renders as images, made once.
static MARKS: LazyLock<[Arc<Image>; 6]> = LazyLock::new(|| {
    MARK_SOURCES.map(|bytes| Arc::new(Image::from_bytes(ImageFormat::Png, bytes.to_vec())))
});

/// The coloured e for this theme and display, [`MARK`] square.
pub(crate) fn mark(window: &Window, cx: &App) -> AnyElement {
    match MARKS
        .get(mark_source(cx.theme().is_dark(), window.scale_factor()))
        .cloned()
    {
        Some(mark) => img(mark).flex_none().size(px(MARK)).into_any_element(),
        None => gpui::Empty.into_any_element(),
    }
}

/// Where in [`MARK_SOURCES`] the e for a `dark` theme at display `scale`
/// sits: the smallest at or above the scale, 3x at most.
fn mark_source(dark: bool, scale: f32) -> usize {
    let theme = if dark { 0 } else { 3 };
    let step = match scale {
        s if s <= 1. => 0,
        s if s <= 2. => 1,
        _ => 2,
    };
    theme + step
}

/// Which of [`SCALES`] the wordmark for a display at `scale` is drawn
/// from: the exact step, else the next one up, 3x at most. A hair's
/// tolerance keeps a scale the display rounded onto its step.
fn source(scale: f32) -> usize {
    SCALES
        .iter()
        .position(|&step| scale <= step + 1e-3)
        .unwrap_or(SCALES.len() - 1)
}

/// A render's size in device pixels: the letters and `room` on every side,
/// at `scale`.
fn pixels(room: f32, scale: f32) -> (f32, f32) {
    let (width, height) = extent();
    (
        ((width + 2. * room) * scale).round(),
        ((height + 2. * room) * scale).round(),
    )
}

/// The wordmark's width and height.
pub(crate) fn extent() -> (f32, f32) {
    (WORD_HEIGHT * WORD_ASPECT, WORD_HEIGHT)
}

/// The wordmark alone; whoever places it centres or aligns it.
pub(crate) struct Lockup;

impl Render for Lockup {
    fn render(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
        let dark = cx.theme().is_dark();
        let step = source(window.scale_factor());
        let scale = SCALES.get(step).copied().unwrap_or(1.);
        let room = room(dark);
        // Sized from its own pixels, so at its step the picture covers
        // exactly that many device pixels wherever it lands.
        let (width, height) = pixels(room, scale);
        let picture = PICTURES
            .get(usize::from(!dark))
            .and_then(|renders| renders.get(step))
            .cloned();
        let (word_width, word_height) = extent();
        // The layout box stays the letters'; the bloom spills past it, over
        // whatever lies around. The panel's edges clip it only where it has
        // faded out (ADR 0149).
        div()
            .relative()
            .flex_none()
            .w(px(word_width))
            .h(px(word_height))
            .children(picture.map(|word| {
                img(word)
                    .absolute()
                    .left(px(-room))
                    .top(px(-room))
                    .w(px(width / scale))
                    .h(px(height / scale))
            }))
    }
}

#[cfg(test)]
mod tests {
    use super::{
        DARK, LIGHT, MARK, MARK_SOURCES, SCALES, WORD_HEIGHT, extent, mark_source, pixels, room,
        source,
    };

    /// Each render's width and height in device pixels, dark then light,
    /// one per [`SCALES`]: the letters, 356.5 by 64 at 1x, and on the dark
    /// one the bloom's 64 a side.
    const SIZES: [[(u32, u32); 9]; 2] = [
        [
            (484, 192),
            (606, 240),
            (727, 288),
            (848, 336),
            (969, 384),
            (1090, 432),
            (1211, 480),
            (1332, 528),
            (1453, 576),
        ],
        [
            (356, 64),
            (446, 80),
            (535, 96),
            (624, 112),
            (713, 128),
            (802, 144),
            (891, 160),
            (980, 176),
            (1069, 192),
        ],
    ];

    /// A PNG's width and height, from its header.
    fn size(png: &[u8]) -> (u32, u32) {
        let word = |at: usize| u32::from_be_bytes([png[at], png[at + 1], png[at + 2], png[at + 3]]);
        (word(16), word(20))
    }

    #[test]
    fn each_render_is_drawn_at_exactly_its_scale() {
        for ((dark, renders), sizes) in [(true, DARK), (false, LIGHT)].into_iter().zip(SIZES) {
            for ((scale, png), expected) in SCALES.into_iter().zip(renders).zip(sizes) {
                let theme = if dark { "dark" } else { "light" };
                assert_eq!(size(png), expected, "the {theme} wordmark at {scale}x");
                // What the lockup sizes the picture from.
                let (width, height) = pixels(room(dark), scale);
                assert!(
                    (f64::from(width) - f64::from(expected.0)).abs() < 0.5
                        && (f64::from(height) - f64::from(expected.1)).abs() < 0.5,
                    "the {theme} wordmark at {scale}x is drawn {width} by {height}",
                );
            }
        }
    }

    #[test]
    fn the_bloom_fades_out_before_the_pictures_edge() {
        for (scale, png) in SCALES.into_iter().zip(DARK) {
            let picture = image::load_from_memory(png).expect("a PNG").to_rgba8();
            let (width, height) = picture.dimensions();
            let mut edge = picture
                .enumerate_pixels()
                .filter(|&(x, y, _)| x == 0 || y == 0 || x + 1 == width || y + 1 == height);
            assert!(
                edge.all(|(_, _, pixel)| pixel[3] == 0),
                "the dark wordmark's bloom reaches its edge at {scale}x",
            );
        }
    }

    #[test]
    fn each_scale_takes_its_own_render_or_the_next_one_up() {
        for (step, scale) in SCALES.into_iter().enumerate() {
            assert_eq!(source(scale), step, "{scale}x");
        }
        // 1.25x, 1.75x and 2.75x, from in between.
        assert_eq!(source(1.1), 1);
        assert_eq!(source(1.6), 3);
        assert_eq!(source(2.6), 7);
        // 1x below it, 3x above it.
        assert_eq!(source(0.75), 0);
        assert_eq!(source(3.5), 8);
    }

    #[test]
    fn each_mark_is_drawn_at_exactly_its_scale() {
        for dark in [true, false] {
            for scale in [1., 2., 3.] {
                let (w, h) = size(MARK_SOURCES[mark_source(dark, scale)]);
                let side = f64::from(MARK * scale);
                assert!((f64::from(w) - side).abs() < 0.5 && (f64::from(h) - side).abs() < 0.5);
            }
        }
    }

    #[test]
    fn a_fractional_scale_takes_the_next_mark_up() {
        assert_eq!(mark_source(true, 1.25), mark_source(true, 2.));
        assert_eq!(mark_source(false, 2.5), mark_source(false, 3.));
        assert_ne!(mark_source(true, 2.), mark_source(false, 2.));
    }

    #[test]
    fn the_wordmark_stands_alone_at_the_hero_size() {
        let (width, height) = extent();
        assert!((width - 356.5).abs() < 1.);
        assert!((height - WORD_HEIGHT).abs() < f32::EPSILON);
    }
}
