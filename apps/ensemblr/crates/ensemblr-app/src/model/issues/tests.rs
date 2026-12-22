use ensemblr_core::integrations::{
    ContainerId, IssueState, LinearIssueId, LinearOrganizationId, TeamRef, TrackerIssue, TrackerKey,
};

use super::{IssuesModel, StateKey};

/// Builds a fixture row from `identifier` and `updated_at`; returns the issue.
fn issue(identifier: &str, updated_at: &str) -> TrackerIssue {
    TrackerIssue {
        key: TrackerKey::Linear {
            organization: LinearOrganizationId::new("org"),
            issue: LinearIssueId::new(identifier),
        },
        identifier: identifier.to_owned(),
        title: format!("Title {identifier}"),
        url: format!("https://linear.app/acme/issue/{identifier}"),
        container: None,
        project_name: Some("Desktop".to_owned()),
        priority: 2,
        state: IssueState::Started,
        state_name: String::new(),
        assignee: None,
        viewer: None,
        owner: Some("Acme".to_owned().into()),
        account: Some("00000000-0000-0000-0000-000000000001".parse().unwrap()),
        takers: Vec::new(),
        updated_at: updated_at.to_owned(),
    }
}

#[test]
fn rows_are_newest_first_and_reset_restores_the_window() {
    let mut model = IssuesModel::default();
    model.filter.account = Some("00000000-0000-0000-0000-000000000002".parse().unwrap());
    model.set_list(
        vec![
            issue("ENG-1", "2026-01-01T00:00:00Z"),
            issue("ENG-2", "2026-02-01T00:00:00Z"),
        ],
        Vec::new(),
    );
    assert_eq!(model.issues[0].identifier, "ENG-2");
    model.reset_filter();
    assert!(model.filter.account.is_none());
    assert!(model.filter.team.is_none());
}

#[test]
fn the_surface_keeps_its_assignee_filter() {
    use super::AssigneeFilter;

    let mut model = IssuesModel::default();
    let mut unassigned = issue("ENG-3", "2026-03-01T00:00:00Z");
    unassigned.assignee = None;
    let mut assigned = issue("ENG-4", "2026-04-01T00:00:00Z");
    assigned.assignee = Some(ensemblr_core::integrations::Person {
        id: "p".to_owned(),
        name: "Someone".to_owned(),
    });
    model.set_list(vec![assigned, unassigned], Vec::new());
    model.assignee = AssigneeFilter::Unassigned;
    assert_eq!(model.shown()[0].identifier, "ENG-3");
}

/// Checks team and scope cycling; takes no inputs and returns nothing.
#[test]
fn team_and_scope_filters_cycle_back_to_the_bounded_window() {
    let mut model = IssuesModel::default();
    let mut first = issue("ENG-1", "2026-03-01T00:00:00Z");
    first.container = Some(
        TeamRef {
            id: ensemblr_core::integrations::LinearTeamId::new("team-eng"),
            key: "ENG".to_owned(),
        }
        .into(),
    );
    let mut second = issue("OPS-1", "2026-04-01T00:00:00Z");
    second.container = Some(
        TeamRef {
            id: ensemblr_core::integrations::LinearTeamId::new("team-ops"),
            key: "OPS".to_owned(),
        }
        .into(),
    );
    model.set_list(vec![first, second], Vec::new());

    let teams = model.team_options();
    assert!(!model.filtered());
    let keys: Vec<_> = teams.iter().map(|(_, key)| key.as_str()).collect();
    assert_eq!(keys, ["All teams", "ENG", "OPS"]);
    model.set_team(teams[2].0.clone());
    assert_eq!(model.team_label(), "OPS");
    model.set_team(None);
    assert_eq!(model.team_label(), "All teams");
}

/// Builds a fixture row from `identifier` and team `key`; returns the issue.
fn team_issue(identifier: &str, key: &str) -> TrackerIssue {
    let mut row = issue(identifier, "2026-03-01T00:00:00Z");
    row.container = Some(
        TeamRef {
            id: ensemblr_core::integrations::LinearTeamId::new(format!(
                "team-{}",
                key.to_lowercase()
            )),
            key: key.to_owned(),
        }
        .into(),
    );
    row
}

fn team_keys(model: &IssuesModel) -> Vec<String> {
    model
        .team_options()
        .into_iter()
        .map(|(_, key)| key)
        .collect()
}

