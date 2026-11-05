//! A chart as an SVG, for a page: Concierge's Published copy (ADR 0132).
//! The palette is passed in, so the crate knows no theme.

use std::fmt::Write as _;

use crate::layout::{Marker, Plot, Position, Rect, Shape, plot};
use crate::spec::ChartSpec;
use crate::ticks::count;

/// The size of every label, in the SVG's units.
const FONT_SIZE: f64 = 12.0;
/// About how wide a label's character is at [`FONT_SIZE`].
const CHAR_WIDTH: f64 = 7.0;
/// The height of a line of labels.
const LINE: f64 = 18.0;
/// The radius of a point and of a line's markers.
const DOT: f64 = 3.5;

/// The colours an SVG chart is drawn in, as CSS colours. `currentColor`
/// works for `text` only where the SVG is inline: one shown in an `<img>`
/// can't read the page's colours, so it carries its own for dark mode.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Palette {
    /// Titles, labels and, faded, the gridlines.
    pub text: String,
    /// What `text` becomes when the viewer prefers dark, or `None` to keep
    /// it.
    pub text_dark: Option<String>,
    /// The series, in order; it repeats past its end. Empty draws every
    /// series in `text`.
    pub series: Vec<String>,
}

impl Palette {
    fn series(&self, index: usize) -> &str {
        match self.series.len() {
            0 => "currentColor",
            len => self
                .series
                .get(index % len)
                .map_or("currentColor", String::as_str),
        }
    }
}

/// `spec` as a standalone SVG `width` by `height`, its title, axes, marks
/// and, with more than one series, a legend under it.
#[must_use]
pub fn to_svg(spec: &ChartSpec, palette: &Palette, width: f64, height: f64) -> String {
    let (width, height) = (width.max(1.0), height.max(1.0));
    let names = spec.series_names();
    let legend = names.len() > 1;
    let top = if spec.title.is_some() {
        LINE + 8.0
    } else {
        8.0
    };
    let widest = spec
        .y_axis()
        .ticks
        .iter()
        .map(|tick| tick.label.chars().count())
        .max()
        .unwrap_or(1);
    let left = LINE + count(widest) * CHAR_WIDTH + 8.0;
    let bottom = LINE * 2.0 + 4.0 + if legend { LINE + 4.0 } else { 0.0 };
    let area = Rect {
        x: left,
        y: top,
        width: (width - left - 12.0).max(0.0),
        height: (height - top - bottom).max(0.0),
    };
    let placed = plot(spec, area);
    let mut svg = String::new();
    let label = spec.title.as_deref().unwrap_or("Chart");
    let _ = write!(
        svg,
        r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {width:.1} {height:.1}" width="{width:.1}" height="{height:.1}" role="img" aria-label="{}" font-family="system-ui, sans-serif" font-size="{FONT_SIZE}" color="{}" fill="currentColor">"#,
        escape(label),
        escape(&palette.text),
    );
    let _ = write!(svg, "<title>{}</title>", escape(label));
    if let Some(dark) = &palette.text_dark {
        // A rule wins over the `color` attribute.
        let _ = write!(
            svg,
            "<style>@media (prefers-color-scheme: dark){{svg{{color:{}}}}}</style>",
            escape(dark)
        );
    }
    if let Some(title) = &spec.title {
        let _ = write!(
            svg,
            r#"<text x="{left:.1}" y="{:.1}" font-weight="600">{}</text>"#,
            LINE - 2.0,
            escape(title)
        );
    }
    axes(&mut svg, spec, &placed);
    for series in &placed.series {
        let colour = escape(palette.series(series.index));
        marks(
            &mut svg,
            &series.shape,
            series.marker,
            &colour,
            placed.baseline,
        );
    }
    if legend {
        legend_row(&mut svg, &names, palette, left, height - LINE / 2.0);
    }
    svg.push_str("</svg>");
    svg
}

