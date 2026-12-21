//! A chart's drawing: [`draw`] lays a spec out in a box as plain marks and
//! labels, and [`paint`] paints them in GPUI in the theme's chart colours.
//! The arithmetic is `ensemblr_chart`'s; this places the axes' labels on
//! the type ramp around its plot area.

use ensemblr_chart::{ChartSpec, Marker, Moment, Rect, Shape};
use gpui::{
    App, Bounds, Font, Hsla, PathBuilder, Pixels, SharedString, TextAlign, TextRun, Window, fill,
    point, px, size,
};

use crate::clock;
use crate::type_ramp::SMALL;

/// How tall a chart's plot is, its axes' labels in it.
pub(crate) const HEIGHT: f32 = 240.;
/// The room between a label and the plot area.
const GAP: f32 = 8.;
/// The least room between two labels under the plot.
const LABEL_ROOM: f32 = 8.;
/// A marker's half width.
pub(crate) const MARKER: f32 = 4.;
/// A line's width.
const LINE: f32 = 2.;

/// Where a label sits against its point.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Anchor {
    /// Its right edge at the point: a `y` tick's label.
    Right,
    /// Its middle at the point: an `x` tick's label.
    Middle,
}

/// A label, its top at `y`.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Label {
    pub text: String,
    pub x: f32,
    pub y: f32,
    pub anchor: Anchor,
}

/// One thing a series draws, in px.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Mark {
    /// A bar.
    Bar {
        series: usize,
        bounds: (f32, f32, f32, f32),
    },
    /// A line through points.
    Line {
        series: usize,
        points: Vec<(f32, f32)>,
    },
    /// The fill under a line, down to `baseline`.
    Area {
        series: usize,
        points: Vec<(f32, f32)>,
        baseline: f32,
    },
    /// A point's marker.
    Dot {
        series: usize,
        at: (f32, f32),
        marker: Marker,
    },
}

/// The text of `tick`: the moment it names written the way the system
/// writes dates and times, or its label when it names none.
fn tick_text(tick: &ensemblr_chart::Tick) -> String {
    match tick.moment {
        Some(Moment::Day(day)) => clock::date(day),
        Some(Moment::DayAndTime(at)) => clock::date_time(at),
        Some(Moment::Time(at)) => clock::time(at),
        Some(Moment::Seconds(at)) => clock::time_with_seconds(at),
        None => tick.label.clone(),
    }
}

/// A chart laid out in its box.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Drawing {
    /// The plot area's left and right.
    pub left: f32,
    pub right: f32,
    /// The gridlines' heights, one per `y` tick.
    pub grid: Vec<f32>,
    /// Where bars start and areas fill down to.
    pub baseline: f32,
    pub labels: Vec<Label>,
    pub marks: Vec<Mark>,
}

/// `spec` laid out in the box at `(x, y)` of `(width, height)`, `measure`
/// giving a label's width.
///
/// An `x` label that would touch the one before it is left out. A tick that
/// sits inside the last kept label and its room can't fit, so it is skipped
/// before its text is written; the other ticks are written and measured, and
/// the clock reuses its formatter between them (see [`crate::clock`]), which
/// is what keeps a bar chart's thousand ticks cheap at every paint.
pub(crate) fn draw(
    spec: &ChartSpec,
    (x, y, width, height): (f32, f32, f32, f32),
    measure: &dyn Fn(&str) -> f32,
) -> Drawing {
    let line = SMALL.line;
    let label_width = spec
        .y_axis()
        .ticks
        .iter()
        .map(|tick| measure(&tick.label))
        .fold(0., f32::max);
    let left = x + label_width + GAP;
    let top = y + line / 2.;
    let area = Rect {
        x: f64::from(left),
        y: f64::from(top),
        width: f64::from((x + width - line / 2. - left).max(0.)),
        height: f64::from((y + height - line - GAP - top).max(0.)),
    };
    let plot = ensemblr_chart::plot(spec, area);
    let bottom = narrow(area.bottom());
    let mut labels: Vec<Label> = plot
        .y_ticks
        .iter()
        .map(|tick| Label {
            text: tick.label.clone(),
            x: left - GAP,
            y: narrow(tick.at) - line / 2.,
            anchor: Anchor::Right,
        })
        .collect();
    let mut kept_right = f32::MIN;
    for tick in &plot.x_ticks {
        let at = narrow(tick.at);
        if at < kept_right + LABEL_ROOM {
            continue;
        }
        let text = tick_text(tick);
        let half = measure(&text) / 2.;
        if at - half < kept_right + LABEL_ROOM {
            continue;
        }
        kept_right = at + half;
        labels.push(Label {
            text,
            x: at,
            y: bottom + GAP / 2.,
            anchor: Anchor::Middle,
        });
    }
    let baseline = narrow(plot.baseline);
    let marks = plot
        .series
        .iter()
        .flat_map(|series| marks(series.index, series.marker, &series.shape, baseline))
        .collect();
    Drawing {
        left,
        right: narrow(area.x + area.width),
        grid: plot.y_ticks.iter().map(|tick| narrow(tick.at)).collect(),
        baseline,
        labels,
        marks,
    }
}

