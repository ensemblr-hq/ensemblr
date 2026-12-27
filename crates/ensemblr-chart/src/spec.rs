//! The spec a `chart` block holds and its parser. Keys outside the subset
//! are ignored; what the subset needs and is wrong is a [`ChartError`].

use std::collections::HashSet;

use chrono::{DateTime, NaiveDate, NaiveDateTime, Timelike as _};
use serde_json::{Map, Value};

use crate::error::{Channel, ChartError};
use crate::ticks::Moment;

/// The most points a spec may hold.
pub const MAX_POINTS: usize = 1_000;

/// How the points are drawn.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mark {
    /// A bar per point, from zero.
    Bar,
    /// A line through each series' points.
    Line,
    /// A line filled down to zero.
    Area,
    /// A dot per point.
    Point,
}

impl Mark {
    fn from_word(word: &str) -> Option<Self> {
        Some(match word {
            "bar" => Self::Bar,
            "line" => Self::Line,
            "area" => Self::Area,
            "point" => Self::Point,
            _ => return None,
        })
    }
}

/// What a field's values are, as Vega-Lite names it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FieldType {
    /// Names with no order: shown in the order they first appear.
    Nominal,
    /// Names in an order: shown in the order they first appear.
    Ordinal,
    /// Numbers.
    Quantitative,
    /// Dates and times.
    Temporal,
}

impl FieldType {
    fn from_word(word: &str) -> Option<Self> {
        Some(match word {
            "nominal" => Self::Nominal,
            "ordinal" => Self::Ordinal,
            "quantitative" => Self::Quantitative,
            "temporal" => Self::Temporal,
            _ => return None,
        })
    }

    /// Whether the values sit on a number line rather than in bands.
    #[must_use]
    pub const fn is_continuous(self) -> bool {
        matches!(self, Self::Quantitative | Self::Temporal)
    }
}

/// One of `x` and `y`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Encoding {
    /// The field of each row it reads.
    pub field: String,
    /// What the field holds.
    pub kind: FieldType,
    /// The axis title, when the spec gives one.
    pub title: Option<String>,
    /// The unit of `y`'s values, such as `€`. Always `None` on `x`.
    pub unit: Option<String>,
}

impl Encoding {
    /// The axis title: the spec's, or the field's name, with the unit in
    /// brackets when there is one.
    #[must_use]
    pub fn label(&self) -> String {
        let title = self.title.as_deref().unwrap_or(&self.field);
        match &self.unit {
            Some(unit) => format!("{title} ({unit})"),
            None => title.to_owned(),
        }
    }
}

/// An [`XValue`] as a hash key: see [`XValue::key`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) enum XKey<'a> {
    Category(&'a str),
    Number(u64),
    Time(u64, &'a str),
}

/// A row's `x` value.
#[derive(Debug, Clone, PartialEq)]
pub enum XValue {
    /// A nominal or ordinal value, as text.
    Category(String),
    /// A quantitative value.
    Number(f64),
    /// A temporal value: milliseconds since the Unix epoch, in UTC, and the
    /// text the spec wrote it as.
    Time {
        /// Milliseconds since the Unix epoch.
        millis: f64,
        /// The value as the spec wrote it.
        text: String,
    },
}

impl XValue {
    /// Where it sits on a number line, or `None` for a category.
    #[must_use]
    pub const fn position(&self) -> Option<f64> {
        match self {
            Self::Category(_) => None,
            Self::Number(number) => Some(*number),
            Self::Time { millis, .. } => Some(*millis),
        }
    }

    /// What tells it apart from another value as `==` does, hashable: a
    /// number by its bits, zero's two signs as one.
    pub(crate) fn key(&self) -> XKey<'_> {
        match self {
            Self::Category(text) => XKey::Category(text),
            Self::Number(number) => XKey::Number((number + 0.0).to_bits()),
            Self::Time { millis, text } => XKey::Time((millis + 0.0).to_bits(), text),
        }
    }

    /// The moment a band of this value names, when its text is a day or a
    /// day with a time of day to the minute, as the spec wrote it; a year,
    /// a month, a number, a category or a time with seconds or a fraction
    /// of one keeps its text.
    #[must_use]
    pub fn moment(&self) -> Option<Moment> {
        let Self::Time { text, .. } = self else {
            return None;
        };
        let text = text.trim();
        if let Ok(day) = NaiveDate::parse_from_str(text, "%Y-%m-%d") {
            return Some(Moment::Day(day));
        }
        let written = DateTime::parse_from_rfc3339(text)
            .map(|time| time.naive_local())
            .ok()
            .or_else(|| {
                ["%Y-%m-%dT%H:%M:%S", "%Y-%m-%d %H:%M:%S", "%Y-%m-%dT%H:%M"]
                    .iter()
                    .find_map(|format| NaiveDateTime::parse_from_str(text, format).ok())
            })?;
        (written.second() == 0 && written.nanosecond() == 0).then_some(Moment::DayAndTime(written))
    }

    /// How a table cell or a band's label shows it.
    #[must_use]
    pub fn text(&self) -> String {
        match self {
            Self::Category(text) | Self::Time { text, .. } => text.clone(),
            Self::Number(number) => format!("{number}"),
        }
    }
}

