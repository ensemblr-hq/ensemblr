//! How an app writes its events down as JSON and reads them back.

use std::error::Error;
use std::fmt;

use serde::{Deserialize, Serialize};

use crate::subject::Subject;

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

/// How an app writes its events down and reads them back. The JSON is the
/// app's own, and outlives any one version of it (ADR 0011).
pub trait Codec {
    /// The app's events.
    type Event;

    /// `event` as the JSON the log keeps.
    ///
    /// # Errors
    ///
    /// [`Corrupt`] when the event can't be written down.
    fn encode(event: &Self::Event) -> Result<String, Corrupt>;

    /// The event `json` holds, or `None` for a group or kind this version
    /// doesn't know, written by a newer version on another Machine.
    ///
    /// # Errors
    ///
    /// [`Corrupt`] when `json` isn't an event, or holds a value the app
    /// refuses.
    fn decode(json: &str) -> Result<Option<Self::Event>, Corrupt>;

    /// What `event` is about, if it is about one thing.
    fn subject(event: &Self::Event) -> Option<Subject>;
}

/// A payload read back. One this version can't read, because its group,
/// its kind or one of its values is new, keeps its original JSON, so it is
/// stored and sent on unchanged (ADR 0011).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Payload<E> {
    /// An event this version reads.
    Known(E),
    /// The JSON of one it can't, as it was written.
    Unknown(String),
}

impl<E> Payload<E> {
    /// `json` read with `C`. Never fails: what `C` can't read is
    /// [`Payload::Unknown`] with `json` as it is.
    #[must_use]
    pub fn read<C: Codec<Event = E>>(json: &str) -> Self {
        match C::decode(json) {
            Ok(Some(event)) => Self::Known(event),
            Ok(None) | Err(_) => Self::Unknown(json.to_owned()),
        }
    }
}

#[cfg(test)]
mod tests {
    use serde::Deserialize;
    use uuid::Uuid;

    use super::{Codec, Corrupt, Payload, from_json, to_json};
    use crate::subject::{Subject, SubjectKind};

    const NOTE: SubjectKind = SubjectKind::new("test/note");

    /// A note, the one event of a toy app.
    #[derive(Debug, Clone, PartialEq, Eq)]
    struct Written {
        note: Uuid,
        text: String,
    }

    #[derive(Deserialize)]
    #[serde(tag = "kind", rename_all = "snake_case")]
    enum Stored {
        Written {
            note: Uuid,
            text: String,
        },
        #[serde(other)]
        Unknown,
    }

    struct Notes;

    impl Codec for Notes {
        type Event = Written;

        fn encode(event: &Written) -> Result<String, Corrupt> {
            to_json(
                &serde_json::json!({ "kind": "written", "note": event.note, "text": event.text }),
            )
        }

        fn decode(json: &str) -> Result<Option<Written>, Corrupt> {
            match from_json::<Stored>(json)? {
                Stored::Written { text, .. } if text.trim().is_empty() => {
                    Err(Corrupt("a note says something".to_owned()))
                }
                Stored::Written { note, text } => Ok(Some(Written { note, text })),
                Stored::Unknown => Ok(None),
            }
        }

        fn subject(event: &Written) -> Option<Subject> {
            Some(Subject {
                kind: NOTE,
                id: event.note,
            })
        }
    }

    #[test]
    fn a_payload_this_version_reads_is_known() {
        let event = Written {
            note: Uuid::from_u128(1),
            text: "hello".to_owned(),
        };
        let json = Notes::encode(&event).unwrap();

        assert_eq!(Payload::read::<Notes>(&json), Payload::Known(event));
    }

    #[test]
    fn a_payload_of_a_new_kind_or_with_a_refused_value_keeps_its_json() {
        for json in [
            r#"{"kind":"archived",  "note":"00000000-0000-0000-0000-000000000001"}"#,
            r#"{"kind":"written","note":"00000000-0000-0000-0000-000000000001","text":" "}"#,
            "not json",
        ] {
            assert_eq!(
                Payload::<Written>::read::<Notes>(json),
                Payload::Unknown(json.to_owned())
            );
        }
    }

    #[test]
    fn json_that_isnt_a_value_is_corrupt() {
        let error = from_json::<u32>("").unwrap_err();

        assert!(error.to_string().contains("EOF"), "{error}");
        assert_eq!(to_json(&1).unwrap(), "1");
    }
}
