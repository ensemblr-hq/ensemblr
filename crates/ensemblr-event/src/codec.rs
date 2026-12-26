//! How an app writes its events down as JSON and reads them back.

use std::error::Error;
use std::fmt;

use serde::{Deserialize, Serialize};

/// Stored data that doesn't decode into the app's events: bad JSON, or a
/// value the app refuses.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Corrupt(pub String);

impl fmt::Display for Corrupt {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl Error for Corrupt {}

/// `value` as JSON.
///
/// # Errors
///
/// [`Corrupt`] when `value` can't be written as JSON, such as a map with
/// keys that aren't strings.
pub fn to_json<T: Serialize>(value: &T) -> Result<String, Corrupt> {
    serde_json::to_string(value).map_err(|error| Corrupt(error.to_string()))
}

/// `json` read back.
///
/// # Errors
///
/// [`Corrupt`] when `json` isn't JSON of a `T`.
pub fn from_json<T: for<'de> Deserialize<'de>>(json: &str) -> Result<T, Corrupt> {
    serde_json::from_str(json).map_err(|error| Corrupt(error.to_string()))
}

#[cfg(test)]
mod tests {
    use super::{from_json, to_json};

    #[test]
    fn json_that_isnt_a_value_is_corrupt() {
        let error = from_json::<u32>("").unwrap_err();

        assert!(error.to_string().contains("EOF"), "{error}");
        assert_eq!(to_json(&1).unwrap(), "1");
    }
}