/// One row of `data.values`, as the encodings read it.
#[derive(Debug, Clone, PartialEq)]
pub struct Datum {
    /// Its `x` value.
    pub x: XValue,
    /// Its `y` value.
    pub y: f64,
    /// Its series, when the spec has a `color` field.
    pub series: Option<String>,
}

/// A parsed `chart` block.
#[derive(Debug, Clone, PartialEq)]
pub struct ChartSpec {
    /// How the points are drawn.
    pub mark: Mark,
    /// The chart's title, when it has one.
    pub title: Option<String>,
    /// The horizontal axis.
    pub x: Encoding,
    /// The vertical axis, always quantitative.
    pub y: Encoding,
    /// The field that splits the points into series, when there is one.
    pub color: Option<String>,
    /// The points, in the order the spec gives them. Never empty, and at
    /// most [`MAX_POINTS`].
    pub points: Vec<Datum>,
}

impl ChartSpec {
    /// Whether `x` is drawn in bands, one per distinct value, rather than
    /// on a number line. Bars always are.
    #[must_use]
    pub const fn has_bands(&self) -> bool {
        matches!(self.mark, Mark::Bar) || !self.x.kind.is_continuous()
    }

    /// Each series' name, in the order it first appears; one `None` when
    /// the spec has no `color` field. A series' index here is its colour's
    /// index in the palette.
    #[must_use]
    pub fn series_names(&self) -> Vec<Option<String>> {
        let mut seen = HashSet::new();
        self.points
            .iter()
            .filter(|point| seen.insert(&point.series))
            .map(|point| point.series.clone())
            .collect()
    }

    /// The distinct `x` values, one per band: in the order they first
    /// appear, or ascending for a quantitative or temporal field.
    #[must_use]
    pub fn bands(&self) -> Vec<XValue> {
        let mut seen = HashSet::new();
        let mut bands: Vec<XValue> = self
            .points
            .iter()
            .filter(|point| seen.insert(point.x.key()))
            .map(|point| point.x.clone())
            .collect();
        if self.x.kind.is_continuous() {
            bands.sort_by(|a, b| {
                let (a, b) = (a.position().unwrap_or(0.0), b.position().unwrap_or(0.0));
                a.total_cmp(&b)
            });
        }
        bands
    }
}

/// Parses the text of a `chart` block. Never panics.
///
/// # Errors
///
/// A [`ChartError`] naming the first thing wrong with it.
pub fn parse(json: &str) -> Result<ChartSpec, ChartError> {
    let root: Value = serde_json::from_str(json).map_err(|error| {
        if error.is_eof() {
            ChartError::Unfinished
        } else {
            ChartError::Json(error.to_string())
        }
    })?;
    let root = root.as_object().ok_or(ChartError::NotAnObject)?;
    let mark = mark(root.get("mark"))?;
    let rows = rows(root)?;
    let encoding = root.get("encoding").and_then(Value::as_object);
    let x = encoding_of(encoding, Channel::X)?;
    let y = encoding_of(encoding, Channel::Y)?;
    if y.kind != FieldType::Quantitative {
        return Err(ChartError::YNotQuantitative);
    }
    let color = encoding
        .and_then(|encoding| encoding.get("color"))
        .and_then(Value::as_object)
        .and_then(|color| color.get("field"))
        .and_then(Value::as_str)
        .map(str::to_owned);
    let points = rows
        .iter()
        .enumerate()
        .map(|(row, values)| datum(row, values, &x, &y, color.as_deref()))
        .collect::<Result<Vec<_>, _>>()?;
    Ok(ChartSpec {
        mark,
        title: text(root.get("title")),
        x,
        y,
        color,
        points,
    })
}

/// The mark, given as a word or as `{ "type": word }`.
fn mark(value: Option<&Value>) -> Result<Mark, ChartError> {
    let word = match value {
        Some(Value::String(word)) => word.as_str(),
        Some(Value::Object(object)) => object
            .get("type")
            .and_then(Value::as_str)
            .ok_or(ChartError::MissingMark)?,
        Some(_) => return Err(ChartError::UnknownMark(String::new())),
        None => return Err(ChartError::MissingMark),
    };
    Mark::from_word(word).ok_or_else(|| ChartError::UnknownMark(word.to_owned()))
}