/// The gridlines, the tick labels and the axis titles.
fn axes(svg: &mut String, spec: &ChartSpec, placed: &Plot) {
    let area = placed.area;
    for tick in &placed.y_ticks {
        let _ = write!(
            svg,
            r#"<line x1="{:.1}" y1="{at:.1}" x2="{:.1}" y2="{at:.1}" stroke="currentColor" stroke-opacity="0.15"/><text x="{:.1}" y="{:.1}" text-anchor="end" fill-opacity="0.7">{}</text>"#,
            area.x,
            area.x + area.width,
            area.x - 6.0,
            tick.at + FONT_SIZE / 3.0,
            escape(&tick.label),
            at = tick.at,
        );
    }
    // Labels too close to read are thinned to every n-th.
    let widest = placed
        .x_ticks
        .iter()
        .map(|tick| tick.label.chars().count())
        .max()
        .unwrap_or(1);
    let spacing = match placed.x_ticks.as_slice() {
        [first, second, ..] => (second.at - first.at).abs(),
        _ => area.width,
    };
    let stride = stride(count(widest) * CHAR_WIDTH + 6.0, spacing);
    for (index, tick) in placed.x_ticks.iter().enumerate() {
        if index % stride != 0 {
            continue;
        }
        let _ = write!(
            svg,
            r#"<text x="{:.1}" y="{:.1}" text-anchor="middle" fill-opacity="0.7">{}</text>"#,
            tick.at,
            area.bottom() + LINE - 4.0,
            escape(&tick.label)
        );
    }
    let _ = write!(
        svg,
        r#"<text x="{:.1}" y="{:.1}" text-anchor="middle">{}</text>"#,
        area.x + area.width / 2.0,
        area.bottom() + LINE * 2.0 - 2.0,
        escape(&spec.x.label())
    );
    let middle = area.y + area.height / 2.0;
    let _ = write!(
        svg,
        r#"<text x="{:.1}" y="{middle:.1}" text-anchor="middle" transform="rotate(-90 {:.1} {middle:.1})">{}</text>"#,
        LINE - 4.0,
        LINE - 4.0,
        escape(&spec.y.label())
    );
}

/// Every how many labels one shows, so labels `needed` wide fit `spacing`
/// apart.
fn stride(needed: f64, spacing: f64) -> usize {
    if spacing <= 0.0 || needed <= spacing {
        return 1;
    }
    (1..=1_000)
        .find(|n| count(*n) * spacing >= needed)
        .unwrap_or(1_000)
}

fn marks(svg: &mut String, shape: &Shape, marker: Marker, colour: &str, baseline: f64) {
    match shape {
        Shape::Bars(bars) => {
            for bar in bars {
                let _ = write!(
                    svg,
                    r#"<rect x="{:.1}" y="{:.1}" width="{:.1}" height="{:.1}" rx="2" fill="{colour}"/>"#,
                    bar.x, bar.y, bar.width, bar.height
                );
            }
        }
        Shape::Line(points) => {
            line(svg, points, colour);
            for point in points {
                dot(svg, *point, marker, colour);
            }
        }
        Shape::Area(points) => {
            if let (Some(first), Some(last)) = (points.first(), points.last()) {
                let _ = write!(
                    svg,
                    r#"<polygon points="{:.1},{baseline:.1} {} {:.1},{baseline:.1}" fill="{colour}" fill-opacity="0.25"/>"#,
                    first.x,
                    coordinates(points),
                    last.x,
                );
            }
            line(svg, points, colour);
        }
        Shape::Points(points) => {
            for point in points {
                dot(svg, *point, Marker::Circle, colour);
            }
        }
    }
}

fn coordinates(points: &[Position]) -> String {
    points
        .iter()
        .map(|point| format!("{:.1},{:.1}", point.x, point.y))
        .collect::<Vec<_>>()
        .join(" ")
}

fn line(svg: &mut String, points: &[Position], colour: &str) {
    let _ = write!(
        svg,
        r#"<polyline points="{}" fill="none" stroke="{colour}" stroke-width="2" stroke-linejoin="round"/>"#,
        coordinates(points)
    );
}

