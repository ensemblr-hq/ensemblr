//! Shared issue sources are checked at selection and every start.

use super::repositories::{clear, fire, pin};
use super::*;

/// Returns a Linear project with `id` and the allowed `teams` in organization acme.
fn project(id: &str, teams: &[&str]) -> TakesFrom {
    TakesFrom::LinearProject {
        organization: "acme".into(),
        id: id.into(),
        name: id.into(),
        teams: teams.iter().map(|id| (*id).into()).collect(),
    }
}

/// Returns team `id` in organization acme.
fn team(id: &str) -> TakesFrom {
    TakesFrom::LinearTeam {
        organization: "acme".into(),
        id: id.into(),
        name: id.into(),
    }
}

/// Returns a Fleet with R and S on Machine 1 and their sources published there.
fn sharing(r: TakesFrom, s: TakesFrom) -> FleetList {
    let mut list = pin(&fleet(), &[], 1);
    list.takes.insert(
        key(1),
        (
            1,
            BTreeMap::from([
                ("r".into(), BTreeSet::from([r])),
                ("s".into(), BTreeSet::from([s])),
            ]),
        ),
    );
    list
}

/// Asserts a move splitting `a` and `b` is refused in either direction.
fn clashes(a: TakesFrom, b: TakesFrom) {
    for (a, b) in [(a.clone(), b.clone()), (b, a)] {
        assert!(
            matches!(select(&sharing(a, b), &["r".into()], Some(key(2)), key(1)), Err(Held::SharedIssues { machine, .. }) if machine == key(1))
        );
    }
}

/// Asserts a move splitting `a` and `b` is allowed in either direction.
fn apart(a: TakesFrom, b: TakesFrom) {
    for (a, b) in [(a.clone(), b.clone()), (b, a)] {
        assert!(select(&sharing(a, b), &["r".into()], Some(key(2)), key(1)).is_ok());
    }
}

/// Verifies two projects of one organization run apart.
#[test]
fn two_projects_of_one_organization_run_apart() {
    let list = sharing(project("website", &[]), project("service", &[]));
    let split = clear(&pin(&list, &["r"], 2), Some("r"));
    assert_eq!(fire(&split, Some("r"), 2), Ok(()));
    assert_eq!(fire(&split, Some("s"), 1), Ok(()));
}

/// Verifies a team meets a project unless it is narrowed.
#[test]
fn a_team_meets_a_project_unless_it_is_narrowed() {
    clashes(team("studio"), project("website", &[]));
    clashes(team("studio"), project("website", &["studio"]));
    apart(team("studio"), project("website", &["build"]));
    apart(team("studio"), team("build"));
}

/// Verifies project narrowing and organization boundaries are symmetric.
#[test]
fn project_narrowing_and_organization_boundaries_are_symmetric() {
    clashes(project("website", &[]), project("website", &["studio"]));
    clashes(
        project("website", &["studio", "build"]),
        project("website", &["build"]),
    );
    apart(
        project("website", &["studio"]),
        project("website", &["build"]),
    );
    let foreign = TakesFrom::LinearTeam {
        organization: "other".into(),
        id: "studio".into(),
        name: "studio".into(),
    };
    apart(team("studio"), foreign);
}

/// Verifies kaneo and forge use their own identities.
#[test]
fn kaneo_and_forge_use_their_own_identities() {
    let kaneo = |id: &str| TakesFrom::KaneoProject {
        organization: "acme".into(),
        id: id.into(),
        name: id.into(),
    };
    clashes(kaneo("website"), kaneo("website"));
    apart(kaneo("website"), kaneo("service"));
    apart(team("website"), kaneo("website"));
    clashes(
        TakesFrom::Forge {
            repository: "Git.Test/Acme/Äpp".into(),
        },
        TakesFrom::Forge {
            repository: "git.test/acme/äpp".into(),
        },
    );
    apart(
        TakesFrom::Forge {
            repository: "git.test/acme/website".into(),
        },
        TakesFrom::Forge {
            repository: "git.test/acme/service".into(),
        },
    );
}

