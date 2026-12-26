//! What the members of a Fleet share, and which version of it wins (ADR 0259,
//! 0276).
//!
//! Pure: no I/O, no secret and no clock. Values never enter this module: a
//! caller that has both says whether they are equal.

use std::cmp::Ordering;
use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use super::MachineKey;
use crate::integrations::LinkTracker;

/// One shared account, one shared Secret row or one repository's Issue links
/// for one tracker, named by what the service or the user calls it, never by a
/// local id.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum ItemKey {
    /// A Linear account.
    Linear {
        /// Linear's organization id.
        organization: String,
    },
    /// A Kaneo account.
    Kaneo {
        /// The instance's address.
        address: String,
        /// Kaneo's user id.
        user: String,
    },
    /// An Infisical account.
    Infisical {
        /// The instance's `site_url`.
        site_url: String,
        /// The Machine Identity's client id.
        client_id: String,
    },
    /// A Secret row of the app.
    AppRow {
        /// The variable's name.
        name: String,
    },
    /// A Secret row of a Project.
    ProjectRow {
        /// The Project's normalised `origin`.
        origin: String,
        /// The variable's name.
        name: String,
    },
    /// The Issue links picked for a repository, the whole list as one item.
    IssueLinks {
        /// The repository's normalised `origin`.
        origin: String,
        /// The tracker they are for.
        tracker: LinkTracker,
    },
}

impl ItemKey {
    /// The key's one text form, which the store files it under.
    #[must_use]
    pub fn to_text(&self) -> String {
        serde_json::to_string(self).unwrap_or_default()
    }

    /// Reads a key back from [`ItemKey::to_text`]'s `text`; `None` for any
    /// other text.
    #[must_use]
    pub fn from_text(text: &str) -> Option<Self> {
        serde_json::from_str(text).ok()
    }

    /// Whether this names a Secret row rather than an account or a
    /// repository's Issue links.
    #[must_use]
    pub const fn is_row(&self) -> bool {
        matches!(self, Self::AppRow { .. } | Self::ProjectRow { .. })
    }

    /// The item's kind, which is all a log or an error says about it.
    #[must_use]
    pub const fn kind(&self) -> &'static str {
        match self {
            Self::Linear { .. } => "Linear account",
            Self::Kaneo { .. } => "Kaneo account",
            Self::Infisical { .. } => "Infisical account",
            Self::AppRow { .. } | Self::ProjectRow { .. } => "Secret row",
            Self::IssueLinks { .. } => "issue links",
        }
    }
}

/// Which version of an item this is. The higher stamp wins.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Stamp {
    /// Raised when the user connects, disconnects, sets, picks or deletes the
    /// item.
    /// 0 for what a Machine had before it shared anything.
    pub revision: u64,
    /// The item was disconnected or deleted: the stamp is a tombstone.
    pub deleted: bool,
    /// Raised each time a Linear token pair is refreshed, and each time a
    /// member stores a received version in place of an account that no longer
    /// works or has lost its secret.
    pub renewal: u64,
    /// A time that stands for the credential's age, or when a repository's
    /// Issue links were picked; 0 for a row.
    pub fresh: i64,
    /// The Machine that wrote the version.
    pub by: MachineKey,
}

impl Ord for Stamp {
    /// Field by field: `revision`, then present over deleted, `renewal`,
    /// `fresh`, and last `by`, where the key that sorts first wins.
    fn cmp(&self, other: &Self) -> Ordering {
        self.revision
            .cmp(&other.revision)
            .then_with(|| other.deleted.cmp(&self.deleted))
            .then_with(|| self.renewal.cmp(&other.renewal))
            .then_with(|| self.fresh.cmp(&other.fresh))
            .then_with(|| other.by.cmp(&self.by))
    }
}

