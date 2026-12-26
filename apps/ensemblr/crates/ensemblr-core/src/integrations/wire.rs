//! Decodes the legacy Linear row while recovering its owner id from its stable key.
use super::{IssueOwner, TrackerIssue, TrackerKey};
use serde::{Deserialize, Serialize};

impl Serialize for TrackerIssue {
    /// Writes the row through `serializer`; returns its result.
    ///
    /// # Errors
    /// Returns the serializer's error.
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        Self::serialize(self, serializer)
    }
}

impl<'de> Deserialize<'de> for TrackerIssue {
    /// Decodes `deserializer`'s legacy row and returns the neutral issue.
    ///
    /// # Errors
    /// Returns the deserializer's error for invalid row data.
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let mut issue = Self::deserialize(deserializer)?;
        if let Some(owner) = &mut issue.owner {
            match &issue.key {
                TrackerKey::Linear { organization, .. } => owner.id = organization.to_string(),
                TrackerKey::Kaneo { organization, .. } => owner.id = organization.to_string(),
                TrackerKey::Github { .. } | TrackerKey::Gitlab { .. } => {}
            }
        }
        Ok(issue)
    }
}

/// Serializes `value` through `serializer` as the legacy organization name; returns its result.
///
/// # Errors
/// Returns a serializer error when the owner cannot be encoded.
#[expect(
    clippy::ref_option,
    reason = "serde serialize_with passes a reference to the complete field"
)]
pub(super) fn owner<S: serde::Serializer>(
    value: &Option<IssueOwner>,
    serializer: S,
) -> Result<S::Ok, S::Error> {
    value
        .as_ref()
        .map(|owner| &owner.name)
        .serialize(serializer)
}

/// Decodes `deserializer`'s legacy name; returns an owner awaiting its stable key's id.
///
/// # Errors
/// Returns a deserializer error when the organization name is invalid.
pub(super) fn read_owner<'de, D: serde::Deserializer<'de>>(
    deserializer: D,
) -> Result<Option<IssueOwner>, D::Error> {
    Option::<String>::deserialize(deserializer).map(|name| name.map(Into::into))
}
