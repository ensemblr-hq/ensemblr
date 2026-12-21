//! Where a chart's marks and ticks go in a plot area. Coordinates are a
//! renderer's: x grows rightwards and y downwards, in whatever unit the
//! area is given in.

use std::collections::HashMap;

use crate::spec::{ChartSpec, Datum, Mark, XKey};
use crate::ticks::{Axis, Moment, count};

/// The share of a band its bars leave empty, half on each side.
const BAND_PADDING: f64 = 0.2;

/// A rectangle.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Rect {
    /// Its left edge.
    pub x: f64,
    /// Its top edge.
    pub y: f64,
    /// Its width, never negative.
    pub width: f64,
    /// Its height, never negative.
    pub height: f64,
}

impl Rect {
    /// Its bottom edge.
    #[must_use]
    pub fn bottom(&self) -> f64 {
        self.y + self.height
    }
}

/// A point.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Position {
    /// Across.
    pub x: f64,
    /// Down.
    pub y: f64,
}

/// A tick placed on an axis.
#[derive(Debug, Clone, PartialEq)]
pub struct Tick {
    /// Across for an `x` tick, down for a `y` one.
    pub at: f64,
    /// Its label.
    pub label: String,
    /// The moment it names, for a renderer that writes it the way the
    /// system does. `None` keeps the label.
    pub moment: Option<Moment>,
}

/// The shape a line chart draws at each point of a series, so series tell
/// apart without their colours.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Marker {
    /// A filled circle.
    Circle,
    /// A filled square.
    Square,
    /// A filled triangle, point up.
    Triangle,
    /// A filled diamond.
    Diamond,
    /// A ring.
    Ring,
}

impl Marker {
    const ALL: [Self; 5] = [
        Self::Circle,
        Self::Square,
        Self::Triangle,
        Self::Diamond,
        Self::Ring,
    ];

    /// The marker of the series at `index`, repeating after five.
    #[must_use]
    pub fn of(index: usize) -> Self {
        Self::ALL
            .get(index % Self::ALL.len())
            .copied()
            .unwrap_or(Self::Circle)
    }
}

/// What one series draws.
#[derive(Debug, Clone, PartialEq)]
pub enum Shape {
    /// A bar per point.
    Bars(Vec<Rect>),
    /// A line through the points, in order across.
    Line(Vec<Position>),
    /// A line through the points, filled down to [`Plot::baseline`].
    Area(Vec<Position>),
    /// A dot per point.
    Points(Vec<Position>),
}

/// One series, placed.
#[derive(Debug, Clone, PartialEq)]
pub struct SeriesPlot {
    /// Its name, or `None` when the spec has no `color` field.
    pub name: Option<String>,
    /// Its index in [`ChartSpec::series_names`]: the palette colour it
    /// takes.
    pub index: usize,
    /// The marker a line chart draws at its points.
    pub marker: Marker,
    /// What it draws.
    pub shape: Shape,
}

/// A chart placed in a plot area.
#[derive(Debug, Clone, PartialEq)]
pub struct Plot {
    /// The area it was placed in.
    pub area: Rect,
    /// The ticks under the area, at their x.
    pub x_ticks: Vec<Tick>,
    /// The ticks left of the area, at their y, from the bottom up.
    pub y_ticks: Vec<Tick>,
    /// The y of zero, or of the axis' end nearest it: where bars start and
    /// areas fill down to.
    pub baseline: f64,
    /// The series, in [`ChartSpec::series_names`]' order.
    pub series: Vec<SeriesPlot>,
}

