//! The mark: two discs that overlap, the shape the app icon, the tray icon
//! and the Main window's brand mark share.
//!
//! It is built on a 3 x 3 grid over its square. Each disc's radius is a
//! third of the side, and they are centred on two of the grid's points, top
//! left and bottom right. Where they overlap, the lens, ends on the other two
//! points, so every edge of the mark is a quarter or three quarters of a
//! circle. The app icon renders the same geometry in glass
//! (`packaging/linux/com.theswisscheese.concierge.svg`); change them
//! together.

/// A point on the mark, in fractions of its side from the top left.
pub(crate) type Point = (f32, f32);

/// Each disc's radius, as a fraction of the mark's side.
pub(crate) const RADIUS: f32 = 1. / 3.;

/// The centre of the disc at the top left: the clear one in the app icon.
const FIRST: Point = (1. / 3., 1. / 3.);

/// The centre of the disc at the bottom right: the amber one.
const SECOND: Point = (2. / 3., 2. / 3.);

/// Where the discs' edges cross: the lens's tips, top right and bottom left.
const TIPS: [Point; 2] = [(2. / 3., 1. / 3.), (1. / 3., 2. / 3.)];

/// One stretch of a disc's edge, from wherever the outline has got to.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Arc {
    /// Where it ends.
    pub(crate) to: Point,
    /// Whether it goes the long way round.
    pub(crate) large: bool,
    /// Whether it turns clockwise on screen, where y grows downwards.
    pub(crate) clockwise: bool,
}

/// A closed region of the mark: two arcs of radius [`RADIUS`] from `from`
/// and back.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Outline {
    pub(crate) from: Point,
    pub(crate) arcs: [Arc; 2],
}

/// The first disc without the lens.
pub(crate) const FIRST_ALONE: Outline = Outline {
    from: TIPS[0],
    arcs: [
        // Over the top and down the left of the first disc...
        Arc {
            to: TIPS[1],
            large: true,
            clockwise: false,
        },
        // ...and back along the second disc's edge.
        Arc {
            to: TIPS[0],
            large: false,
            clockwise: true,
        },
    ],
};

/// The second disc without the lens.
pub(crate) const SECOND_ALONE: Outline = Outline {
    from: TIPS[1],
    arcs: [
        // Under the bottom and up the right of the second disc...
        Arc {
            to: TIPS[0],
            large: true,
            clockwise: false,
        },
        // ...and back along the first disc's edge.
        Arc {
            to: TIPS[1],
            large: false,
            clockwise: true,
        },
    ],
};

/// Where the discs overlap.
pub(crate) const LENS: Outline = Outline {
    from: TIPS[0],
    arcs: [
        // Along the first disc's edge...
        Arc {
            to: TIPS[1],
            large: false,
            clockwise: true,
        },
        // ...and back along the second's.
        Arc {
            to: TIPS[0],
            large: false,
            clockwise: true,
        },
    ],
};

/// How many samples a side each pixel takes, for smooth edges.
const SAMPLES: u32 = 8;

/// The mark in one colour, drawn into a `size` pixel square with `margin` of
/// the side left clear all round: how much of each pixel it covers, from `0`
/// to `255`, row by row from the top left.
///
/// The lens is cut out, so the two discs still read as two in a single
/// colour.
pub(crate) fn cut_out(size: u32, margin: f64) -> Vec<u8> {
    let pixels = f64::from(size);
    let span = 1. - 2. * margin;
    let samples = f64::from(SAMPLES);
    // Where a sample falls on the mark, along one axis.
    let on_mark = |pixel: u32, sample: u32| {
        let at = f64::from(pixel) + (f64::from(sample) + 0.5) / samples;
        (at / pixels - margin) / span
    };
    let mut coverage = Vec::with_capacity(usize::try_from(size * size).unwrap_or(0));
    for row in 0..size {
        for column in 0..size {
            let mut covered = 0;
            for sample_y in 0..SAMPLES {
                let y = on_mark(row, sample_y);
                for sample_x in 0..SAMPLES {
                    let x = on_mark(column, sample_x);
                    if inside(FIRST, x, y) != inside(SECOND, x, y) {
                        covered += 1;
                    }
                }
            }
            let alpha = covered * u32::from(u8::MAX) / (SAMPLES * SAMPLES);
            coverage.push(u8::try_from(alpha).unwrap_or(u8::MAX));
        }
    }
    coverage
}

/// Whether the point `(x, y)` lies in the disc centred on `centre`.
fn inside(centre: Point, x: f64, y: f64) -> bool {
    let (centre_x, centre_y) = (f64::from(centre.0), f64::from(centre.1));
    (x - centre_x).hypot(y - centre_y) <= f64::from(RADIUS)
}

#[cfg(test)]
mod tests {
    use super::*;

    const SIZE: u32 = 48;

    fn pixel(coverage: &[u8], x: u32, y: u32) -> u8 {
        coverage[usize::try_from(y * SIZE + x).unwrap()]
    }

    fn distance(a: Point, b: Point) -> f32 {
        (a.0 - b.0).hypot(a.1 - b.1)
    }

    #[test]
    fn the_lens_tips_lie_on_both_discs_edges() {
        for tip in TIPS {
            assert!((distance(tip, FIRST) - RADIUS).abs() < 1e-6);
            assert!((distance(tip, SECOND) - RADIUS).abs() < 1e-6);
        }
    }

    #[test]
    fn every_outline_closes_where_it_starts() {
        for outline in [FIRST_ALONE, SECOND_ALONE, LENS] {
            assert_eq!(outline.arcs[1].to, outline.from);
            assert!(TIPS.contains(&outline.from));
        }
    }

    #[test]
    fn the_cut_out_leaves_the_lens_clear() {
        let coverage = cut_out(SIZE, 0.);
        assert_eq!(pixel(&coverage, SIZE / 2, SIZE / 2), 0);
    }

    #[test]
    fn the_cut_out_fills_each_disc_away_from_the_lens() {
        let coverage = cut_out(SIZE, 0.);
        assert_eq!(pixel(&coverage, SIZE / 5, SIZE / 5), u8::MAX);
        assert_eq!(pixel(&coverage, SIZE * 4 / 5, SIZE * 4 / 5), u8::MAX);
    }

    #[test]
    fn the_cut_out_keeps_off_the_other_corners_and_the_margin() {
        let coverage = cut_out(SIZE, 0.1);
        assert_eq!(pixel(&coverage, SIZE - 1, 0), 0);
        assert_eq!(pixel(&coverage, 0, SIZE - 1), 0);
        // The first disc touches the mark's top edge above its centre.
        assert_eq!(pixel(&coverage, SIZE * 2 / 5, 0), 0);
        assert!(pixel(&coverage, SIZE * 2 / 5, SIZE / 8) > 0);
    }

    #[test]
    fn the_cut_out_has_soft_edges() {
        let coverage = cut_out(SIZE, 0.);
        assert!(coverage.iter().any(|&alpha| alpha > 0 && alpha < u8::MAX));
    }
}