#[test]
fn picking_a_team_leaves_every_other_team_in_the_menu() {
    let mut model = IssuesModel::default();
    model.set_list(
        vec![team_issue("ENG-1", "ENG"), team_issue("OPS-1", "OPS")],
        Vec::new(),
    );
    let ops = model.team_options()[2].0.clone();
    model.set_team(ops);
    // The daemon answers a team's pick with that team's rows alone.
    model.set_list(vec![team_issue("OPS-1", "OPS")], Vec::new());

    assert_eq!(team_keys(&model), ["All teams", "ENG", "OPS"]);
    assert_eq!(model.team_label(), "OPS");
}

#[test]
fn a_team_the_rows_never_showed_is_known_from_the_organizations_metadata() {
    use ensemblr_client::integrations::{ContainerChoice, IssueMetadata};

    let account = "00000000-0000-0000-0000-000000000001".parse().unwrap();
    let mut model = IssuesModel::default();
    model.set_list(vec![team_issue("OPS-1", "OPS")], Vec::new());
    model.set_metadata(
        account,
        IssueMetadata {
            account,
            viewer: ensemblr_core::integrations::Person {
                id: "me".to_owned(),
                name: "Ada".to_owned(),
            },
            containers: ["ENG", "OPS", "QA"]
                .map(|key| ContainerChoice {
                    id: ContainerId::from(format!("team-{}", key.to_lowercase())),
                    key: key.to_owned(),
                    name: key.to_owned(),
                    states: Vec::new(),
                })
                .to_vec(),
            users: Vec::new(),
            projects: Vec::new(),
            labels: Vec::new(),
        },
    );
    assert_eq!(team_keys(&model), ["All teams", "ENG", "OPS", "QA"]);
}

fn shown_ids(model: &IssuesModel) -> Vec<String> {
    model
        .shown()
        .iter()
        .map(|issue| issue.identifier.clone())
        .collect()
}

fn titled(identifier: &str, title: &str) -> TrackerIssue {
    let mut row = issue(identifier, "2026-03-01T00:00:00Z");
    title.clone_into(&mut row.title);
    row
}

fn searchable() -> IssuesModel {
    let mut model = IssuesModel::default();
    model.set_list(
        vec![
            titled("TSC-123", "Fix the login redirect"),
            titled("TSC-45", "Sync cache for Linear"),
            titled("ENG-1230", "Login page copy"),
        ],
        Vec::new(),
    );
    model
}

#[test]
fn search_matches_titles_ignoring_case_and_word_order() {
    let mut model = searchable();
    model.set_search("  LOGIN ");
    assert_eq!(shown_ids(&model), ["TSC-123", "ENG-1230"]);
    model.set_search("redirect login");
    assert_eq!(shown_ids(&model), ["TSC-123"]);
    model.set_search("");
    assert_eq!(shown_ids(&model).len(), 3);
}

#[test]
fn search_matches_an_identifier_or_its_number() {
    let mut model = searchable();
    model.set_search("tsc-123");
    assert_eq!(shown_ids(&model), ["TSC-123"]);
    model.set_search("45");
    assert_eq!(shown_ids(&model), ["TSC-45"]);
    model.set_search("#123");
    assert_eq!(shown_ids(&model), ["TSC-123", "ENG-1230"]);
    model.set_search("nothing like this");
    assert_eq!(shown_ids(&model), Vec::<String>::new());
}

#[test]
fn search_hits_from_linear_join_the_list_only_for_the_query_they_answer() {
    let mut model = searchable();
    model.set_search("billing");
    model.set_found(
        "billing",
        vec![
            titled("OPS-9", "Invoice export"),
            titled("TSC-45", "Sync cache for Linear"),
        ],
    );
    // An issue outside the loaded window shows once; a loaded one isn't doubled.
    assert_eq!(shown_ids(&model), ["TSC-45", "OPS-9"]);

    model.set_search("billing run");
    assert!(
        shown_ids(&model).is_empty(),
        "an older answer is not this query's"
    );
    model.set_search("");
    assert_eq!(shown_ids(&model).len(), 3, "and clearing drops the hits");
}

#[test]
///
/// An account from an older daemon has no id and matches no one.
fn me_is_who_each_linear_account_is_signed_in_as() {
    use ensemblr_client::integrations::{
        IntegrationsInfo, KeyringState, LinearAccountInfo, TrackerAccountState,
    };
    let account = |viewer_id: &str| LinearAccountInfo {
        capabilities: ensemblr_core::integrations::IssueCapabilities {
            label_filter: true,
            assignee_filter: true,
            search: true,
            create: true,
            update_state: true,
            container_filter: true,
            update_assignee: true,
            update_priority: true,
            comments: true,
            assets: true,
        },
        id: "00000000-0000-0000-0000-000000000001".parse().unwrap(),
        organization: LinearOrganizationId::new("org"),
        organization_name: "Acme".to_owned(),
        url_key: "acme".to_owned(),
        viewer_id: viewer_id.to_owned(),
        viewer_name: "Ada".to_owned(),
        state: TrackerAccountState::Connected,
    };
    let mut model = IssuesModel::default();
    assert_eq!(model.me(), Vec::new());
    model.info = Some(IntegrationsInfo {
        kaneo: Vec::new(),
        keyring: KeyringState::Memory,
        linear_client_id: true,
        linear: vec![account("user-ada"), account("")],
        infisical: Vec::new(),
        fleet: None,
    });
    let me = model.me();
    assert_eq!(me.len(), 1);
    assert_eq!(me[0].id, "user-ada");
}