/// Places `spec` in `area`.
#[must_use]
pub fn plot(spec: &ChartSpec, area: Rect) -> Plot {
    let area = Rect {
        width: area.width.max(0.0),
        height: area.height.max(0.0),
        ..area
    };
    let y_axis = spec.y_axis();
    let y_at = |value: f64| area.bottom() - y_axis.fraction(value) * area.height;
    let baseline = y_at(0.0_f64.clamp(y_axis.min, y_axis.max));
    let y_ticks = y_axis
        .ticks
        .iter()
        .map(|tick| Tick {
            at: y_at(tick.value),
            label: tick.label.clone(),
            moment: tick.moment,
        })
        .collect();
    let across = Across::of(spec, area);
    let names = spec.series_names();
    // Each series' points, in one pass: the chart is placed on every paint.
    let index_of: HashMap<&Option<String>, usize> = names
        .iter()
        .enumerate()
        .map(|(index, name)| (name, index))
        .collect();
    let mut grouped: Vec<Vec<&Datum>> = vec![Vec::new(); names.len()];
    for point in &spec.points {
        if let Some(points) = index_of
            .get(&point.series)
            .and_then(|&index| grouped.get_mut(index))
        {
            points.push(point);
        }
    }
    let series = names
        .iter()
        .zip(&grouped)
        .enumerate()
        .map(|(index, (name, points))| SeriesPlot {
            name: name.clone(),
            index,
            marker: Marker::of(index),
            shape: shape(spec, names.len(), index, points, &across, &y_at, baseline),
        })
        .collect();
    Plot {
        area,
        x_ticks: across.ticks(),
        y_ticks,
        baseline,
        series,
    }
}

/// How `x` maps across the area.
enum Across<'a> {
    /// One band per distinct value.
    Bands {
        values: Vec<crate::XValue>,
        /// Each point's value's band, by its key.
        index: HashMap<XKey<'a>, usize>,
        left: f64,
        width: f64,
    },
    /// A number line.
    Line { axis: Axis, area: Rect },
}

impl<'a> Across<'a> {
    fn of(spec: &'a ChartSpec, area: Rect) -> Self {
        if let Some(axis) = spec.x_axis() {
            return Self::Line { axis, area };
        }
        let values = spec.bands();
        let index = {
            let band_of: HashMap<XKey<'_>, usize> = values
                .iter()
                .enumerate()
                .map(|(band, value)| (value.key(), band))
                .collect();
            spec.points
                .iter()
                .filter_map(|point| Some((point.x.key(), *band_of.get(&point.x.key())?)))
                .collect()
        };
        let width = area.width / count(values.len().max(1));
        Self::Bands {
            values,
            index,
            left: area.x,
            width,
        }
    }

    /// The middle of band `band`.
    fn band_middle(left: f64, width: f64, band: usize) -> f64 {
        left + (count(band) + 0.5) * width
    }

    /// Where `value` sits across: its band's middle, or its place on the
    /// line.
    fn at(&self, value: &crate::XValue) -> f64 {
        match self {
            Self::Bands {
                index, left, width, ..
            } => Self::band_middle(*left, *width, index.get(&value.key()).copied().unwrap_or(0)),
            Self::Line { axis, area } => {
                area.x + axis.fraction(value.position().unwrap_or(axis.min)) * area.width
            }
        }
    }

    fn ticks(&self) -> Vec<Tick> {
        match self {
            Self::Bands {
                values,
                left,
                width,
                ..
            } => values
                .iter()
                .enumerate()
                .map(|(band, value)| Tick {
                    at: Self::band_middle(*left, *width, band),
                    label: value.text(),
                    moment: value.moment(),
                })
                .collect(),
            Self::Line { axis, area } => axis
                .ticks
                .iter()
                .map(|tick| Tick {
                    at: area.x + axis.fraction(tick.value) * area.width,
                    label: tick.label.clone(),
                    moment: tick.moment,
                })
                .collect(),
        }
    }

    /// The width of one band, or of the narrowest gap between points on a
    /// line.
    fn band_width(&self) -> f64 {
        match self {
            Self::Bands { width, .. } => *width,
            Self::Line { area, .. } => area.width,
        }
    }
}