/// What the series at `index` draws for `shape`: a line chart's points get
/// the series' marker, so series tell apart without colour.
fn marks(index: usize, marker: Marker, shape: &Shape, baseline: f32) -> Vec<Mark> {
    let points = |positions: &[ensemblr_chart::Position]| -> Vec<(f32, f32)> {
        positions
            .iter()
            .map(|at| (narrow(at.x), narrow(at.y)))
            .collect()
    };
    let dots = |points: &[(f32, f32)]| {
        points
            .iter()
            .map(|&at| Mark::Dot {
                series: index,
                at,
                marker,
            })
            .collect::<Vec<_>>()
    };
    match shape {
        Shape::Bars(rects) => rects
            .iter()
            .map(|rect| Mark::Bar {
                series: index,
                bounds: (
                    narrow(rect.x),
                    narrow(rect.y),
                    narrow(rect.width),
                    narrow(rect.height),
                ),
            })
            .collect(),
        Shape::Line(positions) => {
            let points = points(positions);
            let mut marks = vec![Mark::Line {
                series: index,
                points: points.clone(),
            }];
            marks.extend(dots(&points));
            marks
        }
        Shape::Area(positions) => {
            let points = points(positions);
            vec![
                Mark::Area {
                    series: index,
                    points: points.clone(),
                    baseline,
                },
                Mark::Line {
                    series: index,
                    points,
                },
            ]
        }
        Shape::Points(positions) => dots(&points(positions)),
    }
}

/// `value` in px.
#[expect(
    clippy::cast_possible_truncation,
    reason = "a chart's coordinates are window pixels, far inside f32"
)]
const fn narrow(value: f64) -> f32 {
    value as f32
}

/// The colours a chart paints in.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Colors {
    /// Labels.
    pub text: Hsla,
    /// Gridlines.
    pub grid: Hsla,
    /// The baseline.
    pub axis: Hsla,
    /// What a ring's middle is filled with.
    pub surface: Hsla,
    /// The series, repeating past the fifth.
    pub series: [Hsla; 5],
}

impl Colors {
    /// The colour of the series at `index`.
    pub(crate) fn series(&self, index: usize) -> Hsla {
        self.series
            .get(index % self.series.len())
            .copied()
            .unwrap_or(self.text)
    }
}

/// Paints `drawing`, its labels in `font`.
pub(crate) fn paint(
    drawing: &Drawing,
    colors: &Colors,
    font: &Font,
    window: &mut Window,
    cx: &mut App,
) {
    for &at in &drawing.grid {
        window.paint_quad(fill(
            Bounds::new(
                point(px(drawing.left), px(at)),
                size(px(drawing.right - drawing.left), px(1.)),
            ),
            colors.grid,
        ));
    }
    window.paint_quad(fill(
        Bounds::new(
            point(px(drawing.left), px(drawing.baseline)),
            size(px(drawing.right - drawing.left), px(1.)),
        ),
        colors.axis,
    ));
    for mark in &drawing.marks {
        paint_mark(mark, colors, window);
    }
    for label in &drawing.labels {
        let shaped = shape(&label.text, font, colors.text, window);
        let width = f32::from(shaped.width);
        let x = match label.anchor {
            Anchor::Right => label.x - width,
            Anchor::Middle => label.x - width / 2.,
        };
        let _painted = shaped.paint(
            point(px(x), px(label.y)),
            px(SMALL.line),
            TextAlign::Left,
            None,
            window,
            cx,
        );
    }
}

