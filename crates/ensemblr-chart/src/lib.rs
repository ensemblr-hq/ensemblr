//! The chart an answer draws from a fenced `chart` block (ADR 0132): a
//! small subset of Vega-Lite, parsed, laid out and written down here with
//! no GPUI and no I/O, so `ensemblr-ui`'s renderer and Concierge's
//! Published copy draw the same chart.
//!
//! The order a renderer calls it in:
//!
//! 1. [`parse`] the block's text. An [`Err`] means the block shows as code
//!    with "Couldn't draw this chart." under it.
//! 2. Measure the labels of [`ChartSpec::y_axis`] to choose the plot area,
//!    then [`plot`] the spec into it: ticks, bars, lines and points in
//!    that area's coordinates, y growing downwards.
//! 3. Colour each [`SeriesPlot`] by its `index` in the palette, and give a
//!    line's points its [`Marker`]. More than one series gets a legend from
//!    [`ChartSpec::series_names`].
//! 4. *View data* shows [`ChartSpec::table`]; *Copy* copies [`to_tsv`].
//!
//! [`to_svg`] does all of that for a page. Widening the spec means
//! changing [`parse`], [`INSTRUCTIONS`] and `docs/timeline.md` together.

mod error;
mod layout;
mod spec;
mod svg;
mod table;
mod ticks;

pub use error::{Channel, ChartError};
pub use layout::{Marker, Plot, Position, Rect, SeriesPlot, Shape, Tick, plot};
pub use spec::{ChartSpec, Datum, Encoding, FieldType, MAX_POINTS, Mark, XValue, parse};
pub use svg::{Palette, to_svg};
pub use table::{Table, to_tsv};
pub use ticks::{Axis, AxisTick, Moment, format_number, nice_ticks};

/// The language of a fenced block that holds a chart.
pub const LANGUAGE: &str = "chart";

/// The one line each app's daemon adds to the extra system prompt it gives
/// a Task or Session, so the agent knows the format (ADR 0001, 0132).
pub const INSTRUCTIONS: &str = "To show numbers as a chart, write a fenced code block whose \
     language is `chart`, holding a JSON object: `mark` (`bar`, `line`, `area` or `point`), \
     `data.values` (an array of flat objects, at most 1,000), an optional `title`, and \
     `encoding` with `x` and `y`, each a `field`, a `type` (`nominal`, `ordinal`, \
     `quantitative` or `temporal`) and an optional `title`, `y` quantitative and with an \
     optional `unit`, and an optional `color` `field` that splits the data into series.";
