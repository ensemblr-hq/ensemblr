//! With the `serde` feature: `#[serde(with = …)]` adapters that write ids,
//! hashes and other values as their text, and check the text as `parse` does
//! when they read it. For types that have no serde of their own.

/// A value as its text, such as an id as its hyphenated UUID string.
pub mod id {
    use std::fmt::Display;
    use std::str::FromStr;

    use serde::{Deserialize, Deserializer, Serializer, de};

    /// Writes `id` as its text to `serializer`.
    ///
    /// # Errors
    ///
    /// The serializer's own.
    pub fn serialize<T: Display, S: Serializer>(
        id: &T,
        serializer: S,
    ) -> Result<S::Ok, S::Error> {
        serializer.collect_str(id)
    }

    /// Reads a value from the text `deserializer` holds, and returns it.
    ///
    /// # Errors
    ///
    /// When there is no string, or it doesn't parse.
    pub fn deserialize<'de, T, D>(deserializer: D) -> Result<T, D::Error>
    where
        T: FromStr<Err: Display>,
        D: Deserializer<'de>,
    {
        String::deserialize(deserializer)?
            .parse()
            .map_err(de::Error::custom)
    }
}

/// An optional value as its text, or `null`.
pub mod opt_id {
    use std::fmt::Display;
    use std::str::FromStr;

    use serde::{Deserialize, Deserializer, Serializer, de};

    /// Writes `id` as its text to `serializer`, or `null` without one.
    ///
    /// # Errors
    ///
    /// The serializer's own.
    #[expect(
        clippy::ref_option,
        reason = "serde's `with` hands the value over by reference"
    )]
    pub fn serialize<T: Display, S: Serializer>(
        id: &Option<T>,
        serializer: S,
    ) -> Result<S::Ok, S::Error> {
        match id {
            Some(id) => serializer.collect_str(id),
            None => serializer.serialize_none(),
        }
    }

    /// Reads the text `deserializer` holds, if any, and returns its value.
    ///
    /// # Errors
    ///
    /// When there is neither a string nor `null`, or the string doesn't
    /// parse.
    pub fn deserialize<'de, T, D>(deserializer: D) -> Result<Option<T>, D::Error>
    where
        T: FromStr<Err: Display>,
        D: Deserializer<'de>,
    {
        Option::<String>::deserialize(deserializer)?
            .map(|id| id.parse().map_err(de::Error::custom))
            .transpose()
    }
}

/// A list of values, each as its text, such as hashes or ids.
pub mod texts {
    use std::fmt::Display;
    use std::str::FromStr;

    use serde::{Deserialize, Deserializer, Serializer, de};

    /// Writes each of `values` as its text to `serializer`.
    ///
    /// # Errors
    ///
    /// The serializer's own.
    pub fn serialize<T: Display, S: Serializer>(
        values: &[T],
        serializer: S,
    ) -> Result<S::Ok, S::Error> {
        serializer.collect_seq(values.iter().map(ToString::to_string))
    }

    /// Reads the list of texts `deserializer` holds, and returns their
    /// values in order.
    ///
    /// # Errors
    ///
    /// When there is no list of strings, or one doesn't parse.
    pub fn deserialize<'de, T, D>(deserializer: D) -> Result<Vec<T>, D::Error>
    where
        T: FromStr<Err: Display>,
        D: Deserializer<'de>,
    {
        Vec::<String>::deserialize(deserializer)?
            .iter()
            .map(|value| value.parse().map_err(de::Error::custom))
            .collect()
    }
}