/// `text` shaped on the ramp's small step.
pub(crate) fn shape(text: &str, font: &Font, color: Hsla, window: &Window) -> gpui::ShapedLine {
    let run = TextRun {
        len: text.len(),
        font: font.clone(),
        color,
        background_color: None,
        underline: None,
        strikethrough: None,
    };
    window.text_system().shape_line(
        SharedString::from(text.to_owned()),
        px(SMALL.size),
        &[run],
        None,
    )
}

fn paint_mark(mark: &Mark, colors: &Colors, window: &mut Window) {
    match mark {
        Mark::Bar { series, bounds } => {
            let (x, y, width, height) = *bounds;
            window.paint_quad(fill(
                Bounds::new(point(px(x), px(y)), size(px(width), px(height))),
                colors.series(*series),
            ));
        }
        Mark::Line { series, points } => {
            let mut path = PathBuilder::stroke(px(LINE));
            trace(&mut path, points);
            if let Ok(path) = path.build() {
                window.paint_path(path, colors.series(*series));
            }
        }
        Mark::Area {
            series,
            points,
            baseline,
        } => {
            let (Some(first), Some(last)) = (points.first(), points.last()) else {
                return;
            };
            let mut path = PathBuilder::fill();
            path.move_to(point(px(first.0), px(*baseline)));
            for &(x, y) in points {
                path.line_to(point(px(x), px(y)));
            }
            path.line_to(point(px(last.0), px(*baseline)));
            path.close();
            if let Ok(path) = path.build() {
                window.paint_path(path, colors.series(*series).opacity(0.25));
            }
        }
        Mark::Dot { series, at, marker } => {
            paint_marker(*marker, *at, colors.series(*series), colors.surface, window);
        }
    }
}

/// A polyline through `points`.
fn trace(path: &mut PathBuilder, points: &[(f32, f32)]) {
    let mut points = points.iter();
    if let Some(&(x, y)) = points.next() {
        path.move_to(point(px(x), px(y)));
    }
    for &(x, y) in points {
        path.line_to(point(px(x), px(y)));
    }
}

/// `marker` at `(x, y)` in `color`; a ring's middle in `surface`.
pub(crate) fn paint_marker(
    marker: Marker,
    (x, y): (f32, f32),
    color: Hsla,
    surface: Hsla,
    window: &mut Window,
) {
    let square = |half: f32| {
        Bounds::new(
            point(px(x - half), px(y - half)),
            size(px(2. * half), px(2. * half)),
        )
    };
    match marker {
        Marker::Circle => window.paint_quad(fill(square(MARKER), color).corner_radii(px(MARKER))),
        Marker::Square => window.paint_quad(fill(square(MARKER - 0.5), color)),
        Marker::Ring => {
            window.paint_quad(fill(square(MARKER), color).corner_radii(px(MARKER)));
            window.paint_quad(fill(square(MARKER - 2.), surface).corner_radii(px(MARKER - 2.)));
        }
        Marker::Triangle => polygon(
            &[
                (x, y - MARKER - 1.),
                (x + MARKER + 1., y + MARKER),
                (x - MARKER - 1., y + MARKER),
            ],
            color,
            window,
        ),
        Marker::Diamond => polygon(
            &[
                (x, y - MARKER - 1.),
                (x + MARKER + 1., y),
                (x, y + MARKER + 1.),
                (x - MARKER - 1., y),
            ],
            color,
            window,
        ),
    }
}

fn polygon(points: &[(f32, f32)], color: Hsla, window: &mut Window) {
    let mut path = PathBuilder::fill();
    trace(&mut path, points);
    path.close();
    if let Ok(path) = path.build() {
        window.paint_path(path, color);
    }
}

/// The px of `bounds`, as [`draw`] takes them.
pub(crate) fn frame(bounds: Bounds<Pixels>) -> (f32, f32, f32, f32) {
    (
        f32::from(bounds.origin.x),
        f32::from(bounds.origin.y),
        f32::from(bounds.size.width),
        f32::from(bounds.size.height),
    )
}