#[test]
fn assigned_to_me_matches_the_viewer_id_not_the_display_name() {
    use ensemblr_client::integrations::{
        IntegrationsInfo, KeyringState, LinearAccountInfo, TrackerAccountState,
    };
    use ensemblr_core::integrations::Person;

    use super::AssigneeFilter;
    let mut model = IssuesModel {
        info: Some(IntegrationsInfo {
            kaneo: Vec::new(),
            keyring: KeyringState::Memory,
            linear_client_id: true,
            linear: vec![LinearAccountInfo {
                capabilities: ensemblr_core::integrations::IssueCapabilities {
                    label_filter: true,
                    assignee_filter: true,
                    search: true,
                    create: true,
                    update_state: true,
                    container_filter: true,
                    update_assignee: true,
                    update_priority: true,
                    comments: true,
                    assets: true,
                },
                id: "00000000-0000-0000-0000-000000000001".parse().unwrap(),
                organization: LinearOrganizationId::new("org"),
                organization_name: "Acme".to_owned(),
                url_key: "acme".to_owned(),
                viewer_id: "user-ada".to_owned(),
                viewer_name: "Ada".to_owned(),
                state: TrackerAccountState::Connected,
            }],
            infisical: Vec::new(),
            fleet: None,
        }),
        ..IssuesModel::default()
    };
    let assigned = |identifier: &str, id: &str| {
        let mut row = issue(identifier, "2026-03-01T00:00:00Z");
        row.assignee = Some(Person {
            id: id.to_owned(),
            name: "Ada".to_owned(),
        });
        row
    };
    model.set_list(
        vec![
            assigned("ENG-1", "user-other"),
            assigned("ENG-2", "user-ada"),
        ],
        Vec::new(),
    );
    model.assignee = AssigneeFilter::Me;
    assert_eq!(shown_ids(&model), ["ENG-2"]);
}

#[test]
fn a_filter_change_drops_the_search_hits() {
    let mut model = searchable();
    model.set_search("billing");
    model.set_found("billing", vec![titled("OPS-9", "Invoice export")]);
    assert!(model.found.is_some());
    model.set_account(None);
    assert!(model.found.is_none());
    model.set_found("billing", vec![titled("OPS-9", "Invoice export")]);
    model.set_team(None);
    assert!(model.found.is_none());
    model.set_found("billing", vec![titled("OPS-9", "Invoice export")]);
    model.reset_filter();
    assert!(model.found.is_none(), "and so does Reset");
}

fn named(identifier: &str, state: IssueState, name: &str) -> TrackerIssue {
    let mut row = issue(identifier, "2026-03-01T00:00:00Z");
    row.state = state;
    name.clone_into(&mut row.state_name);
    row
}

#[test]
fn the_state_filter_offers_each_state_by_name_in_workflow_order() {
    let mut model = IssuesModel::default();
    model.set_list(
        vec![
            named("ENG-1", IssueState::Started, "In Review"),
            named("ENG-2", IssueState::Backlog, "Backlog"),
            named("ENG-3", IssueState::Started, "In Progress"),
            named("ENG-4", IssueState::Started, "In Progress"),
            // A row cached before names were kept goes by its type.
            named("ENG-5", IssueState::Completed, ""),
        ],
        Vec::new(),
    );
    let names: Vec<_> = model
        .state_options()
        .into_iter()
        .map(|(_, name)| name)
        .collect();
    assert_eq!(
        names,
        [
            "All states",
            "In Progress",
            "In Review",
            "Backlog",
            "Completed"
        ]
    );

    model.state = Some(StateKey::Named("In Progress".to_owned()));
    let shown: Vec<_> = model
        .shown()
        .iter()
        .map(|issue| issue.identifier.clone())
        .collect();
    assert_eq!(shown.len(), 2);
    assert!(shown.iter().all(|id| id == "ENG-3" || id == "ENG-4"));
    assert!(model.filtered());
    model.reset_filter();
    assert!(model.state.is_none() && !model.filtered());
}

