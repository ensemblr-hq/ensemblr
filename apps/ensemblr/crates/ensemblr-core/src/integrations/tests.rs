use serde_json::json;

use super::{
    EnvNameProblem, IssueState, LinearIssueId, LinearIssueRef, LinearOrganizationId, LinearTeamId,
    SecretScope, TeamRef, TrackerKey, WorkflowState, completed_state, takers, team_claims,
    valid_env_name,
};
use crate::{ProjectId, Tracker};

fn project(n: u8) -> ProjectId {
    format!("0192f2a0-7c1e-7d3a-9b4e-0000000000{n:02}")
        .parse()
        .unwrap()
}

fn eng() -> TeamRef {
    TeamRef {
        id: LinearTeamId::new("team-uuid"),
        key: "ENG".to_owned(),
    }
}

fn state(name: &str, kind: &str, position: f64) -> WorkflowState {
    WorkflowState {
        id: name.to_lowercase(),
        name: name.to_owned(),
        kind: kind.to_owned(),
        position,
    }
}

#[test]
fn a_team_is_claimed_by_its_key_in_any_case_or_its_exact_id() {
    let team = eng();
    assert!(team_claims(&["eng".to_owned()], &team));
    assert!(team_claims(&["team-uuid".to_owned()], &team));
    assert!(!team_claims(&["TEAM-UUID".to_owned()], &team));
    assert!(!team_claims(&["OPS".to_owned()], &team));
}

#[test]
fn a_repository_that_names_no_team_takes_every_issue() {
    let ops = ["OPS".to_owned()];
    let eng_too = ["ENG".to_owned()];
    let repos = [
        (project(1), Some(&ops[..])),
        (project(2), None),
        (project(3), Some(&eng_too[..])),
        (project(4), Some(&[][..])),
    ];
    assert_eq!(takers(repos, &eng()), [project(2), project(3), project(4)]);
    assert_eq!(
        takers([(project(1), Some(&ops[..]))], &eng()),
        Vec::<ProjectId>::new()
    );
}

#[test]
fn the_completed_state_is_done_else_the_first_completed_one() {
    let states = [
        state("Shipped", "completed", 2.0),
        state("Done", "completed", 3.0),
        state("Canceled", "canceled", 1.0),
    ];
    assert_eq!(completed_state(&states).unwrap().name, "Done");
    let without_done = [
        state("Shipped", "completed", 2.0),
        state("Released", "completed", 1.0),
    ];
    assert_eq!(completed_state(&without_done).unwrap().name, "Released");
    assert!(completed_state(&[state("Todo", "unstarted", 0.0)]).is_none());
}

#[test]
fn only_completed_and_canceled_are_terminal_and_unknown_types_are_none() {
    assert!(IssueState::of_linear("completed").unwrap().is_terminal());
    assert!(IssueState::of_linear("canceled").unwrap().is_terminal());
    assert!(!IssueState::of_linear("started").unwrap().is_terminal());
    assert_eq!(IssueState::of_linear("paused"), None);
}

#[test]
fn an_env_name_is_a_shell_name_and_never_ensemblrs() {
    assert_eq!(valid_env_name("API_KEY"), Ok(()));
    assert_eq!(valid_env_name("_x1"), Ok(()));
    assert_eq!(valid_env_name(""), Err(EnvNameProblem::Empty));
    assert_eq!(valid_env_name("1X"), Err(EnvNameProblem::Charset));
    assert_eq!(valid_env_name("A-B"), Err(EnvNameProblem::Charset));
    assert_eq!(
        valid_env_name("ENSEMBLR_PORT"),
        Err(EnvNameProblem::Reserved)
    );
}

#[test]
fn the_wire_shapes_hold() {
    let key = TrackerKey::Github {
        repo: "o/n".to_owned(),
        number: 4,
    };
    assert_eq!(
        serde_json::to_value(&key).unwrap(),
        json!({"source": "github", "repo": "o/n", "number": 4})
    );
    assert_eq!(
        serde_json::to_value(SecretScope::Repository(project(1))).unwrap(),
        json!({"scope": "repository", "id": project(1).to_string()})
    );
    let tracker = Tracker::Linear(Box::new(LinearIssueRef {
        organization: LinearOrganizationId::new("org"),
        issue: LinearIssueId::new("issue"),
        identifier: "ENG-1".to_owned(),
        team: LinearTeamId::new("team"),
    }));
    let value = serde_json::to_value(&tracker).unwrap();
    assert_eq!(
        value,
        json!({"kind": "linear", "organization": "org", "issue": "issue",
               "identifier": "ENG-1", "team": "team"})
    );
    assert_eq!(serde_json::from_value::<Tracker>(value).unwrap(), tracker);
}
