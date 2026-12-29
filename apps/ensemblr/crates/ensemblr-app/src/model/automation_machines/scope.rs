//! What a choice of Machine moves: the default with its followers, or
//! repositories with a choice of their own. The refusal of a choice that would
//! run repositories with the same issues on two Machines is worked out here,
//! before the click, by the same rule the daemons apply.

use std::collections::BTreeSet;

use ensemblr_core::fleet::automations::{Held, TakesFrom, follows, select};
use ensemblr_core::fleet::{FleetList, MachineKey};

/// What a choice moves.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Scope {
    /// The default, with every repository that follows it.
    Default,
    /// These repositories, by `origin`: each gets a choice of its own, or with
    /// `follow` goes by the default again.
    Repositories { keys: Vec<String>, follow: bool },
}

/// Why a choice is refused: `moving` and `staying` can take the same issues
/// and would run on two Machines.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Clash {
    /// The Machine whose published work prevents the choice.
    pub(crate) machine: MachineKey,
    /// A repository the choice moves; empty for those without a git remote.
    pub(crate) moving: String,
    /// The one that stays where it is.
    pub(crate) staying: String,
    /// What both take.
    pub(crate) from: TakesFrom,
}

impl Scope {
    /// The one repository `key`.
    pub(crate) fn one(key: String, follow: bool) -> Self {
        Self::Repositories {
            keys: vec![key],
            follow,
        }
    }

    /// The repositories a choice of this names to the daemon; none for the
    /// default.
    pub(crate) fn named(&self) -> &[String] {
        match self {
            Self::Default => &[],
            Self::Repositories { keys, .. } => keys,
        }
    }

    /// The Machine a choice of `key` sends the daemon: none to follow the
    /// default.
    pub(crate) fn sent(&self, key: MachineKey) -> Option<MachineKey> {
        match self {
            Self::Repositories { follow: true, .. } => None,
            _ => Some(key),
        }
    }

    /// Whether the choice moves the repository `key`, by the Fleet's `list`.
    pub(crate) fn moves(&self, key: &str, list: Option<&FleetList>) -> bool {
        match self {
            Self::Default => list.is_none_or(|list| follows(list, key)),
            Self::Repositories { keys, .. } => keys.iter().any(|named| named == key),
        }
    }

    /// Both repositories of `clash` moved together, with those already named;
    /// `None` when one has no `origin` to name.
    pub(crate) fn together(&self, clash: &Clash) -> Option<Self> {
        let keys: BTreeSet<&str> = self
            .named()
            .iter()
            .map(String::as_str)
            .chain([clash.moving.as_str(), clash.staying.as_str()])
            .collect();
        (!keys.contains("")).then(|| Self::Repositories {
            keys: keys.into_iter().map(str::to_owned).collect(),
            follow: false,
        })
    }
}

/// Why choosing the member `target` for `scope` would be refused.
///
/// # Arguments
///
/// * `list` - The Fleet's list, with what each Machine's pickups take.
/// * `scope` - What the choice moves.
/// * `target` - The Machine being chosen.
/// * `by` - The member that would take the request.
///
/// # Returns
///
/// The clash; `None` when the lists show none.
pub(crate) fn clash(
    list: &FleetList,
    scope: &Scope,
    target: MachineKey,
    by: MachineKey,
) -> Option<Clash> {
    let Err(Held::SharedIssues {
        repository: staying,
        from,
        machine,
    }) = select(list, scope.named(), scope.sent(target), by)
    else {
        return None;
    };
    let moving = list
        .takes
        .values()
        .flat_map(|(_, rows)| rows)
        .find(|(key, sources)| {
            **key != staying && scope.moves(key, Some(list)) && sources.contains(&from)
        })
        .map(|(key, _)| key.clone())
        .or_else(|| scope.named().first().cloned())
        .unwrap_or_default();
    Some(Clash {
        machine,
        moving,
        staying,
        from: *from,
    })
}