/// Verifies both can move together.
#[test]
fn both_can_move_together() {
    let list = sharing(team("studio"), team("studio"));
    let moved = pin(&list, &["r", "s"], 2);
    let paid = clear(&clear(&moved, Some("r")), Some("s"));
    assert_eq!(fire(&paid, Some("r"), 2), Ok(()));
    assert_eq!(fire(&paid, Some("s"), 2), Ok(()));
}

/// Verifies another repositorys old work holds even a joint move.
#[test]
fn another_repositorys_old_work_holds_even_a_joint_move() {
    let mut list = sharing(team("studio"), team("studio"));
    list.takes
        .insert(key(2), (1, list.takes[&key(1)].1.clone()));
    let moved = pin(&list, &["r", "s"], 2);
    let r_paid = clear(&moved, Some("r"));
    assert_eq!(
        fire(&r_paid, Some("r"), 2),
        Err(Held::WaitingFor {
            machines: vec![key(1)]
        })
    );
    assert_eq!(fire(&clear(&r_paid, Some("s")), Some("r"), 2), Ok(()));
}

/// Verifies a start rechecks newly published shared issues before unasked.
#[test]
fn a_start_rechecks_newly_published_shared_issues_before_unasked() {
    let list = sharing(team("studio"), team("build"));
    let split = clear(&pin(&list, &["r"], 2), Some("r"));
    let mut grown = split.clone();
    grown.takes.insert(
        key(2),
        (
            1,
            BTreeMap::from([("r".into(), BTreeSet::from([team("build")]))]),
        ),
    );
    assert!(
        matches!(may_fire(&grown, Some("r"), Some(key(2)), false, &BTreeSet::new()), Err(Held::SharedIssues { machine, .. }) if machine == key(1))
    );
    assert_eq!(fire(&split, Some("r"), 2), Ok(()));
}

/// Verifies a move counts sources at the target before it takes over.
#[test]
fn a_move_counts_sources_at_the_target_before_it_takes_over() {
    let mut list = sharing(team("studio"), team("build"));
    list.takes.insert(
        key(2),
        (
            1,
            BTreeMap::from([("r".into(), BTreeSet::from([team("build")]))]),
        ),
    );
    assert!(matches!(
        select(&list, &["r".into()], Some(key(2)), key(1)),
        Err(Held::SharedIssues { .. })
    ));
}

/// Returns `list` with Machine 2's unknown work in the Workspace `Fix the login`.
fn unattributed(mut list: FleetList) -> FleetList {
    let unknown = TakesFrom::Forge {
        repository: String::new(),
    };
    let rows = BTreeMap::from([("Fix the login".into(), BTreeSet::from([unknown]))]);
    list.takes.insert(key(2), (1, rows));
    list
}

/// Verifies unknown work of a Machine that runs a repository holds every scope,
/// commands included, and names its Workspace.
#[test]
fn unknown_work_of_a_machine_that_runs_something_holds_every_scope() {
    let own = pin(&pin(&fleet(), &[], 1), &["r"], 2);
    let mut list = unattributed(clear(&clear(&own, None), Some("r")));
    for scope in [None, Some("unrelated")] {
        assert!(
            matches!(fire(&list, scope, 1), Err(Held::SharedIssues { machine, repository, .. }) if machine == key(2) && repository == "Fix the login")
        );
    }
    list.takes.clear();
    assert_eq!(fire(&list, Some("unrelated"), 1), Ok(()));
}

/// Verifies unknown work holds nobody once its Machine is given up.
#[test]
fn unknown_work_of_a_machine_that_was_given_up_holds_nobody() {
    let list = unattributed(clear(&pin(&pin(&fleet(), &[], 2), &[], 1), None));
    for scope in [None, Some("r")] {
        assert_eq!(fire(&list, scope, 1), Ok(()));
    }
}

/// Verifies work can be moved away from a Machine whose own work is unknown.
#[test]
fn unknown_work_refuses_no_choice() {
    let list = unattributed(pin(&fleet(), &[], 2));
    for repositories in [vec![], vec!["r".to_owned()]] {
        assert!(select(&list, &repositories, Some(key(1)), key(1)).is_ok());
    }
}
