//! Quick start's GitHub owner, as plain data (phase 15 §1.6): the picker
//! lists the user, then the organizations, a blocked one disabled; the one
//! used last is chosen, else the user. It hides itself when `gh` can't say
//! (missing or signed out) or the user has no organization.

use ensemblr_client::settings::{GhOwner, GhOwners, OwnerKind};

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
        owners: Vec<GhOwner>,
        /// The chosen one's login.
        selected: String,
    },
}

/// The choice `owners` gives; `None` when `gh` couldn't list any.
pub(crate) fn choice(owners: Option<&GhOwners>) -> OwnerChoice {
    let Some(owners) = owners else {
        return OwnerChoice::Hidden { owner: None };
    };
    let user = owners
        .owners
        .iter()
        .find(|owner| owner.kind == OwnerKind::User)
        .map(|owner| owner.login.clone());
    let organizations = owners
        .owners
        .iter()
        .any(|owner| owner.kind == OwnerKind::Organization);
    if !organizations {
        return OwnerChoice::Hidden { owner: user };
    }
    let usable = |login: &str| {
        owners
            .owners
            .iter()
            .any(|owner| owner.login == login && owner.blocked.is_none())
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
    use ensemblr_client::settings::{GhOwner, GhOwners, OwnerBlock, OwnerKind};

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
}

#[cfg(test)]
mod tests {
    use ensemblr_client::settings::{GhOwner, GhOwners, OwnerKind};

    use super::testing::owners;
    use super::{OwnerChoice, choice};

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
            choice(Some(&alone)),
            OwnerChoice::Hidden {
                owner: Some("sam".to_owned())
            }
        );
        assert_eq!(choice(None), OwnerChoice::Hidden { owner: None });
    }

    #[test]
    fn the_owner_used_last_is_chosen_unless_it_cant_take_a_repository() {
        let picked = |last| match choice(Some(&owners(last))) {
            OwnerChoice::Picker { selected, .. } => selected,
            OwnerChoice::Hidden { .. } => panic!("no picker"),
        };

        assert_eq!(picked(Some("ensemblr-hq")), "ensemblr-hq");
        assert_eq!(picked(Some("ledgerline")), "sam");
        assert_eq!(picked(None), "sam");
    }
}
