//! Quick start's owner, as plain data (phase 15 §1.6, phase 28): the picker
//! lists the user, then the organizations or groups, a blocked one
//! disabled; the one used last is chosen, else the user. It hides itself
//! when the forge's CLI can't say (missing or signed out) or the user has
//! no organization or group. GitHub's owners are turned into the same
//! [`ForgeOwners`] GitLab's come as.

use ensemblr_client::settings::{ForgeOwner, ForgeOwnerKind, ForgeOwners, GhOwners, OwnerKind};
use ensemblr_core::forge::Forge;
use ensemblr_core::setup::{CheckId, SetupReport};

/// What Quick start offers for the owner.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum OwnerChoice {
    /// No picker: the project is published under `owner`, or stays local
    /// with `None`.
    Hidden {
        /// The owner, when there is one.
        owner: Option<String>,
    },
    /// The picker, with `selected` chosen.
    Picker {
        /// The owners, the user first.
        owners: Vec<ForgeOwner>,
        /// The chosen one's path.
        selected: String,
    },
}

/// A forge and host Quick start can publish to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Target {
    /// Which forge.
    pub(crate) forge: Forge,
    /// Its host.
    pub(crate) host: String,
}

/// The forges the user is signed in to, GitHub first, then one entry for each
/// GitLab host `glab` has an account on. Before the daemon has said, and
/// when none is signed in, GitHub alone: its owner note says what is missing.
pub(crate) fn targets(report: Option<&SetupReport>) -> Vec<Target> {
    let github = report.is_none_or(|report| {
        report
            .checks
            .iter()
            .find(|check| check.id == CheckId::GhSignedIn)
            .is_none_or(|check| check.state.passes())
    });
    let mut targets: Vec<Target> = github
        .then(|| Target {
            forge: Forge::Github,
            host: "github.com".to_owned(),
        })
        .into_iter()
        .collect();
    targets.extend(
        super::gitlab_input::signed_in_hosts(report)
            .into_iter()
            .map(|host| Target {
                forge: Forge::Gitlab,
                host,
            }),
    );
    if targets.is_empty() {
        targets.push(Target {
            forge: Forge::Github,
            host: "github.com".to_owned(),
        });
    }
    targets
}

/// GitHub's `owners` as the forge-neutral list.
pub(crate) fn from_gh(owners: &GhOwners) -> ForgeOwners {
    ForgeOwners {
        owners: owners
            .owners
            .iter()
            .map(|owner| ForgeOwner {
                path: owner.login.clone(),
                name: owner.login.clone(),
                kind: match owner.kind {
                    OwnerKind::User => ForgeOwnerKind::User,
                    OwnerKind::Organization => ForgeOwnerKind::Group,
                },
                blocked: owner.blocked,
            })
            .collect(),
        last: owners.last.clone(),
    }
}

/// The choice `owners` gives; `None` when the forge couldn't list any.
pub(crate) fn choice(owners: Option<&ForgeOwners>) -> OwnerChoice {
    let Some(owners) = owners else {
        return OwnerChoice::Hidden { owner: None };
    };
    let user = owners
        .owners
        .iter()
        .find(|owner| owner.kind == ForgeOwnerKind::User)
        .map(|owner| owner.path.clone());
    let groups = owners
        .owners
        .iter()
        .any(|owner| owner.kind == ForgeOwnerKind::Group);
    if !groups {
        return OwnerChoice::Hidden { owner: user };
    }
    let usable = |path: &str| {
        owners
            .owners
            .iter()
            .any(|owner| owner.path == path && owner.blocked.is_none())
    };
    let selected = owners
        .last
        .clone()
        .filter(|last| usable(last))
        .or(user)
        .unwrap_or_default();
    OwnerChoice::Picker {
        owners: owners.owners.clone(),
        selected,
    }
}

#[cfg(any(test, feature = "ui-snapshots"))]
pub(crate) mod testing {
    use ensemblr_client::settings::{
        ForgeOwner, ForgeOwnerKind, ForgeOwners, GhOwner, GhOwners, OwnerBlock, OwnerKind,
    };

    /// The user, then two organizations, one of them Owners only.
    pub(crate) fn owners(last: Option<&str>) -> GhOwners {
        let owner = |login: &str, kind, blocked| GhOwner {
            login: login.to_owned(),
            kind,
            blocked,
        };
        GhOwners {
            owners: vec![
                owner("sam", OwnerKind::User, None),
                owner("ensemblr-hq", OwnerKind::Organization, None),
                owner(
                    "ledgerline",
                    OwnerKind::Organization,
                    Some(OwnerBlock::OwnersOnly),
                ),
            ],
            last: last.map(str::to_owned),
        }
    }

    /// A GitLab user, a nested group and a group that takes none.
    pub(crate) fn gitlab_owners(last: Option<&str>) -> ForgeOwners {
        let owner = |path: &str, kind, blocked| ForgeOwner {
            path: path.to_owned(),
            name: path.to_owned(),
            kind,
            blocked,
        };
        ForgeOwners {
            owners: vec![
                owner("sam", ForgeOwnerKind::User, None),
                owner("acme/platform", ForgeOwnerKind::Group, None),
                owner(
                    "acme/legal",
                    ForgeOwnerKind::Group,
                    Some(OwnerBlock::NoAccess),
                ),
            ],
            last: last.map(str::to_owned),
        }
    }
}

#[cfg(test)]
mod tests {
    use ensemblr_client::settings::{GhOwner, GhOwners, OwnerKind};

    use super::testing::{gitlab_owners, owners};
    use super::{OwnerChoice, choice, from_gh};

    #[test]
    fn quick_start_without_orgs_hides_the_picker() {
        let alone = GhOwners {
            owners: vec![GhOwner {
                login: "sam".to_owned(),
                kind: OwnerKind::User,
                blocked: None,
            }],
            last: None,
        };

        assert_eq!(
            choice(Some(&from_gh(&alone))),
            OwnerChoice::Hidden {
                owner: Some("sam".to_owned())
            }
        );
        assert_eq!(choice(None), OwnerChoice::Hidden { owner: None });
    }

    #[test]
    fn the_owner_used_last_is_chosen_unless_it_cant_take_a_repository() {
        let picked = |last| match choice(Some(&from_gh(&owners(last)))) {
            OwnerChoice::Picker { selected, .. } => selected,
            OwnerChoice::Hidden { .. } => panic!("no picker"),
        };

        assert_eq!(picked(Some("ensemblr-hq")), "ensemblr-hq");
        assert_eq!(picked(Some("ledgerline")), "sam");
        assert_eq!(picked(None), "sam");
    }

    #[test]
    fn gitlab_groups_pick_by_their_full_path() {
        let picked = |last| match choice(Some(&gitlab_owners(last))) {
            OwnerChoice::Picker { selected, .. } => selected,
            OwnerChoice::Hidden { .. } => panic!("no picker"),
        };

        assert_eq!(picked(Some("acme/platform")), "acme/platform");
        assert_eq!(picked(Some("acme/legal")), "sam");
    }
}