#[test]
fn one_state_two_trackers_spell_differently_is_one_filter() {
    let linear = named("ENG-1", IssueState::Unstarted, "Todo");
    let kaneo = named("APP-1", IssueState::Unstarted, "To Do");
    let review = named("ENG-2", IssueState::Started, "In Review");
    for rows in [
        vec![linear.clone(), kaneo.clone(), review.clone()],
        vec![review, kaneo, linear],
    ] {
        let mut model = IssuesModel::default();
        model.set_list(rows, Vec::new());
        let names: Vec<_> = model
            .state_options()
            .into_iter()
            .map(|(_, name)| name)
            .collect();
        assert_eq!(names, ["All states", "In Review", "To Do"]);

        model.state = Some(StateKey::Named("Todo".to_owned()));
        let mut shown: Vec<_> = model
            .shown()
            .iter()
            .map(|issue| issue.identifier.clone())
            .collect();
        shown.sort_unstable();
        assert_eq!(shown, ["APP-1", "ENG-1"]);
    }
}

#[test]
fn an_unnamed_backlog_and_a_state_named_backlog_are_two_filters() {
    let mut model = IssuesModel::default();
    let mut unnamed = named("ENG-1", IssueState::Backlog, "");
    unnamed.state_name.clear();
    model.set_list(
        vec![unnamed, named("ENG-2", IssueState::Started, "Backlog")],
        Vec::new(),
    );
    assert_eq!(model.state_options().len(), 3);

    model.state = Some(StateKey::Named("Backlog".to_owned()));
    let shown: Vec<_> = model
        .shown()
        .iter()
        .map(|row| row.identifier.clone())
        .collect();
    assert_eq!(shown, ["ENG-2"]);
    model.state = Some(StateKey::Kind {
        kind: IssueState::Backlog,
    });
    let shown: Vec<_> = model
        .shown()
        .iter()
        .map(|row| row.identifier.clone())
        .collect();
    assert_eq!(shown, ["ENG-1"]);
}

#[test]
fn a_saved_english_label_for_an_unnamed_state_becomes_its_type() {
    let mut model = IssuesModel {
        state: Some(StateKey::Named("Backlog".to_owned())),
        ..IssuesModel::default()
    };
    model.set_list(vec![named("ENG-1", IssueState::Backlog, "")], Vec::new());
    assert_eq!(
        model.state,
        Some(StateKey::Kind {
            kind: IssueState::Backlog
        })
    );

    let mut model = IssuesModel {
        state: Some(StateKey::Named("Backlog".to_owned())),
        ..IssuesModel::default()
    };
    model.set_list(
        vec![
            named("ENG-1", IssueState::Backlog, ""),
            named("ENG-2", IssueState::Started, "Backlog"),
        ],
        Vec::new(),
    );
    assert_eq!(model.state, Some(StateKey::Named("Backlog".to_owned())));
}

/// Checks that an open issue remains visible after filters exclude it; takes no inputs.
#[test]
fn the_open_issue_stays_listed_though_the_filters_leave_it_out() {
    use super::OpenIssue;

    let mut model = IssuesModel::default();
    let done = named("ENG-9", IssueState::Completed, "Done");
    model.set_list(
        vec![named("ENG-1", IssueState::Started, "In Progress")],
        Vec::new(),
    );
    model.state = Some(StateKey::Named("In Progress".to_owned()));
    model.open = Some(OpenIssue {
        account: done.account,
        identifier: "ENG-9".to_owned(),
    });
    assert_eq!(model.open_index(), None, "not before its detail arrives");

    model.detail = Some(ensemblr_client::integrations::IssueDetail {
        due_date: None,
        issue: done,
        state_id: "done".to_owned(),
        state_name: "Done".to_owned(),
        description: None,
        comments: Vec::new(),
        labels: Vec::new(),
        comments_incomplete: false,
        cycle: None,
        branch_name: None,
    });
    // Done sorts after the started row.
    assert_eq!(model.open_index(), Some(1));
    assert_eq!(model.shown()[1].identifier, "ENG-9");
}

#[test]
fn linear_is_connected_once_an_account_is_on_this_computer() {
    use ensemblr_client::integrations::{IntegrationsInfo, KeyringState};
    let mut model = IssuesModel::default();
    assert!(!model.connected());
    model.info = Some(IntegrationsInfo {
        kaneo: Vec::new(),
        keyring: KeyringState::Unavailable {
            problem: ensemblr_client::integrations::KeyringProblem::NoKeyring,
        },
        linear_client_id: true,
        linear: Vec::new(),
        infisical: Vec::new(),
        fleet: None,
    });
    assert!(!model.connected(), "the feed, but no account");
}

