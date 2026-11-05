//! The chart colours both looks share (ADR 0132): five series that read on
//! every surface in light and dark, 3:1 at least (WCAG 1.4.11), and stay
//! apart for the three kinds of colour blindness.

use serde_json::{Map, Value};

use super::Look;
use super::tests::{contrast, hex_of};

/// The surfaces a chart sits on.
const SURFACES: [&str; 3] = ["background", "muted.background", "popover.background"];

/// The least CIELAB distance between two series, as each kind of colour
/// blindness sees them: a difference anyone notices.
const APART: f64 = 10.;

/// Machado, Oliveira and Fernandes (2009) at full severity: protanopia,
/// deuteranopia and tritanopia, on linear RGB.
const BLINDNESS: [[[f64; 3]; 3]; 3] = [
    [
        [0.152_286, 1.052_583, -0.204_868],
        [0.114_503, 0.786_281, 0.099_216],
        [-0.003_882, -0.048_116, 1.051_998],
    ],
    [
        [0.367_322, 0.860_646, -0.227_968],
        [0.280_085, 0.672_501, 0.047_413],
        [-0.011_820, 0.042_940, 0.968_881],
    ],
    [
        [1.255_528, -0.076_749, -0.178_779],
        [-0.078_411, 0.930_809, 0.147_602],
        [0.004_733, 0.691_367, 0.303_900],
    ],
];

fn colors(look: Look, dark: bool) -> Map<String, Value> {
    let set: Value = serde_json::from_str(look.themes()).unwrap();
    let mode = if dark { "dark" } else { "light" };
    set["themes"]
        .as_array()
        .unwrap()
        .iter()
        .find(|theme| theme["mode"] == mode)
        .and_then(|theme| theme["colors"].as_object())
        .unwrap()
        .clone()
}

fn series(colors: &Map<String, Value>) -> Vec<u32> {
    (1..=5)
        .map(|n| hex_of(colors, &format!("chart.{n}")))
        .collect()
}

fn linear(color: u32) -> [f64; 3] {
    [16, 8, 0].map(|shift| {
        let channel = f64::from((color >> shift) & 0xff) / 255.;
        if channel <= 0.040_45 {
            channel / 12.92
        } else {
            ((channel + 0.055) / 1.055).powf(2.4)
        }
    })
}

fn lab([red, green, blue]: [f64; 3]) -> [f64; 3] {
    let x = (0.4124 * red + 0.3576 * green + 0.1805 * blue) / 0.950_47;
    let y = 0.2126 * red + 0.7152 * green + 0.0722 * blue;
    let z = (0.0193 * red + 0.1192 * green + 0.9505 * blue) / 1.088_83;
    let f = |t: f64| {
        if t > 0.008_856 {
            t.cbrt()
        } else {
            7.787 * t + 16. / 116.
        }
    };
    [
        116. * f(y) - 16.,
        500. * (f(x) - f(y)),
        200. * (f(y) - f(z)),
    ]
}

fn seen(matrix: &[[f64; 3]; 3], color: [f64; 3]) -> [f64; 3] {
    matrix.map(|row| (row[0] * color[0] + row[1] * color[1] + row[2] * color[2]).clamp(0., 1.))
}

fn distance(one: [f64; 3], other: [f64; 3]) -> f64 {
    let [l, a, b] = lab(one);
    let [l2, a2, b2] = lab(other);
    ((l - l2).powi(2) + (a - a2).powi(2) + (b - b2).powi(2)).sqrt()
}

#[test]
fn every_series_reads_on_every_surface_in_both_looks_and_modes() {
    for look in [Look::Concierge, Look::Ensemblr] {
        for dark in [false, true] {
            let colors = colors(look, dark);
            for color in series(&colors) {
                for surface in SURFACES {
                    let ratio = contrast(color, hex_of(&colors, surface));
                    assert!(
                        ratio >= 3.,
                        "{look:?} dark={dark}: #{color:06x} on {surface} is {ratio:.2}:1"
                    );
                }
            }
        }
    }
}

#[test]
fn the_series_stay_apart_for_every_kind_of_colour_blindness() {
    for dark in [false, true] {
        let series: Vec<[f64; 3]> = series(&colors(Look::Concierge, dark))
            .into_iter()
            .map(linear)
            .collect();
        let identity = [[1., 0., 0.], [0., 1., 0.], [0., 0., 1.]];
        for matrix in std::iter::once(&identity).chain(&BLINDNESS) {
            for (n, one) in series.iter().enumerate() {
                for other in &series[n + 1..] {
                    let apart = distance(seen(matrix, *one), seen(matrix, *other));
                    assert!(apart >= APART, "dark={dark}: two series {apart:.1} apart");
                }
            }
        }
    }
}

#[test]
fn both_looks_share_the_chart_colours() {
    for dark in [false, true] {
        assert_eq!(
            series(&colors(Look::Concierge, dark)),
            series(&colors(Look::Ensemblr, dark))
        );
    }
}
