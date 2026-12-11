//! Quick start's owner, as plain data (phase 15 §1.6, phase 28): one list
//! for every forge the user is signed in to. Each host is a group of it, its
//! user first, then the organizations or groups, a blocked one disabled; the
//! row picked implies the forge and the host. The picker hides itself when
//! the list has one row or none. Both forges' owners come as [`ForgeOwners`].

use ensemblr_client::settings::{ForgeOwner, ForgeOwnerKind, ForgeOwners};
use ensemblr_core::forge::Forge;
use ensemblr_core::setup::{CheckId, SetupReport};

/// One row of the owner list: an owner of the host group at `group`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Entry {
    /// The index of the host group it belongs to.
    pub(crate) group: usize,
    /// The owner.
    pub(crate) owner: ForgeOwner,
}

/// What Quick start offers for the owner.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum OwnerChoice {
    /// No picker: at most one owner to publish under.
    Hidden,
    /// The picker over every group's rows.
    Picker {
        /// The rows, group by group, each group's user first.
        entries: Vec<Entry>,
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
/// GitLab host `glab` has an account on. Before the daemon has said, GitHub
/// alone; once it has, none when none is signed in: the Project then stays on
/// this computer.
///
/// # Arguments
///
/// * `report`: the latest Setup report, if the daemon sent one.
pub(crate) fn targets(report: Option<&SetupReport>) -> Vec<Target> {
    let github = report.is_none_or(|report| {
        report
            .checks
            .iter()
            .find(|check| check.id == CheckId::GhSignedIn)
            .is_none_or(|check| check.state.passes())
    });
    let github = github.then(|| Target {
        forge: Forge::Github,
        host: "github.com".to_owned(),
    });
    let gitlab = super::signed_in::signed_in_hosts(report)
        .into_iter()
        .map(|host| Target {
            forge: Forge::Gitlab,
            host,
        });
    github.into_iter().chain(gitlab).collect()
}

/// The rows of the owner list.
///
/// # Arguments
///
/// * `groups`: each host group's owners, `None` while they are unknown.
pub(crate) fn entries<'a>(groups: impl IntoIterator<Item = Option<&'a ForgeOwners>>) -> Vec<Entry> {
    groups
        .into_iter()
        .enumerate()
        .flat_map(|(group, owners)| {
            owners.into_iter().flat_map(move |owners| {
                owners.owners.iter().map(move |owner| Entry {
                    group,
                    owner: owner.clone(),
                })
            })
        })
        .collect()
}

/// The owner a group is published under unless the user picks another: the
/// one used last when it can take a project, else the user.
pub(crate) fn default_pick(owners: &ForgeOwners) -> Option<String> {
    let user = owners
        .owners
        .iter()
        .find(|owner| owner.kind == ForgeOwnerKind::User)
        .map(|owner| owner.path.clone());
    owners
        .last
        .clone()
        .filter(|last| {
            owners
                .owners
                .iter()
                .any(|owner| owner.path == *last && owner.blocked.is_none())
        })
        .or(user)
}

#[cfg(any(test, feature = "ui-snapshots"))]
pub(crate) mod testing {
    use ensemblr_client::settings::{ForgeOwner, ForgeOwnerKind, ForgeOwners, OwnerBlock};

    /// The user, then two organizations, one of them Owners only.
    pub(crate) fn owners(last: Option<&str>) -> ForgeOwners {
        let owner = |login: &str, kind, blocked| ForgeOwner {
            path: login.to_owned(),
            name: login.to_owned(),
            kind,
            blocked,
        };
        ForgeOwners {
            owners: vec![
                owner("sam", ForgeOwnerKind::User, None),
                owner("ensemblr-hq", ForgeOwnerKind::Group, None),
                owner(
                    "ledgerline",
                    ForgeOwnerKind::Group,
                    Some(OwnerBlock::OwnersOnly),
                ),
            ],
            last: last.map(str::to_owned),
        }
    }

    /// A self-managed host's user and one group.
    pub(crate) fn self_managed_owners() -> ForgeOwners {
        let owner = |path: &str, kind| ForgeOwner {
            path: path.to_owned(),
            name: path.to_owned(),
            kind,
            blocked: None,
        };
        ForgeOwners {
            owners: vec![
                owner("sam.k", ForgeOwnerKind::User),
                owner("corp/tools", ForgeOwnerKind::Group),
            ],
            last: None,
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
    use ensemblr_client::settings::{ForgeOwner, ForgeOwnerKind, ForgeOwners};

    use super::testing::{gitlab_owners, owners, self_managed_owners};
    use super::{default_pick, entries};

    #[test]
    fn the_owner_used_last_is_chosen_unless_it_cant_take_a_repository() {
        assert_eq!(
            default_pick(&owners(Some("ensemblr-hq"))).as_deref(),
            Some("ensemblr-hq")
        );
        assert_eq!(
            default_pick(&owners(Some("ledgerline"))).as_deref(),
            Some("sam")
        );
        assert_eq!(default_pick(&owners(None)).as_deref(), Some("sam"));
    }

    #[test]
    fn gitlab_groups_pick_by_their_full_path() {
        assert_eq!(
            default_pick(&gitlab_owners(Some("acme/platform"))).as_deref(),
            Some("acme/platform")
        );
        assert_eq!(
            default_pick(&gitlab_owners(Some("acme/legal"))).as_deref(),
            Some("sam")
        );
    }

    #[test]
    fn a_host_with_no_owner_to_pick_gives_none() {
        let empty = ForgeOwners {
            owners: Vec::<ForgeOwner>::new(),
            last: None,
        };
        assert_eq!(default_pick(&empty), None);
    }

    #[test]
    fn the_rows_run_group_by_group_and_skip_unknown_groups() {
        let (github, gitlab) = (owners(None), self_managed_owners());
        let rows = entries([Some(&github), None, Some(&gitlab)]);

        let groups: Vec<usize> = rows.iter().map(|row| row.group).collect();
        assert_eq!(groups, [0, 0, 0, 2, 2]);
        assert_eq!(rows[3].owner.kind, ForgeOwnerKind::User);
    }
}