fn shape(
    spec: &ChartSpec,
    series_count: usize,
    index: usize,
    points: &[&Datum],
    across: &Across<'_>,
    y_at: &impl Fn(f64) -> f64,
    baseline: f64,
) -> Shape {
    let points = points.iter();
    if spec.mark == Mark::Bar {
        let group = across.band_width() * (1.0 - BAND_PADDING);
        let bar = group / count(series_count.max(1));
        let offset = -group / 2.0 + count(index) * bar;
        return Shape::Bars(
            points
                .map(|point| {
                    let top = y_at(point.y).min(baseline);
                    Rect {
                        x: across.at(&point.x) + offset,
                        y: top,
                        width: bar,
                        height: (y_at(point.y).max(baseline) - top).max(0.0),
                    }
                })
                .collect(),
        );
    }
    let mut placed: Vec<Position> = points
        .map(|point| Position {
            x: across.at(&point.x),
            y: y_at(point.y),
        })
        .collect();
    if spec.mark != Mark::Point {
        placed.sort_by(|a, b| a.x.total_cmp(&b.x));
    }
    match spec.mark {
        Mark::Line => Shape::Line(placed),
        Mark::Area => Shape::Area(placed),
        Mark::Point | Mark::Bar => Shape::Points(placed),
    }
}

#[cfg(test)]
mod tests {
    use super::{Marker, Moment, Rect, Shape, plot};
    use crate::parse;

    const AREA: Rect = Rect {
        x: 40.0,
        y: 10.0,
        width: 200.0,
        height: 100.0,
    };

    fn close(a: f64, b: f64) -> bool {
        (a - b).abs() < 1e-9
    }

