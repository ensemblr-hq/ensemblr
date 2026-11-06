//! Why a `chart` block couldn't be drawn.

use std::fmt;

/// One of a spec's encodings.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Channel {
    /// `encoding.x`.
    X,
    /// `encoding.y`.
    Y,
    /// `encoding.color`.
    Color,
}

impl fmt::Display for Channel {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::X => "x",
            Self::Y => "y",
            Self::Color => "color",
        })
    }
}

/// What is wrong with a spec. A renderer shows the block as code instead,
/// so the message is for the log and for tests, not for the user.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum ChartError {
    /// The text isn't JSON.
    #[error("the spec isn't JSON: {0}")]
    Json(String),
    /// The JSON stops part-way, as a block still being written does.
    #[error("the spec stops before its end")]
    Unfinished,
    /// The JSON isn't an object.
    #[error("the spec isn't a JSON object")]
    NotAnObject,
    /// There is no `mark`.
    #[error("the spec has no mark")]
    MissingMark,
    /// The mark isn't one of `bar`, `line`, `area` and `point`.
    #[error("the mark {0:?} isn't bar, line, area or point")]
    UnknownMark(String),
    /// There is no `data.values` array.
    #[error("the spec has no data.values array")]
    MissingData,
    /// `data.values` is empty.
    #[error("data.values is empty")]
    NoPoints,
    /// `data.values` holds more than [`MAX_POINTS`](crate::MAX_POINTS).
    #[error("data.values holds {count} points, more than {max}")]
    TooManyPoints {
        /// How many it holds.
        count: usize,
        /// The most a spec may hold.
        max: usize,
    },
    /// A row of `data.values` isn't an object.
    #[error("row {row} of data.values isn't an object")]
    RowNotAnObject {
        /// The row, from 0.
        row: usize,
    },
    /// There is no `encoding.x` or `encoding.y`.
    #[error("the spec has no {0} encoding")]
    MissingEncoding(Channel),
    /// An encoding has no `field`.
    #[error("the {0} encoding has no field")]
    MissingField(Channel),
    /// An encoding has no `type`.
    #[error("the {0} encoding has no type")]
    MissingType(Channel),
    /// An encoding's type isn't one of the four.
    #[error(
        "the {channel} encoding's type {found:?} isn't nominal, ordinal, quantitative or temporal"
    )]
    UnknownType {
        /// The encoding.
        channel: Channel,
        /// The type it names.
        found: String,
    },
    /// `y` isn't quantitative.
    #[error("the y encoding must be quantitative")]
    YNotQuantitative,
    /// A row has no value for an encoded field.
    #[error("row {row} has no value for {field:?}")]
    MissingValue {
        /// The row, from 0.
        row: usize,
        /// The field.
        field: String,
    },
    /// A quantitative field holds something other than a number.
    #[error("row {row} holds a value for {field:?} that isn't a number")]
    NotANumber {
        /// The row, from 0.
        row: usize,
        /// The field.
        field: String,
    },
    /// A temporal field holds something other than a date.
    #[error("row {row} holds a value for {field:?} that isn't a date")]
    NotADate {
        /// The row, from 0.
        row: usize,
        /// The field.
        field: String,
    },
}