fn dot(svg: &mut String, at: Position, marker: Marker, colour: &str) {
    let (x, y, r) = (at.x, at.y, DOT);
    let _ = match marker {
        Marker::Circle => write!(
            svg,
            r#"<circle cx="{x:.1}" cy="{y:.1}" r="{r}" fill="{colour}"/>"#
        ),
        Marker::Ring => write!(
            svg,
            r#"<circle cx="{x:.1}" cy="{y:.1}" r="{r}" fill="none" stroke="{colour}" stroke-width="1.5"/>"#
        ),
        Marker::Square => write!(
            svg,
            r#"<rect x="{:.1}" y="{:.1}" width="{:.1}" height="{:.1}" fill="{colour}"/>"#,
            x - r,
            y - r,
            r * 2.0,
            r * 2.0
        ),
        Marker::Triangle => write!(
            svg,
            r#"<polygon points="{x:.1},{:.1} {:.1},{:.1} {:.1},{:.1}" fill="{colour}"/>"#,
            y - r,
            x + r,
            y + r,
            x - r,
            y + r
        ),
        Marker::Diamond => write!(
            svg,
            r#"<polygon points="{x:.1},{:.1} {:.1},{y:.1} {x:.1},{:.1} {:.1},{y:.1}" fill="{colour}"/>"#,
            y - r,
            x + r,
            y + r,
            x - r
        ),
    };
}

fn legend_row(svg: &mut String, names: &[Option<String>], palette: &Palette, left: f64, y: f64) {
    let mut x = left;
    for (index, name) in names.iter().enumerate() {
        let name = name.as_deref().unwrap_or("");
        let _ = write!(
            svg,
            r#"<rect x="{x:.1}" y="{:.1}" width="10" height="10" rx="2" fill="{}"/><text x="{:.1}" y="{y:.1}">{}</text>"#,
            y - 9.0,
            escape(palette.series(index)),
            x + 14.0,
            escape(name)
        );
        x += 14.0 + count(name.chars().count()) * CHAR_WIDTH + 16.0;
    }
}

/// `text` safe inside an element or a double-quoted attribute.
fn escape(text: &str) -> String {
    let mut escaped = String::with_capacity(text.len());
    for character in text.chars() {
        match character {
            '&' => escaped.push_str("&amp;"),
            '<' => escaped.push_str("&lt;"),
            '>' => escaped.push_str("&gt;"),
            '"' => escaped.push_str("&quot;"),
            '\'' => escaped.push_str("&#39;"),
            other => escaped.push(other),
        }
    }
    escaped
}

#[cfg(test)]
mod tests {
    use super::{Palette, to_svg};
    use crate::parse;

    fn palette() -> Palette {
        Palette {
            text: "#333".to_owned(),
            text_dark: None,
            series: vec!["#0072B2".to_owned(), "#E69F00".to_owned()],
        }
    }