impl PartialOrd for Stamp {
    /// [`Ord::cmp`] with `other`, always `Some`.
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl Stamp {
    /// Whether this version's credential is more recent than `other`'s, which
    /// is what decides between two that no revision orders.
    fn newer_credential(&self, other: &Self) -> bool {
        (self.fresh, other.by) > (other.fresh, self.by)
    }
}

/// What an exchange has to carry.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Comparison {
    /// Ours the caller lacks or holds in an older version.
    pub send: Vec<ItemKey>,
    /// The caller's that we lack or hold in an older version.
    pub ask: Vec<ItemKey>,
}

/// Turns the `caller`'s stamps and `ours` into the items to send and the
/// names to ask for. Two items neither side has shared yet go both ways, so
/// that each side sees whether its value differs.
#[must_use]
pub fn compare(caller: &BTreeMap<ItemKey, Stamp>, ours: &BTreeMap<ItemKey, Stamp>) -> Comparison {
    let mut comparison = Comparison::default();
    for (key, held) in ours {
        let theirs = caller.get(key);
        if theirs.is_none_or(|theirs| {
            held > theirs || (held.revision == 0 && theirs.revision == 0 && held != theirs)
        }) {
            comparison.send.push(key.clone());
        }
    }
    for (key, theirs) in caller {
        if ours.get(key).is_none_or(|held| {
            theirs > held || (held.revision == 0 && theirs.revision == 0 && held != theirs)
        }) {
            comparison.ask.push(key.clone());
        }
    }
    comparison
}

/// What to do with one received version.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Meet {
    /// Keep what is held here.
    Keep,
    /// Take the received version.
    Take,
    /// Keep what is held here, at the revision after the received one.
    KeepNext,
    /// Rows only: mark ours "Only on this Machine" and take nothing.
    Mark,
    /// Rows only: mark ours "Only on this Machine" and take the received one.
    MarkAndTake,
}

/// What to do with `theirs`, a received version of an account or of a
/// repository's Issue links held here at `ours`, or not at all.
#[must_use]
pub fn meet_account(ours: Option<&Stamp>, theirs: &Stamp) -> Meet {
    let Some(ours) = ours else {
        return Meet::Take;
    };
    match (ours.revision, theirs.revision) {
        (0, 1..) if theirs.deleted || ours.newer_credential(theirs) => Meet::KeepNext,
        (0, 1..) => Meet::Take,
        (1.., 0) => Meet::Keep,
        _ => by_order(ours, theirs),
    }
}

/// What to do with `theirs`, a received version of a row held here at `ours`,
/// or not at all. The `bool` beside `ours` says whether the two values are
/// equal, and `me` is this Machine's key.
///
/// Only a row typed here (`ours.by == me`) is ever marked: a copy received
/// from another member is that member's to keep. Two Machines can each share
/// a row of one name before they meet, both at revision 1, and the one whose
/// own row lost keeps it, marked.
#[must_use]
pub fn meet_row(ours: Option<(&Stamp, bool)>, theirs: &Stamp, me: MachineKey) -> Meet {
    let Some((ours, same)) = ours else {
        return Meet::Take;
    };
    let typed_here_and_differs = ours.by == me && !same;
    match (ours.revision, theirs.revision) {
        (0, 0) if typed_here_and_differs => Meet::Mark,
        (0, 1..) if theirs.deleted => Meet::KeepNext,
        (0, 1..) if typed_here_and_differs => Meet::MarkAndTake,
        (0, 1..) => Meet::Take,
        (1.., 0) => Meet::Keep,
        (1, 1) if typed_here_and_differs && theirs > ours && !ours.deleted && !theirs.deleted => {
            Meet::MarkAndTake
        }
        _ => by_order(ours, theirs),
    }
}

/// Takes `theirs` when its stamp is higher than `ours`.
fn by_order(ours: &Stamp, theirs: &Stamp) -> Meet {
    if theirs > ours {
        Meet::Take
    } else {
        Meet::Keep
    }
}

#[cfg(test)]
mod tests;