/// A detail of `issue`, as the pane holds it, opened in `model`.
fn open_in(model: &mut IssuesModel, issue: TrackerIssue) {
    use ensemblr_client::integrations::IssueDetail;

    model.open = Some(super::OpenIssue {
        account: issue.account,
        identifier: issue.identifier.clone(),
    });
    model.detail = Some(IssueDetail {
        due_date: None,
        issue,
        state_id: String::new(),
        state_name: String::new(),
        description: None,
        comments: Vec::new(),
        labels: Vec::new(),
        comments_incomplete: false,
        cycle: None,
        branch_name: None,
    });
}

/// The titles of `model`'s shown rows.
fn shown_titles(model: &IssuesModel) -> Vec<String> {
    model
        .shown()
        .into_iter()
        .map(|row| row.title.clone())
        .collect()
}

#[test]
fn a_hit_fresher_than_its_row_replaces_it_and_an_older_hit_does_not() {
    let mut model = IssuesModel::default();
    model.set_list(vec![issue("ENG-1", "2026-01-02T00:00:00Z")], Vec::new());
    model.set_search("eng");
    let mut newer = issue("ENG-1", "2026-01-03T00:00:00Z");
    "Renamed upstream".clone_into(&mut newer.title);
    model.set_found("eng", vec![newer]);
    assert_eq!(shown_titles(&model), ["Renamed upstream"]);

    let mut older = issue("ENG-1", "2026-01-01T00:00:00Z");
    "Stale hit".clone_into(&mut older.title);
    model.set_found("eng", vec![older]);
    assert_eq!(shown_titles(&model), ["Title ENG-1"]);
}

#[test]
fn the_open_detail_fresher_than_the_list_shows_in_place_before_the_filters() {
    use super::StateKey;

    let mut model = IssuesModel::default();
    model.set_list(
        vec![
            issue("ENG-1", "2026-01-01T00:00:00Z"),
            issue("ENG-2", "2026-01-01T00:00:00Z"),
        ],
        Vec::new(),
    );
    let mut moved = issue("ENG-1", "2026-01-05T00:00:00Z");
    moved.state = IssueState::Completed;
    "Done now".clone_into(&mut moved.state_name);
    open_in(&mut model, moved);
    model.state = Some(StateKey::Named("Done now".to_owned()));

    assert_eq!(shown_titles(&model), ["Title ENG-1"]);
    model.state = None;
    assert_eq!(shown_titles(&model), ["Title ENG-2", "Title ENG-1"]);
}

#[test]
fn the_open_issue_outside_the_list_and_the_filters_is_still_shown_once() {
    let mut model = IssuesModel::default();
    model.set_list(vec![issue("ENG-1", "2026-01-01T00:00:00Z")], Vec::new());
    open_in(&mut model, issue("ENG-9", "2026-01-09T00:00:00Z"));
    model.assignee = super::AssigneeFilter::Me;

    assert_eq!(shown_titles(&model), ["Title ENG-9"]);
    assert_eq!(model.open_index(), Some(0));
}

#[test]
fn a_quiet_take_leaves_the_spinners_and_the_failure_alone() {
    let mut model = IssuesModel {
        loading: true,
        refreshing: true,
        failure: Some("offline".to_owned()),
        ..IssuesModel::default()
    };
    let rows = vec![issue("ENG-1", "2026-01-01T00:00:00Z")];

    assert!(model.take_list(rows.clone(), Vec::new()));
    assert!(!model.take_list(rows, Vec::new()));
    assert!(model.loading && model.refreshing);
    assert_eq!(model.failure.as_deref(), Some("offline"));
}

/// Two connected organizations can both use the same team key.
#[test]
fn shared_team_keys_name_their_organizations_in_the_filter() {
    let mut model = IssuesModel::default();
    let first = team_issue("ENG-1", "ENG");
    let second = TrackerIssue {
        account: Some("00000000-0000-0000-0000-000000000002".parse().unwrap()),
        owner: Some("Northstar".to_owned().into()),
        container: Some(
            TeamRef {
                id: ensemblr_core::integrations::LinearTeamId::new("northstar-eng"),
                key: "ENG".to_owned(),
            }
            .into(),
        ),
        ..issue("ENG-2", "2026-04-01T00:00:00Z")
    };
    model.set_list(vec![first, second], Vec::new());
    assert_eq!(
        team_keys(&model),
        ["All teams", "ENG · Acme", "ENG · Northstar"]
    );
    model.set_team(Some(ContainerId::from("northstar-eng")));
    assert_eq!(model.team_label(), "ENG · Northstar");
}

