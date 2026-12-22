//! Decodes the legacy Linear row while recovering its owner id from its stable key.
use super::{
    IssueContainer, IssueOwner, IssueState, Person, TrackerAccountRef, TrackerIssue, TrackerKey,
};
use crate::ProjectId;
use serde::{Deserialize, Serialize};

#[derive(Deserialize)]
struct WireIssue {
    /// What names it.
    pub key: TrackerKey,
    /// `TSC-326`, or `#42`.
    pub identifier: String,
    /// Its title.
    pub title: String,
    /// Its page.
    pub url: String,
    /// Its Linear team.
    #[serde(rename = "team", default)]
    pub container: Option<IssueContainer>,
    /// Its Linear project's name.
    pub project_name: Option<String>,
    /// 0 (none) to 4 (low), Linear's scale; 0 for GitHub.
    pub priority: u8,
    /// Where it stands.
    pub state: IssueState,
    /// Its Linear workflow state's own name, `In Review`; empty for a
    /// GitHub issue, and for a row cached before names were kept.
    #[serde(default)]
    pub state_name: String,
    /// Who has it.
    pub assignee: Option<Person>,
    /// Who the account that listed it is signed in as.
    #[serde(default)]
    pub viewer: Option<String>,
    /// Its Linear organization's name, the tag merged lists carry.
    #[serde(rename = "organization_name", default, deserialize_with = "read_owner")]
    pub owner: Option<IssueOwner>,
    /// The Linear account on this Machine it came through.
    pub account: Option<TrackerAccountRef>,
    /// The Projects whose repositories take it ([`takers`]); a GitHub
    /// issue's is its own Project's.
    pub takers: Vec<ProjectId>,
    /// When it last changed, RFC 3339.
    pub updated_at: String,
}

impl<'de> Deserialize<'de> for TrackerIssue {
    /// Decodes `deserializer`'s legacy row and returns the neutral issue.
    ///
    /// # Errors
    /// Returns the deserializer's error for invalid row data.
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let wire = WireIssue::deserialize(deserializer)?;
        let owner = wire.owner.map(|owner| IssueOwner {
            id: match &wire.key {
                TrackerKey::Linear { organization, .. } => organization.to_string(),
                TrackerKey::Kaneo { organization, .. } => organization.to_string(),
                TrackerKey::Github { .. } | TrackerKey::Gitlab { .. } => owner.id,
            },
            name: owner.name,
        });
        Ok(Self {
            key: wire.key,
            identifier: wire.identifier,
            title: wire.title,
            url: wire.url,
            container: wire.container,
            project_name: wire.project_name,
            priority: wire.priority,
            state: wire.state,
            state_name: wire.state_name,
            assignee: wire.assignee,
            viewer: wire.viewer,
            account: wire.account,
            takers: wire.takers,
            updated_at: wire.updated_at,
            owner,
        })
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
fn read_owner<'de, D: serde::Deserializer<'de>>(
    deserializer: D,
) -> Result<Option<IssueOwner>, D::Error> {
    Option::<String>::deserialize(deserializer).map(|name| name.map(Into::into))
}
