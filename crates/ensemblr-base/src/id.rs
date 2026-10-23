//! Ids for the things the daemon keeps track of.
//!
//! Each is a UUID that the daemon generates, or for an Account the Sync
//! server. This crate only holds and compares them, so it never needs
//! randomness or a clock.

use std::error::Error;
use std::fmt;

/// Declares an id type: a UUID with `Display` and `FromStr`, whose parse
/// error is [`ParseIdError`]. Exported so an app's own ids share it; the
/// crate that calls it depends on `uuid`.
#[doc(hidden)]
#[macro_export]
macro_rules! id {
    ($(#[$doc:meta])* $name:ident) => {
        $(#[$doc])*
        #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
        pub struct $name(::uuid::Uuid);

        impl $name {
            /// Wraps a UUID that the daemon generated.
            #[must_use]
            pub const fn from_uuid(uuid: ::uuid::Uuid) -> Self {
                Self(uuid)
            }

            /// The UUID inside.
            #[must_use]
            pub const fn uuid(self) -> ::uuid::Uuid {
                self.0
            }
        }

        /// The UUID in its hyphenated, lowercase form.
        impl ::std::fmt::Display for $name {
            fn fmt(&self, f: &mut ::std::fmt::Formatter<'_>) -> ::std::fmt::Result {
                ::std::fmt::Display::fmt(&self.0, f)
            }
        }

        impl ::std::str::FromStr for $name {
            type Err = $crate::ParseIdError;

            fn from_str(s: &str) -> ::std::result::Result<Self, Self::Err> {
                ::uuid::Uuid::try_parse(s)
                    .map(Self)
                    .map_err(|source| $crate::ParseIdError::new(stringify!($name), source))
            }
        }
    };
}

id! {
    /// Identifies a Machine.
    MachineId
}

id! {
    /// Identifies an Account on a Sync server, which generates it.
    AccountId
}

id! {
    /// Identifies the harness session behind a Task. For Claude Code, the
    /// id the daemon passes to `claude --session-id` when the Task starts
    /// and to `--resume` every time after; for Codex, the id of the thread
    /// Codex started for it (ADR 0087); for Pi, the id the daemon passes to
    /// `--session-id`, which names its session directory (ADR 0089).
    SessionId
}

/// A string that isn't a valid id.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParseIdError {
    id: &'static str,
    source: uuid::Error,
}

impl ParseIdError {
    /// The error for `id`, the name of the id type that `source` failed to
    /// parse as. For the `id!` macro only.
    #[doc(hidden)]
    #[must_use]
    pub const fn new(id: &'static str, source: uuid::Error) -> Self {
        Self { id, source }
    }
}

impl fmt::Display for ParseIdError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "not a valid {}", self.id)
    }
}

impl Error for ParseIdError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        Some(&self.source)
    }
}

#[cfg(test)]
mod tests {
    use uuid::Uuid;

    use super::{MachineId, SessionId};

    const SAMPLE: &str = "67e55044-10b1-426f-9247-bb680e5fe0c8";

    #[test]
    fn an_id_survives_a_round_trip_through_its_string_form() {
        let id: MachineId = SAMPLE.parse().unwrap();

        assert_eq!(id.to_string(), SAMPLE);
        assert_eq!(id.to_string().parse::<MachineId>().unwrap(), id);
    }

    #[test]
    fn an_id_wraps_the_uuid_it_was_made_from() {
        let uuid = Uuid::from_u128(7);

        assert_eq!(MachineId::from_uuid(uuid).uuid(), uuid);
    }

    #[test]
    fn parsing_rejects_a_string_that_is_not_a_uuid() {
        let error = "not-an-id".parse::<SessionId>().unwrap_err();

        assert_eq!(error.to_string(), "not a valid SessionId");
        assert!(std::error::Error::source(&error).is_some());
    }
}