/// The account `n` as the integrations feed names it.
fn account_id(n: u128) -> ensemblr_core::integrations::IssueAccountId {
    ensemblr_core::integrations::IssueAccountId::from_uuid(uuid::Uuid::from_u128(n))
}

/// The feed's answer with each of `accounts` in the state given.
fn info_of(
    accounts: &[(u128, ensemblr_client::integrations::TrackerAccountState)],
) -> ensemblr_client::integrations::IntegrationsInfo {
    use ensemblr_client::integrations::{IntegrationsInfo, KeyringState, LinearAccountInfo};
    IntegrationsInfo {
        kaneo: Vec::new(),
        keyring: KeyringState::Memory,
        linear_client_id: true,
        linear: accounts
            .iter()
            .map(|(n, state)| LinearAccountInfo {
                capabilities: ensemblr_core::integrations::IssueCapabilities {
                    label_filter: true,
                    assignee_filter: true,
                    search: true,
                    create: true,
                    update_state: true,
                    container_filter: true,
                    update_assignee: true,
                    update_priority: true,
                    comments: true,
                    assets: true,
                },
                id: ensemblr_core::integrations::LinearAccountId::from_uuid(uuid::Uuid::from_u128(
                    *n,
                )),
                organization: LinearOrganizationId::new(format!("org-{n}")),
                organization_name: format!("Org {n}"),
                url_key: format!("org-{n}"),
                viewer_id: String::new(),
                viewer_name: "Ada".to_owned(),
                state: *state,
            })
            .collect(),
        infisical: Vec::new(),
        fleet: None,
    }
}

/// An issue of the account `n`.
fn row_of(n: u128, identifier: &str) -> TrackerIssue {
    TrackerIssue {
        account: Some(account_id(n)),
        ..issue(identifier, "2026-01-01T00:00:00Z")
    }
}

/// A model that holds a row, the detail and the filter of each account,
/// with the open issue and the organization filter on the account 1.
fn holding_two_accounts() -> IssuesModel {
    use ensemblr_client::integrations::{IssueDetail, TrackerAccountState::Connected};
    let mut model = IssuesModel::default();
    model.set_info(info_of(&[(1, Connected), (2, Connected)]));
    model.set_list(vec![row_of(1, "ONE-1"), row_of(2, "TWO-1")], Vec::new());
    model.filter.account = Some(account_id(1));
    model.open = Some(super::OpenIssue {
        account: Some(account_id(1)),
        identifier: "ONE-1".to_owned(),
    });
    model.detail = Some(IssueDetail {
        due_date: None,
        issue: row_of(1, "ONE-1"),
        state_id: "started".to_owned(),
        state_name: "Started".to_owned(),
        description: None,
        comments: Vec::new(),
        labels: Vec::new(),
        comments_incomplete: false,
        cycle: None,
        branch_name: None,
    });
    model
}

#[test]
fn an_account_that_signed_out_loses_its_rows_detail_and_filter() {
    use ensemblr_client::integrations::TrackerAccountState::Connected;
    let mut model = holding_two_accounts();
    assert_eq!(model.issues.len(), 2);

    model.set_info(info_of(&[(2, Connected)]));

    let held: Vec<_> = model
        .issues
        .iter()
        .map(|row| row.identifier.as_str())
        .collect();
    assert_eq!(held, ["TWO-1"]);
    assert!(model.detail.is_none() && model.open.is_none());
    assert_eq!(model.filter.account, None);

    let late = model.take_list(vec![row_of(1, "ONE-1"), row_of(2, "TWO-1")], Vec::new());
    assert!(
        !late,
        "an answer in flight for the signed-out account is ignored"
    );
    assert_eq!(model.issues.len(), 1);
}

#[test]
fn an_account_that_must_sign_in_again_loses_its_rows_and_detail_but_keeps_its_filter() {
    use ensemblr_client::integrations::TrackerAccountState::{Connected, ReconnectRequired};
    let mut model = holding_two_accounts();

    model.set_info(info_of(&[(1, ReconnectRequired), (2, Connected)]));

    let held: Vec<_> = model
        .issues
        .iter()
        .map(|row| row.identifier.as_str())
        .collect();
    assert_eq!(held, ["TWO-1"]);
    assert!(model.detail.is_none() && model.open.is_none());
    assert_eq!(
        model.filter.account,
        Some(account_id(1)),
        "Reconnect brings the same account back"
    );
    assert!(model.any_connected());
    model.set_info(info_of(&[(1, ReconnectRequired)]));
    assert!(!model.any_connected());
}

