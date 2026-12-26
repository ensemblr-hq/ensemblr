use serde_json::json;

use super::{
    EnvNameProblem, IssueSource, IssueState, LinearIssueId, LinearIssueRef, LinearOrganizationId,
    LinearTeamId, Person, SecretScope, TeamRef, TrackerIssue, TrackerKey, takers, team_claims,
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

/// Returns a GitHub row assigned to the user `assignee`, listed by an account
/// signed in as `viewer`.
fn listed(assignee: Option<&str>, viewer: Option<&str>) -> TrackerIssue {
    TrackerIssue {
        key: TrackerKey::Github {
            repo: "o/n".to_owned(),
            number: 4,
        },
        identifier: "#4".to_owned(),
        title: "Fix it".to_owned(),
        url: "https://github.com/o/n/issues/4".to_owned(),
        container: None,
        project_name: None,
        priority: 0,
        state: IssueState::Open,
        state_name: String::new(),
        assignee: assignee.map(|id| Person {
            id: id.to_owned(),
            name: id.to_owned(),
        }),
        viewer: viewer.map(str::to_owned),
        owner: None,
        account: None,
        takers: Vec::new(),
        updated_at: "2026-01-01T00:00:00Z".to_owned(),
    }
}

#[test]
fn an_issue_is_mine_by_the_account_that_listed_it() {
    assert!(listed(Some("u1"), Some("u1")).is_mine());
    assert!(!listed(Some("u2"), Some("u1")).is_mine());
    assert!(!listed(None, Some("u1")).is_mine());
    assert!(!listed(Some("u1"), None).is_mine());
    assert!(!listed(None, None).is_mine());
}

#[test]
fn a_rows_viewer_travels_and_a_row_without_one_still_decodes() {
    let row = listed(Some("u1"), Some("u1"));
    let mut wire = serde_json::to_value(&row).unwrap();
    assert_eq!(
        serde_json::from_value::<TrackerIssue>(wire.clone()).unwrap(),
        row
    );
    wire.as_object_mut().unwrap().remove("viewer");
    assert_eq!(
        serde_json::from_value::<TrackerIssue>(wire).unwrap().viewer,
        None
    );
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

/// Checks optional container names and the old team shape; takes no inputs and returns nothing.
#[test]
fn a_container_preserves_its_name_and_legacy_teams_default_it() {
    let legacy = json!({"id":"team-a", "key":"ENG"});
    let container: super::IssueContainer = serde_json::from_value(legacy.clone()).unwrap();
    assert_eq!(container.name, "");
    assert_eq!(serde_json::to_value(&container).unwrap(), legacy);
    let named = super::IssueContainer {
        name: "Engineering".to_owned(),
        ..container
    };
    let encoded = serde_json::to_value(&named).unwrap();
    assert_eq!(encoded["name"], "Engineering");
    assert_eq!(
        serde_json::from_value::<super::IssueContainer>(encoded).unwrap(),
        named
    );
}

/// Verifies kaneo and linear account selectors keep distinct wire forms; takes no inputs and returns nothing.
#[test]
fn kaneo_and_linear_account_selectors_keep_distinct_wire_forms() {
    use super::{KaneoAccountId, TrackerAccountRef};
    let id = "0192f2a0-7c1e-7d3a-9b4e-1f2a3b4c5d6e";
    let linear: TrackerAccountRef = serde_json::from_str(&format!("\"{id}\"")).unwrap();
    assert!(matches!(linear, TrackerAccountRef::Linear(_)));
    assert_eq!(serde_json::to_string(&linear).unwrap(), format!("\"{id}\""));
    let kaneo = TrackerAccountRef::Kaneo(id.parse::<KaneoAccountId>().unwrap());
    let tagged = format!(r#"{{"tracker":"kaneo","account":"{id}"}}"#);
    assert_eq!(serde_json::to_string(&kaneo).unwrap(), tagged);
    assert_eq!(
        serde_json::from_str::<TrackerAccountRef>(&tagged).unwrap(),
        kaneo
    );
}

/// Verifies kaneo domain variants round trip; takes no inputs and returns nothing.
#[test]
fn kaneo_domain_variants_round_trip() {
    use super::{KaneoIssueId, KaneoIssueRef, KaneoOrganizationId, KaneoProjectId};
    let issue = KaneoIssueRef {
        organization: KaneoOrganizationId::new("org"),
        issue: KaneoIssueId::new("issue"),
        key: "KAN-12".into(),
        project: KaneoProjectId::new("project"),
    };
    round_trip(&Tracker::Kaneo(Box::new(issue)));
    round_trip(&TrackerKey::Kaneo {
        organization: KaneoOrganizationId::new("org"),
        key: "KAN-12".into(),
    });
    round_trip(&IssueSource::Kaneo);
    round_trip(&crate::attachment::AttachmentKind::KaneoIssue);
    round_trip(&crate::setup::CheckId::Kaneo);
    round_trip(&crate::setup::CheckProblem::KaneoNotConnected);
    round_trip(&crate::setup::CheckProblem::KaneoUnreachable {
        project: "KAN".into(),
    });
}

/// Encodes and decodes `value`, asserting that the public serde contract preserves it.
fn round_trip<T: serde::Serialize + serde::de::DeserializeOwned + std::fmt::Debug + PartialEq>(
    value: &T,
) {
    let encoded = serde_json::to_string(value).unwrap();
    assert_eq!(&serde_json::from_str::<T>(&encoded).unwrap(), value);
}

/// Verifies kaneo projects are read and the schema recognizes the block; takes no inputs and returns nothing.
#[test]
fn kaneo_projects_are_read_and_the_schema_recognizes_the_block() {
    let parsed = crate::settings::parse("[kaneo]\nprojects = ['kan', 'project-uuid']\n");
    assert!(parsed.diagnostics.is_empty(), "{:?}", parsed.diagnostics);
    assert_eq!(parsed.settings.kaneo_projects, ["kan", "project-uuid"]);
    let schema: serde_json::Value =
        serde_json::from_str(include_str!("../../../../schemas/settings.schema.json")).unwrap();
    assert_eq!(
        schema["properties"]["kaneo"]["properties"]["projects"]["type"],
        "array"
    );
}

/// Verifies kaneo claims match keys case insensitively and ids exactly; takes no inputs and returns nothing.
#[test]
fn kaneo_claims_match_keys_case_insensitively_and_ids_exactly() {
    let team = super::KaneoProjectRef {
        id: super::KaneoProjectId::new("project-id"),
        key: "KAN".into(),
    };
    assert!(team_claims(&["kan".into()], &team));
    assert!(team_claims(&["project-id".into()], &team));
    assert!(!team_claims(&["PROJECT-ID".into()], &team));
    let claims = ["kan".into()];
    assert_eq!(
        takers([(project(1), Some(&claims[..])), (project(2), None)], &team),
        [project(1), project(2)]
    );
}

#[test]
fn every_tracker_goes_by_its_own_name() {
    let sources = [
        IssueSource::Kaneo,
        IssueSource::Linear,
        IssueSource::Github,
        IssueSource::Gitlab,
    ];
    assert_eq!(
        sources.map(IssueSource::name),
        ["Kaneo", "Linear", "GitHub", "GitLab"]
    );
}
