//! The two pickers of a Project's branches, from `ListBranches`: a
//! Workspace's Base branch, searched as it is typed, and Repository → Git's
//! Branch from. Plain data: no GPUI, no I/O.

use ensemblr_client::BranchInfo;

use crate::model::create_from;

/// One branch the Base branch picker offers.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct BaseChoice {
    /// Its short name, which `SetBase` takes.
    pub(crate) name: String,
    /// Only the remote has it.
    pub(crate) remote_only: bool,
    /// It is the Workspace's Base branch now.
    pub(crate) current: bool,
}

/// The branches whose name holds `text`, in the daemon's order, without
/// the Workspace's `own` branch, which can't be its own base; the one that
/// is its `base` now marked.
pub(crate) fn base_choices(
    branches: &[BranchInfo],
    own: &str,
    base: Option<&str>,
    text: &str,
) -> Vec<BaseChoice> {
    create_from::branches(branches, text)
        .into_iter()
        .filter_map(|at| branches.get(at))
        .filter(|branch| branch.name != own)
        .map(|branch| BaseChoice {
            name: branch.name.clone(),
            remote_only: !branch.local,
            current: base == Some(branch.name.as_str()),
        })
        .collect()
}

/// Branch from's branches after its first choice, the default: the
/// Project's, in the daemon's order, and the user's `chosen` one first when
/// the list doesn't have it, so a branch that is gone still shows as kept.
pub(crate) fn branch_from_names(branches: &[BranchInfo], chosen: Option<&str>) -> Vec<String> {
    let missing = chosen
        .filter(|chosen| !chosen.is_empty())
        .filter(|chosen| branches.iter().all(|branch| branch.name != *chosen));
    missing
        .map(str::to_owned)
        .into_iter()
        .chain(branches.iter().map(|branch| branch.name.clone()))
        .collect()
}

#[cfg(test)]
mod tests {
    use ensemblr_client::BranchInfo;

    use super::{BaseChoice, base_choices, branch_from_names};

    fn branch(name: &str, local: bool) -> BranchInfo {
        BranchInfo {
            name: name.to_owned(),
            local,
            remote: true,
            default: false,
            checked_out: false,
            updated: 0,
        }
    }

    fn listed() -> Vec<BranchInfo> {
        vec![
            branch("main", true),
            branch("you/work", true),
            branch("release/2.0", false),
        ]
    }

    #[test]
    fn the_base_picker_leaves_out_the_own_branch_and_marks_the_current_base() {
        let choices = base_choices(&listed(), "you/work", Some("main"), "");

        assert_eq!(
            choices,
            [
                BaseChoice {
                    name: "main".to_owned(),
                    remote_only: false,
                    current: true,
                },
                BaseChoice {
                    name: "release/2.0".to_owned(),
                    remote_only: true,
                    current: false,
                },
            ]
        );
    }

    #[test]
    fn the_base_picker_finds_branches_by_what_was_typed() {
        let names: Vec<String> = base_choices(&listed(), "you/work", None, " RELEASE ")
            .into_iter()
            .map(|choice| choice.name)
            .collect();

        assert_eq!(names, ["release/2.0"]);
        assert_eq!(
            base_choices(&listed(), "you/work", None, "nothing"),
            Vec::new()
        );
    }

    #[test]
    fn branch_from_lists_every_branch_and_keeps_a_chosen_one_that_is_gone() {
        assert_eq!(
            branch_from_names(&listed(), Some("main")),
            ["main", "you/work", "release/2.0"]
        );
        assert_eq!(
            branch_from_names(&listed(), Some("gone")),
            ["gone", "main", "you/work", "release/2.0"]
        );
        assert_eq!(branch_from_names(&listed(), Some("")).len(), 3);
        assert_eq!(branch_from_names(&[], None), Vec::<String>::new());
    }
}