/// Two connected accounts, `first` and `second`, each holding `capabilities`.
///
/// Returns the model holding them and their ids.
fn two_accounts(
    first: ensemblr_core::integrations::IssueCapabilities,
    second: ensemblr_core::integrations::IssueCapabilities,
) -> (
    IssuesModel,
    ensemblr_core::integrations::IssueAccountId,
    ensemblr_core::integrations::IssueAccountId,
) {
    use ensemblr_client::integrations::{
        IntegrationsInfo, KeyringState, LinearAccountInfo, TrackerAccountState,
    };

    let held = |n: u128, capabilities| LinearAccountInfo {
        capabilities,
        id: ensemblr_core::integrations::LinearAccountId::from_uuid(uuid::Uuid::from_u128(n)),
        organization: LinearOrganizationId::new(format!("org-{n}")),
        organization_name: format!("Org {n}"),
        url_key: format!("org-{n}"),
        viewer_id: String::new(),
        viewer_name: String::new(),
        state: TrackerAccountState::Connected,
    };
    let (a, b) = (held(1, first), held(2, second));
    let ids = (a.id, b.id);
    let model = IssuesModel {
        info: Some(IntegrationsInfo {
            kaneo: Vec::new(),
            keyring: KeyringState::Memory,
            linear_client_id: true,
            linear: vec![a, b],
            infisical: Vec::new(),
            fleet: None,
        }),
        ..IssuesModel::default()
    };
    (model, ids.0.into(), ids.1.into())
}

/// Every capability on.
fn all_on() -> ensemblr_core::integrations::IssueCapabilities {
    ensemblr_core::integrations::IssueCapabilities {
        label_filter: true,
        assignee_filter: true,
        search: true,
        create: true,
        update_state: true,
        container_filter: true,
        update_assignee: true,
        update_priority: true,
        comments: true,
        assets: true,
    }
}

/// One test per capability bool: an account with it off doesn't offer it,
/// one with it on does, and the list of every account offers it while any
/// account does.
macro_rules! capability_follows_the_account {
    ($($name:ident: $field:ident),* $(,)?) => {$(
        #[test]
        fn $name() {
            let off = ensemblr_core::integrations::IssueCapabilities {
                $field: false,
                ..all_on()
            };
            let (model, on_id, off_id) = two_accounts(all_on(), off);
            let read = |capabilities: &ensemblr_core::integrations::IssueCapabilities| {
                capabilities.$field
            };
            assert!(model.offers(Some(on_id), read));
            assert!(!model.offers(Some(off_id), read));
            assert!(model.offers(None, read), "one account offers it");

            let (both_off, _, _) = two_accounts(off, off);
            assert!(!both_off.offers(None, read), "no account offers it");
        }
    )*};
}

capability_follows_the_account! {
    the_label_filter_follows_the_account: label_filter,
    the_assignee_filter_follows_the_account: assignee_filter,
    the_search_follows_the_account: search,
    creating_follows_the_account: create,
    changing_the_state_follows_the_account: update_state,
    the_container_filter_follows_the_account: container_filter,
    changing_the_assignee_follows_the_account: update_assignee,
    changing_the_priority_follows_the_account: update_priority,
    comments_follow_the_account: comments,
    assets_follow_the_account: assets,
}

#[test]
fn the_account_filter_shows_from_two_accounts() {
    let (two, _, _) = two_accounts(all_on(), all_on());
    assert!(two.offers_account_filter());
    let mut one = two.clone();
    if let Some(info) = one.info.as_mut() {
        info.linear.truncate(1);
    }
    assert!(!one.offers_account_filter());
    assert!(!IssuesModel::default().offers_account_filter());
}

#[test]
fn choosing_an_account_narrows_the_rows_to_it() {
    let (mut model, first, second) = two_accounts(all_on(), all_on());
    let mut mine = issue("ENG-1", "2026-03-01T00:00:00Z");
    mine.account = Some(first);
    let mut theirs = issue("ENG-2", "2026-04-01T00:00:00Z");
    theirs.account = Some(second);
    model.set_list(vec![mine, theirs], Vec::new());
    assert_eq!(model.shown().len(), 2, "every account's issues by default");

    model.set_account(Some(second));
    let identifiers: Vec<_> = model
        .shown()
        .iter()
        .map(|row| row.identifier.clone())
        .collect();
    assert_eq!(identifiers, ["ENG-2"]);
    assert_eq!(model.account_position(), 2);
    model.set_account(None);
    assert_eq!(model.shown().len(), 2);
}

