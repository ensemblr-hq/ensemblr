//! What a naming that failed leaves of a Project's repository.

use ensemblr_core::ProjectId;
use ensemblr_core::forge::{Forge, ForgeRepo};
use ensemblr_core::integrations::IssueSource;
use ensemblr_protocol::{PickupNotice, SourceProblem};

use super::Plan;
use crate::integrations::forge_issues::index::Mark;

/// A passing failure to ask GitHub.
fn unread() -> PickupNotice {
    PickupNotice::Unread {
        tracker: IssueSource::Github,
        problem: SourceProblem::GhFailed,
    }
}

#[test]
fn a_failed_naming_keeps_a_repository_of_the_same_mark_and_trusts_no_ambiguous_one() {
    let project = ProjectId::from_uuid(uuid::Uuid::from_u128(1));
    let repo = ForgeRepo::new(Forge::Github, "github.com", "acme/widgets");
    let mut plan = Plan::default();
    let counted = |plan: &Plan| {
        let count = |trusted| plan.index(trusted).repositories().len();
        (count(false), count(true))
    };
    plan.see(vec![Mark::of(project, "origin")]);
    assert_eq!(plan.names_due(false).len(), 1);

    plan.name(project, Ok(Some(repo)));
    assert_eq!(counted(&plan), (1, 1));
    plan.name(project, Err(unread()));
    assert_eq!(counted(&plan), (1, 1), "a passing failure changes nothing");
    plan.name(project, Err(PickupNotice::ForgeUnknown));
    assert_eq!(counted(&plan), (1, 0), "shown, and nothing acted on");

    plan.see(vec![Mark::of(project, "fork")]);
    assert_eq!(counted(&plan), (1, 0), "another remote authorizes nothing");
    assert_eq!(plan.names_due(false).len(), 1, "and is named at once");
    plan.name(project, Err(unread()));
    assert_eq!(counted(&plan), (0, 0), "a changed mark keeps nothing");
}