    #[test]
    fn a_band_names_its_day_and_keeps_a_month_as_written() {
        let band_ticks = |first: &str, second: &str| {
            let spec = parse(&format!(
                r#"{{"mark":"bar","data":{{"values":[{{"d":"{first}","v":1}},{{"d":"{second}","v":2}}]}},
                "encoding":{{"x":{{"field":"d","type":"temporal"}},"y":{{"field":"v","type":"quantitative"}}}}}}"#
            ))
            .unwrap();
            plot(&spec, AREA).x_ticks
        };
        let day = chrono::NaiveDate::from_ymd_opt(2026, 3, 1).unwrap();
        assert_eq!(
            band_ticks("2026-03-01", "2026-03-02")[0].moment,
            Some(Moment::Day(day))
        );
        assert_eq!(band_ticks("2026-03", "2026-04")[0].moment, None);
    }

    #[test]
    fn bars_fill_their_band_less_its_padding_and_start_at_zero() {
        let spec = parse(
            r#"{"mark":"bar","data":{"values":[{"m":"Jan","s":50},{"m":"Feb","s":100}]},
            "encoding":{"x":{"field":"m","type":"ordinal"},"y":{"field":"s","type":"quantitative"}}}"#,
        )
        .unwrap();
        let placed = plot(&spec, AREA);
        let Shape::Bars(bars) = &placed.series[0].shape else {
            panic!("{placed:?}");
        };
        // Two bands of 100, each bar 80 wide in the middle of its band.
        assert!(
            close(bars[0].x, 50.0) && close(bars[0].width, 80.0),
            "{bars:?}"
        );
        assert!(close(bars[1].x, 150.0), "{bars:?}");
        assert!(close(placed.baseline, AREA.bottom()), "{placed:?}");
        assert!(
            close(bars[1].y, AREA.y) && close(bars[1].height, 100.0),
            "{bars:?}"
        );
        let labels: Vec<&str> = placed
            .x_ticks
            .iter()
            .map(|tick| tick.label.as_str())
            .collect();
        assert_eq!(labels, ["Jan", "Feb"]);
    }

    #[test]
    fn series_split_a_band_side_by_side_in_the_order_they_first_appear() {
        let spec = parse(
            r#"{"mark":"bar","data":{"values":[
                {"m":"Jan","s":1,"v":"B"},{"m":"Jan","s":2,"v":"A"},{"m":"Feb","s":3,"v":"B"}]},
            "encoding":{"x":{"field":"m","type":"nominal"},"y":{"field":"s","type":"quantitative"},
            "color":{"field":"v"}}}"#,
        )
        .unwrap();
        let placed = plot(&spec, AREA);
        let names: Vec<Option<&str>> = placed.series.iter().map(|s| s.name.as_deref()).collect();
        assert_eq!(names, [Some("B"), Some("A")]);
        let (Shape::Bars(b), Shape::Bars(a)) = (&placed.series[0].shape, &placed.series[1].shape)
        else {
            panic!("{placed:?}");
        };
        assert_eq!((b.len(), a.len()), (2, 1));
        assert!(
            close(b[0].width, 40.0) && close(a[0].x, b[0].x + 40.0),
            "{b:?} {a:?}"
        );
    }

    #[test]
    fn a_line_runs_across_in_x_order_with_a_marker_per_series() {
        let spec = parse(
            r#"{"mark":"line","data":{"values":[
                {"t":10,"v":0,"k":"a"},{"t":0,"v":10,"k":"a"},{"t":5,"v":5,"k":"b"}]},
            "encoding":{"x":{"field":"t","type":"quantitative"},"y":{"field":"v","type":"quantitative"},
            "color":{"field":"k"}}}"#,
        )
        .unwrap();
        let placed = plot(&spec, AREA);
        let Shape::Line(line) = &placed.series[0].shape else {
            panic!("{placed:?}");
        };
        assert!(
            close(line[0].x, AREA.x) && close(line[1].x, AREA.x + AREA.width),
            "{line:?}"
        );
        assert!(close(line[0].y, AREA.y), "{line:?}");
        assert_eq!(
            [placed.series[0].marker, placed.series[1].marker],
            [Marker::Circle, Marker::Square]
        );
    }

    #[test]
    fn negative_bars_hang_from_zero() {
        let spec = parse(
            r#"{"mark":"bar","data":{"values":[{"m":"a","s":-5},{"m":"b","s":5}]},
            "encoding":{"x":{"field":"m","type":"nominal"},"y":{"field":"s","type":"quantitative"}}}"#,
        )
        .unwrap();
        let placed = plot(&spec, AREA);
        let Shape::Bars(bars) = &placed.series[0].shape else {
            panic!("{placed:?}");
        };
        assert!(close(bars[0].y, placed.baseline), "{bars:?}");
        assert!(
            close(bars[1].y + bars[1].height, placed.baseline),
            "{bars:?}"
        );
    }

    #[test]
    fn a_zero_sized_area_places_nothing_outside_it() {
        let spec = parse(
            r#"{"mark":"point","data":{"values":[{"m":"a","s":1}]},
            "encoding":{"x":{"field":"m","type":"nominal"},"y":{"field":"s","type":"quantitative"}}}"#,
        )
        .unwrap();
        let placed = plot(
            &spec,
            Rect {
                width: -5.0,
                height: 0.0,
                ..AREA
            },
        );
        let Shape::Points(points) = &placed.series[0].shape else {
            panic!("{placed:?}");
        };
        assert!(
            points.iter().all(|p| p.x.is_finite() && p.y.is_finite()),
            "{points:?}"
        );
    }

    #[test]
    fn a_subnormal_span_places_finite_points_without_panicking() {
        let spec = parse(
            r#"{"mark":"bar","data":{"values":[{"m":"a","s":0},{"m":"b","s":2e-323}]},
            "encoding":{"x":{"field":"m","type":"nominal"},"y":{"field":"s","type":"quantitative"}}}"#,
        )
        .unwrap();
        let placed = plot(&spec, AREA);
        assert!(placed.baseline.is_finite(), "{placed:?}");
        assert!(placed.y_ticks.len() >= 2, "{placed:?}");
        let Shape::Bars(bars) = &placed.series[0].shape else {
            panic!("{placed:?}");
        };
        assert!(
            bars.iter()
                .all(|bar| bar.y.is_finite() && bar.height.is_finite()),
            "{bars:?}"
        );
    }
}