/// The rows of `data.values`, each an object.
fn rows(root: &Map<String, Value>) -> Result<Vec<&Map<String, Value>>, ChartError> {
    let values = root
        .get("data")
        .and_then(|data| data.get("values"))
        .and_then(Value::as_array)
        .ok_or(ChartError::MissingData)?;
    if values.is_empty() {
        return Err(ChartError::NoPoints);
    }
    if values.len() > MAX_POINTS {
        return Err(ChartError::TooManyPoints {
            count: values.len(),
            max: MAX_POINTS,
        });
    }
    values
        .iter()
        .enumerate()
        .map(|(row, value)| value.as_object().ok_or(ChartError::RowNotAnObject { row }))
        .collect()
}

/// The `x` or `y` encoding of `encoding`, as `channel` says, or what is
/// wrong with it. Only `y` takes a unit.
fn encoding_of(
    encoding: Option<&Map<String, Value>>,
    channel: Channel,
) -> Result<Encoding, ChartError> {
    let key = if channel == Channel::X { "x" } else { "y" };
    let object = encoding
        .and_then(|encoding| encoding.get(key))
        .and_then(Value::as_object)
        .ok_or(ChartError::MissingEncoding(channel))?;
    let field = object
        .get("field")
        .and_then(Value::as_str)
        .ok_or(ChartError::MissingField(channel))?;
    let word = object
        .get("type")
        .and_then(Value::as_str)
        .ok_or(ChartError::MissingType(channel))?;
    let kind = FieldType::from_word(word).ok_or_else(|| ChartError::UnknownType {
        channel,
        found: word.to_owned(),
    })?;
    Ok(Encoding {
        field: field.to_owned(),
        kind,
        title: text(object.get("title")),
        unit: text(object.get("unit").filter(|_| channel == Channel::Y)),
    })
}

/// A string value that isn't empty.
fn text(value: Option<&Value>) -> Option<String> {
    value
        .and_then(Value::as_str)
        .filter(|text| !text.trim().is_empty())
        .map(str::to_owned)
}

fn datum(
    row: usize,
    values: &Map<String, Value>,
    x: &Encoding,
    y: &Encoding,
    color: Option<&str>,
) -> Result<Datum, ChartError> {
    let value_of = |field: &str| {
        values
            .get(field)
            .filter(|value| !value.is_null())
            .ok_or_else(|| ChartError::MissingValue {
                row,
                field: field.to_owned(),
            })
    };
    let x_value = value_of(&x.field)?;
    let x_value = match x.kind {
        FieldType::Nominal | FieldType::Ordinal => XValue::Category(scalar(x_value)),
        FieldType::Quantitative => XValue::Number(number(row, &x.field, x_value)?),
        FieldType::Temporal => XValue::Time {
            millis: millis(x_value).ok_or_else(|| ChartError::NotADate {
                row,
                field: x.field.clone(),
            })?,
            text: scalar(x_value),
        },
    };
    let y_value = number(row, &y.field, value_of(&y.field)?)?;
    let series = match color {
        Some(field) => Some(scalar(value_of(field)?)),
        None => None,
    };
    Ok(Datum {
        x: x_value,
        y: y_value,
        series,
    })
}

/// A value as text: a string as it is, anything else as JSON.
fn scalar(value: &Value) -> String {
    match value {
        Value::String(text) => text.clone(),
        other => other.to_string(),
    }
}

/// `value` of `field` in row `row` as a number, or an error naming both.
fn number(row: usize, field: &str, value: &Value) -> Result<f64, ChartError> {
    value.as_f64().ok_or_else(|| ChartError::NotANumber {
        row,
        field: field.to_owned(),
    })
}

/// A temporal value in milliseconds since the epoch: a number of them, or
/// an RFC 3339 time, a date and time without a zone (read as UTC), a date,
/// a year and month, or a year.
fn millis(value: &Value) -> Option<f64> {
    if let Some(number) = value.as_f64() {
        return number.is_finite().then_some(number);
    }
    let text = value.as_str()?.trim();
    if let Ok(time) = DateTime::parse_from_rfc3339(text) {
        return Some(as_f64(time.timestamp_millis()));
    }
    for format in ["%Y-%m-%dT%H:%M:%S", "%Y-%m-%d %H:%M:%S", "%Y-%m-%dT%H:%M"] {
        if let Ok(time) = NaiveDateTime::parse_from_str(text, format) {
            return Some(as_f64(time.and_utc().timestamp_millis()));
        }
    }
    let date = NaiveDate::parse_from_str(text, "%Y-%m-%d")
        .or_else(|_| NaiveDate::parse_from_str(&format!("{text}-01"), "%Y-%m-%d"))
        .or_else(|_| NaiveDate::parse_from_str(&format!("{text}-01-01"), "%Y-%m-%d"))
        .ok()?;
    Some(as_f64(
        date.and_hms_opt(0, 0, 0)?.and_utc().timestamp_millis(),
    ))
}

/// Milliseconds as a float. Any date chrono reads fits in 53 bits.
#[expect(
    clippy::cast_precision_loss,
    reason = "dates chrono reads are well within 2^53 milliseconds"
)]
const fn as_f64(millis: i64) -> f64 {
    millis as f64
}

#[cfg(test)]
mod tests;