    #[test]
    fn a_bar_chart_draws_as_this_svg() {
        let spec = parse(
            r#"{"mark":"bar","title":"Spend","data":{"values":[{"m":"Jan","s":50},{"m":"Feb","s":100}]},
            "encoding":{"x":{"field":"m","type":"ordinal","title":"Month"},
            "y":{"field":"s","type":"quantitative","unit":"€"}}}"#,
        )
        .unwrap();
        let expected = concat!(
            r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 300.0 200.0" width="300.0" height="200.0" role="img" aria-label="Spend" font-family="system-ui, sans-serif" font-size="12" color="#333" fill="currentColor">"##,
            "<title>Spend</title>",
            r#"<text x="47.0" y="16.0" font-weight="600">Spend</text>"#,
            r#"<line x1="47.0" y1="160.0" x2="288.0" y2="160.0" stroke="currentColor" stroke-opacity="0.15"/><text x="41.0" y="164.0" text-anchor="end" fill-opacity="0.7">0</text>"#,
            r#"<line x1="47.0" y1="133.2" x2="288.0" y2="133.2" stroke="currentColor" stroke-opacity="0.15"/><text x="41.0" y="137.2" text-anchor="end" fill-opacity="0.7">20</text>"#,
            r#"<line x1="47.0" y1="106.4" x2="288.0" y2="106.4" stroke="currentColor" stroke-opacity="0.15"/><text x="41.0" y="110.4" text-anchor="end" fill-opacity="0.7">40</text>"#,
            r#"<line x1="47.0" y1="79.6" x2="288.0" y2="79.6" stroke="currentColor" stroke-opacity="0.15"/><text x="41.0" y="83.6" text-anchor="end" fill-opacity="0.7">60</text>"#,
            r#"<line x1="47.0" y1="52.8" x2="288.0" y2="52.8" stroke="currentColor" stroke-opacity="0.15"/><text x="41.0" y="56.8" text-anchor="end" fill-opacity="0.7">80</text>"#,
            r#"<line x1="47.0" y1="26.0" x2="288.0" y2="26.0" stroke="currentColor" stroke-opacity="0.15"/><text x="41.0" y="30.0" text-anchor="end" fill-opacity="0.7">100</text>"#,
            r#"<text x="107.2" y="174.0" text-anchor="middle" fill-opacity="0.7">Jan</text>"#,
            r#"<text x="227.8" y="174.0" text-anchor="middle" fill-opacity="0.7">Feb</text>"#,
            r#"<text x="167.5" y="194.0" text-anchor="middle">Month</text>"#,
            r#"<text x="14.0" y="93.0" text-anchor="middle" transform="rotate(-90 14.0 93.0)">s (€)</text>"#,
            r##"<rect x="59.0" y="93.0" width="96.4" height="67.0" rx="2" fill="#0072B2"/>"##,
            r##"<rect x="179.6" y="26.0" width="96.4" height="134.0" rx="2" fill="#0072B2"/>"##,
            "</svg>",
        );
        assert_eq!(to_svg(&spec, &palette(), 300.0, 200.0), expected);
    }

    #[test]
    fn a_dark_text_colour_follows_the_viewers_preference() {
        let spec = parse(
            r#"{"mark":"point","data":{"values":[{"a":"x","b":1}]},
            "encoding":{"x":{"field":"a","type":"nominal"},"y":{"field":"b","type":"quantitative"}}}"#,
        )
        .unwrap();
        let palette = Palette {
            text_dark: Some("#eee".to_owned()),
            ..palette()
        };
        let svg = to_svg(&spec, &palette, 300.0, 200.0);
        assert!(
            svg.contains("<style>@media (prefers-color-scheme: dark){svg{color:#eee}}</style>"),
            "{svg}"
        );
    }

    #[test]
    fn text_from_the_spec_is_escaped() {
        let spec = parse(
            r#"{"mark":"point","title":"<script>&","data":{"values":[{"a":"\"x\"","b":1}]},
            "encoding":{"x":{"field":"a","type":"nominal"},"y":{"field":"b","type":"quantitative"}}}"#,
        )
        .unwrap();
        let svg = to_svg(&spec, &palette(), 300.0, 200.0);
        assert!(!svg.contains("<script>"), "{svg}");
        assert!(svg.contains("&lt;script&gt;&amp;"), "{svg}");
        assert!(svg.contains("&quot;x&quot;"), "{svg}");
    }

    #[test]
    fn more_than_one_series_gets_a_legend_and_a_marker_each() {
        let spec = parse(
            r#"{"mark":"line","data":{"values":[
                {"t":1,"v":1,"k":"a"},{"t":2,"v":2,"k":"a"},{"t":1,"v":2,"k":"b"},{"t":2,"v":3,"k":"b"}]},
            "encoding":{"x":{"field":"t","type":"quantitative"},"y":{"field":"v","type":"quantitative"},
            "color":{"field":"k"}}}"#,
        )
        .unwrap();
        let svg = to_svg(&spec, &palette(), 300.0, 200.0);
        assert!(
            svg.contains(">a</text>") && svg.contains(">b</text>"),
            "{svg}"
        );
        assert!(svg.contains("<circle") && svg.contains("<rect x="), "{svg}");
        assert!(svg.contains("#E69F00"), "{svg}");
    }
}