#[test]
fn an_account_that_cannot_search_or_filter_by_assignee_leaves_those_unapplied() {
    use super::AssigneeFilter;

    let off = ensemblr_core::integrations::IssueCapabilities {
        search: false,
        assignee_filter: false,
        ..all_on()
    };
    let (mut model, _, second) = two_accounts(all_on(), off);
    let mut row = issue("ENG-1", "2026-03-01T00:00:00Z");
    row.account = Some(second);
    model.set_list(vec![row], Vec::new());
    model.set_account(Some(second));
    model.set_search("nothing like it");
    model.assignee = AssigneeFilter::Me;
    assert_eq!(model.shown().len(), 1, "neither control is there to clear");
    assert_eq!(model.search_text(), "");
}

/// Verifies a selected Kaneo URL highlights only its organization when issue keys collide.
#[test]
fn kaneo_open_selection_preserves_organization() {
    let first = TrackerIssue {
        key: TrackerKey::Kaneo {
            organization: ensemblr_core::integrations::KaneoOrganizationId::new("acme"),
            key: "APP-30".into(),
        },
        url: "https://kaneo.example/acme/task/APP-30".into(),
        account: Some(ensemblr_core::integrations::TrackerAccountRef::Kaneo(
            ensemblr_core::integrations::KaneoAccountId::from_uuid(uuid::Uuid::from_u128(30)),
        )),
        ..issue("APP-30", "x")
    };
    let second = TrackerIssue {
        key: TrackerKey::Kaneo {
            organization: ensemblr_core::integrations::KaneoOrganizationId::new("beta"),
            key: "APP-30".into(),
        },
        url: "https://kaneo.example/beta/task/APP-30".into(),
        ..first.clone()
    };
    for (selected, other) in [(&first, &second), (&second, &first)] {
        let open = super::OpenIssue {
            account: selected.account,
            identifier: selected.url.clone(),
        };
        assert!(open.is(selected));
        assert!(!open.is(other));
    }
}

/// Builds a Kaneo account numbered `n`, signed in as `person` on `address`, the instance `name`d.
fn kaneo_account(
    n: u128,
    person: &str,
    address: &str,
    name: Option<&str>,
) -> ensemblr_client::integrations::KaneoAccountInfo {
    serde_json::from_value(serde_json::json!({"id": uuid::Uuid::from_u128(n),
        "address": address, "instance_name": name,
        "user": {"id": person, "name": person}}))
    .expect("a readable Kaneo account")
}

/// Returns the organization filter's labels over two Linear accounts and `kaneo`.
fn account_labels(kaneo: Vec<ensemblr_client::integrations::KaneoAccountInfo>) -> Vec<String> {
    let (mut model, _, _) = two_accounts(all_on(), all_on());
    if let Some(info) = model.info.as_mut() {
        info.kaneo = kaneo;
    }
    model
        .account_options()
        .into_iter()
        .skip(3)
        .map(|(_, label)| label)
        .collect()
}

#[test]
fn a_kaneo_option_is_named_by_its_instance_and_never_by_an_address() {
    assert_eq!(
        account_labels(vec![
            kaneo_account(7, "Ada", "https://kaneo.example.test", Some("Northstar")),
            kaneo_account(8, "Ada", "https://tasks.example.test/x", None),
        ]),
        ["Northstar", "tasks.example.test"]
    );
}

/// One instance read with and without its name still tells its people apart.
#[test]
fn two_accounts_at_one_address_add_the_person_whatever_their_labels() {
    let address = "https://kaneo.example.test";
    assert_eq!(
        account_labels(vec![
            kaneo_account(7, "Ada", address, Some("Northstar")),
            kaneo_account(8, "Grace", address, None),
        ]),
        ["Northstar · Ada", "kaneo.example.test · Grace"]
    );
}

/// Two instances of one name on one host are told apart by their ports.
#[test]
fn two_instances_of_one_name_add_the_host_and_port() {
    assert_eq!(
        account_labels(vec![
            kaneo_account(7, "Ada", "https://tasks.example:8443", Some("Team")),
            kaneo_account(8, "Grace", "https://tasks.example:9443", Some("Team")),
        ]),
        ["Team · tasks.example:8443", "Team · tasks.example:9443"]
    );
}

#[test]
fn two_accounts_of_one_kaneo_instance_add_the_persons_name() {
    let address = "https://kaneo.example.test";
    assert_eq!(
        account_labels(vec![
            kaneo_account(7, "Ada", address, Some("Northstar")),
            kaneo_account(8, "Grace", address, Some("Northstar")),
        ]),
        ["Northstar · Ada", "Northstar · Grace"]
    );
}

#[test]
fn two_instances_of_one_name_add_the_host() {
    assert_eq!(
        account_labels(vec![
            kaneo_account(7, "Ada", "https://one.example.test", Some("Team")),
            kaneo_account(8, "Ada", "https://two.example.test", Some("Team")),
        ]),
        ["Team · one.example.test", "Team · two.example.test"]
    );
}
