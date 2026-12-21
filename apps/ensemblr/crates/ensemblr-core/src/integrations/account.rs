//! Account selectors retain Linear's scalar wire form (ADR 0255).
use super::{KaneoAccountId, LinearAccountId, TrackerAccountRef};
use serde::{Deserialize, Serialize};

/// The legacy scalar or a tagged selector from a newer peer.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(untagged)]
pub(super) enum Wire {
    Legacy(LinearAccountId),
    Tagged(Tagged),
}

/// Selectors whose ids belong to different trackers.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "tracker", content = "account", rename_all = "snake_case")]
pub(super) enum Tagged {
    Linear(LinearAccountId),
    Kaneo(KaneoAccountId),
}

impl From<TrackerAccountRef> for Wire {
    /// Encodes `account` as a legacy Linear scalar or tagged Kaneo selector.
    fn from(account: TrackerAccountRef) -> Self {
        match account {
            TrackerAccountRef::Linear(id) => Self::Legacy(id),
            TrackerAccountRef::Kaneo(id) => Self::Tagged(Tagged::Kaneo(id)),
        }
    }
}

impl From<Wire> for TrackerAccountRef {
    /// Decodes `wire`, accepting scalar and tagged Linear selectors.
    fn from(wire: Wire) -> Self {
        match wire {
            Wire::Legacy(id) | Wire::Tagged(Tagged::Linear(id)) => Self::Linear(id),
            Wire::Tagged(Tagged::Kaneo(id)) => Self::Kaneo(id),
        }
    }
}

impl From<LinearAccountId> for TrackerAccountRef {
    /// Wraps Linear's `id` without changing its wire representation.
    fn from(id: LinearAccountId) -> Self {
        Self::Linear(id)
    }
}
impl From<KaneoAccountId> for TrackerAccountRef {
    /// Wraps Kaneo's `id` as a tagged selector.
    fn from(id: KaneoAccountId) -> Self {
        Self::Kaneo(id)
    }
}
impl std::fmt::Display for TrackerAccountRef {
    /// Writes `self` to `f`, prefixing Kaneo ids so saved selections stay distinct.
    ///
    /// # Errors
    /// Returns the formatter error if writing the selector fails.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Linear(id) => id.fmt(f),
            Self::Kaneo(id) => write!(f, "kaneo:{id}"),
        }
    }
}
impl std::str::FromStr for TrackerAccountRef {
    type Err = ensemblr_base::ParseIdError;
    /// Reads `text` as a saved selector, returning its id or a parse error.
    ///
    /// # Errors
    /// Returns a parse error when the account id is invalid.
    fn from_str(text: &str) -> Result<Self, Self::Err> {
        text.strip_prefix("kaneo:").map_or_else(
            || text.parse().map(Self::Linear),
            |id| id.parse().map(Self::Kaneo),
        )
    }
}

impl TrackerAccountRef {
    /// Returns the Linear id when this selector belongs to Linear.
    #[must_use]
    pub const fn linear(self) -> Option<LinearAccountId> {
        match self {
            Self::Linear(id) => Some(id),
            Self::Kaneo(_) => None,
        }
    }

    /// Wraps a legacy Linear `uuid`, returning a selector.
    #[must_use]
    pub const fn from_uuid(uuid: ensemblr_base::__private::Uuid) -> Self {
        Self::Linear(LinearAccountId::from_uuid(uuid))
    }
}
impl PartialEq<LinearAccountId> for TrackerAccountRef {
    /// Compares this selector to Linear's `other`, rejecting a different tracker.
    fn eq(&self, other: &LinearAccountId) -> bool {
        self.linear().as_ref() == Some(other)
    }
}
impl PartialEq<TrackerAccountRef> for LinearAccountId {
    /// Compares this Linear id to the neutral `other` selector.
    fn eq(&self, other: &TrackerAccountRef) -> bool {
        other == self
    }
}
