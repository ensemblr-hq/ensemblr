//! What the Issues view does with GitHub and GitLab issues (ADR 0314).

use ensemblr_client::integrations::{
    ForgeIssueDetail, ForgeIssueField, ForgeIssueList, ForgeIssueOutcome, ForgeIssueRights,
    ForgeIssueRow, ForgeListing, ForgeRepository, IssueDetail, IssuePatch, IssueScope,
    SourceFreshness, SourceProblem, TrackerSource,
};
use ensemblr_core::EnvironmentId;
use ensemblr_core::forge::Forge;
use ensemblr_core::integrations::{
    ContainerId, IssueContainer, IssueState, Person, TrackerIssue, TrackerKey,
};

use super::origin::{IssueContainerPick, IssueOrigin};
use super::tests::{issue, one_connected_account};
use super::{AssigneeFilter, IssuesModel, IssuesSaved, OpenIssue, StateKey};
use crate::model::workspaces::testing::project_id;

/// The `n`th Environment.
pub(crate) fn env(n: u128) -> EnvironmentId {
    EnvironmentId::from_uuid(uuid::Uuid::from_u128(n))
}

/// Issue `number` of the GitHub repository `repo`, updated on day `day`.
pub(crate) fn github(repo: &str, number: u64, day: u8) -> TrackerIssue {
    TrackerIssue {
        key: TrackerKey::Github {
            repo: repo.to_owned(),
            number,
        },
        identifier: format!("#{number}"),
        title: format!("{repo} {number}"),
        url: format!("https://github.com/{repo}/issues/{number}"),
        container: Some(repository(Forge::Github, repo).container),
        project_name: None,
        priority: 0,
        state: IssueState::Open,
        state_name: String::new(),
        assignee: None,
        viewer: None,
        owner: None,
        account: None,
        takers: vec![project_id(1)],
        updated_at: format!("2026-03-{day:02}T00:00:00Z"),
    }
}

/// The repository `path` of `forge` on its hosted site.
pub(crate) fn repository(forge: Forge, path: &str) -> ForgeRepository {
    let host = match forge {
        Forge::Github => "github.com",
        Forge::Gitlab => "gitlab.com",
    };
    ForgeRepository {
        forge,
        container: IssueContainer {
            id: format!("{host}/{path}").to_lowercase(),
            key: path.to_owned(),
            name: path.rsplit('/').next().unwrap_or(path).to_owned(),
        },
        viewer: None,
    }
}

/// `issue` as the forge's row with the id `id`.
pub(crate) fn row(issue: TrackerIssue, id: &str) -> ForgeIssueRow {
    ForgeIssueRow {
        issue,
        id: Some(id.to_owned()),
    }
}

/// A list of `rows`, of the repositories they are in.
pub(crate) fn list(rows: Vec<ForgeIssueRow>) -> ForgeIssueList {
    let mut repositories: Vec<ForgeRepository> = Vec::new();
    for held in &rows {
        if let TrackerKey::Github { repo, .. } = &held.issue.key {
            let next = repository(Forge::Github, repo);
            if !repositories.contains(&next) {
                repositories.push(next);
            }
        }
    }
    ForgeIssueList {
        rows,
        repositories,
        ..ForgeIssueList::default()
    }
}

/// The answer that carries `list` at the revision `revision`.
pub(super) fn at(revision: u64, list: ForgeIssueList) -> ForgeListing {
    ForgeListing::List { revision, list }
}

/// A model whose Environments `1..` answered with `lists`, this Machine first.
pub(super) fn listing(lists: Vec<ForgeIssueList>) -> IssuesModel {
    let mut model = IssuesModel::default();
    let envs: Vec<_> = (1..=lists.len() as u128).map(env).collect();
    model.forges.admit(&envs, env(1));
    for (env, list) in envs.into_iter().zip(lists) {
        let number = model.forges.begin_read(env, false).expect("it is ready");
        model.forges.take_list(env, number, Ok(at(1, list)));
    }
    model
}

/// The titles of the rows shown, in order.
pub(super) fn titles(model: &IssuesModel) -> Vec<String> {
    model
        .shown()
        .into_iter()
        .map(|issue| issue.title.clone())
        .collect()
}

/// The full issue `held` with the id `id`, which the user may change.
pub(crate) fn detail(held: TrackerIssue, id: &str, description: &str) -> ForgeIssueDetail {
    ForgeIssueDetail {
        row: row(held.clone(), id),
        detail: IssueDetail {
            due_date: None,
            issue: held,
            state_id: String::new(),
            state_name: String::new(),
            description: Some(description.to_owned()),
            comments: Vec::new(),
            labels: Vec::new(),
            comments_incomplete: false,
            cycle: None,
            branch_name: None,
        },
        assignees: Vec::new(),
        assignable: Vec::new(),
        may: ForgeIssueRights {
            text: true,
            state: true,
            assignees: true,
        },
    }
}

/// The editor's patch with `title`.
fn retitle(title: &str) -> IssuePatch {
    IssuePatch {
        title: Some(title.to_owned()),
        ..IssuePatch::default()
    }
}

#[test]
fn two_issues_numbered_42_stay_two_rows_and_open_apart() {
    let model = listing(vec![list(vec![
        row(github("acme/api", 42, 2), "a"),
        row(github("acme/web", 42, 1), "b"),
    ])]);
    assert_eq!(titles(&model), ["acme/api 42", "acme/web 42"]);

    let shown = model.shown();
    let open = OpenIssue {
        account: None,
        identifier: OpenIssue::reference(shown[1]),
    };
    assert!(open.is(shown[1]));
    assert!(!open.is(shown[0]));
}

#[test]
fn one_issue_of_two_machines_is_the_assignees_own_listing_else_this_machines() {
    let mia = Person {
        id: "mia".to_owned(),
        name: "Mia".to_owned(),
    };
    let listed = |viewer: &str| {
        let mut held = github("acme/api", 1, 1);
        held.assignee = Some(mia.clone());
        held.viewer = Some(viewer.to_owned());
        list(vec![row(held, "a")])
    };

    let model = listing(vec![listed("jo"), listed("mia")]);
    let rows = model.forges.rows();
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].env, env(2), "the assignee's own listing wins");

    let model = listing(vec![listed("jo"), listed("kim")]);
    assert_eq!(model.forges.rows()[0].env, env(1), "then this Machine's");
}

#[test]
fn a_renamed_repository_merges_by_id_and_two_ids_never_merge_by_page() {
    let model = listing(vec![
        list(vec![row(github("acme/old", 3, 1), "a")]),
        list(vec![row(github("acme/new", 3, 2), "a")]),
    ]);
    assert_eq!(model.forges.rows().len(), 1);
    assert_eq!(model.forges.rows()[0].issue.title, "acme/new 3");

    let model = listing(vec![
        list(vec![row(github("acme/api", 3, 1), "a")]),
        list(vec![row(github("acme/api", 3, 1), "b")]),
    ]);
    assert_eq!(model.forges.rows().len(), 2);
}

#[test]
fn an_answer_older_than_the_one_held_is_dropped() {
    let mut model = listing(vec![list(Vec::new())]);
    let older = model.forges.begin_read(env(1), false).expect("it is ready");
    let newer = model.forges.begin_read(env(1), false).expect("it is ready");
    model.forges.take_list(
        env(1),
        newer,
        Ok(at(1, list(vec![row(github("acme/api", 2, 2), "b")]))),
    );
    model.forges.take_list(
        env(1),
        older,
        Ok(at(1, list(vec![row(github("acme/api", 1, 1), "a")]))),
    );
    assert_eq!(titles(&model), ["acme/api 2"]);
}

#[test]
fn a_slow_machine_holds_back_nothing_another_answered() {
    let mut model = IssuesModel::default();
    model.forges.admit(&[env(1), env(2)], env(1));
    let _slow = model.forges.begin_read(env(1), false).expect("it is ready");
    assert!(model.forges.loading());

    let quick = model.forges.begin_read(env(2), false).expect("it is ready");
    model.forges.take_list(
        env(2),
        quick,
        Ok(at(1, list(vec![row(github("acme/api", 1, 1), "a")]))),
    );
    assert_eq!(titles(&model), ["acme/api 1"]);
    assert!(!model.forges.loading());
    assert!(model.forges.reading());
}

#[test]
fn a_machine_that_left_takes_its_rows_hits_and_late_answers() {
    let mut model = listing(vec![list(vec![row(github("acme/api", 1, 1), "a")])]);
    model.set_search("flaky");
    model.forges.begin_search(&[env(1)]);
    model
        .forges
        .take_hits(env(1), Ok(list(vec![row(github("acme/api", 2, 1), "b")])));
    assert_eq!(
        titles(&model),
        ["acme/api 2"],
        "a hit the words don't match"
    );
    let late = model.forges.begin_read(env(1), false).expect("it is ready");

    model.forges.retain(&[]);
    assert_eq!(titles(&model), [""; 0]);

    model.forges.admit(&[env(1)], env(1));
    model.forges.take_list(
        env(1),
        late,
        Ok(at(1, list(vec![row(github("acme/api", 1, 1), "a")]))),
    );
    assert_eq!(titles(&model), [""; 0], "asked before it left");
}

#[test]
fn a_failed_repository_or_machine_hides_nothing() {
    let mut failed = list(vec![row(github("acme/api", 1, 1), "a")]);
    failed.sources = vec![SourceFreshness {
        source: TrackerSource::Github {
            project: project_id(2),
            repo: Some("acme/web".to_owned()),
        },
        fetched_at: None,
        refreshing: false,
        failure: Some(SourceProblem::GhNotAuthenticated),
        failure_since: None,
    }];
    let mut model = listing(vec![failed, list(vec![row(github("acme/db", 1, 1), "c")])]);
    assert_eq!(titles(&model), ["acme/api 1", "acme/db 1"]);
    assert_eq!(model.forges.sources().len(), 1);

    let number = model.forges.begin_read(env(2), false).expect("it is ready");
    model
        .forges
        .take_list(env(2), number, Err("the daemon is busy".to_owned()));
    assert_eq!(titles(&model), ["acme/api 1", "acme/db 1"], "the rows stay");
    assert_eq!(model.forges.failures(), [(env(2), "the daemon is busy")]);
}

/// A Linear team's issue and two repositories' issues, with one account.
fn mixed() -> IssuesModel {
    let mut model = listing(vec![list(vec![
        row(github("acme/api", 1, 2), "a"),
        row(github("acme/web", 1, 1), "b"),
    ])]);
    model.set_info(one_connected_account(
        "00000000-0000-0000-0000-000000000001".parse().unwrap(),
    ));
    let mut linear = issue("ENG-1", "2026-03-03T00:00:00Z");
    linear.account = "00000000-0000-0000-0000-000000000001".parse().ok();
    linear.container = Some(IssueContainer {
        id: "team-eng".to_owned(),
        key: "ENG".to_owned(),
        name: String::new(),
    });
    model.set_list(vec![linear], Vec::new());
    model
}

#[test]
fn a_source_hides_the_others_and_a_repository_hides_the_teams() {
    let mut model = mixed();
    assert_eq!(model.shown().len(), 3);
    assert!(model.offers_origin_filter());
    assert_eq!(
        model.container_options().len(),
        3,
        "a team and two repositories"
    );

    model.set_origin(IssueOrigin::Forge(Forge::Github));
    assert_eq!(titles(&model), ["acme/api 1", "acme/web 1"]);
    assert_eq!(model.container_options().len(), 2, "no team");
    assert!(!model.offers_scope());
    assert!(!model.offers_in_view(|capabilities| capabilities.update_priority));

    let web = ContainerId::from("github.com/acme/web".to_owned());
    model.set_origin(IssueOrigin::All);
    model.set_container(Some(IssueContainerPick::Repository(web)));
    assert_eq!(titles(&model), ["acme/web 1"]);
    model.set_container(Some(IssueContainerPick::Team(ContainerId::from(
        "team-eng".to_owned(),
    ))));
    assert_eq!(model.repository, None, "never a team and a repository");
    assert_eq!(model.shown().len(), 1);
}

#[test]
fn picking_a_forge_shows_the_recent_window_and_the_window_narrows_forge_rows() {
    let mut model = mixed();
    model.filter.scope = IssueScope::Started;
    assert_eq!(model.shown().len(), 1, "Started holds no forge issue");
    model.filter.scope = IssueScope::Unstarted;
    assert_eq!(model.shown().len(), 3);

    model.filter.scope = IssueScope::Started;
    model.set_origin(IssueOrigin::Forge(Forge::Github));
    assert_eq!(model.filter.scope, IssueScope::Window);
}

#[test]
fn open_sorts_with_todo_above_done_and_closed_is_one_choice() {
    let mut done = github("acme/api", 1, 3);
    done.state = IssueState::Completed;
    let mut dropped = github("acme/api", 2, 2);
    dropped.state = IssueState::Canceled;
    let mut model = listing(vec![list(vec![
        row(done, "a"),
        row(dropped, "b"),
        row(github("acme/api", 3, 1), "c"),
    ])]);
    assert_eq!(titles(&model), ["acme/api 3", "acme/api 1", "acme/api 2"]);

    let keys: Vec<_> = model
        .state_options()
        .into_iter()
        .filter_map(|(key, _)| key)
        .collect();
    let closed = StateKey::Kind {
        kind: IssueState::Completed,
    };
    assert_eq!(keys.len(), 2, "Open and Closed");
    assert!(keys.contains(&closed));

    model.restore(IssuesSaved {
        state: Some(StateKey::Kind {
            kind: IssueState::Canceled,
        }),
        ..IssuesSaved::default()
    });
    assert_eq!(
        model.shown().len(),
        2,
        "an older release's choice still works"
    );
}

#[test]
fn a_filter_nothing_has_resets_once_every_machine_listed() {
    let mut model = IssuesModel::default();
    model.restore(IssuesSaved {
        forge: Some(Forge::Gitlab),
        ..IssuesSaved::default()
    });
    model.forges.admit(&[env(1), env(2)], env(1));
    let number = model.forges.begin_read(env(1), false).expect("it is ready");
    model
        .forges
        .take_list(env(1), number, Ok(at(1, list(Vec::new()))));
    model.prune_forge_filters();
    assert_eq!(model.forge_filter, Some(Forge::Gitlab), "one hasn't listed");

    let number = model.forges.begin_read(env(2), false).expect("it is ready");
    model
        .forges
        .take_list(env(2), number, Ok(at(1, list(Vec::new()))));
    model.prune_forge_filters();
    assert_eq!(model.forge_filter, None);
}

#[test]
fn an_older_saved_layout_loads_and_keeps_its_field_shapes() {
    let older = r#"{"filter":{"account":null,"team":null,"scope":"window"},
        "assignee":"me","state":"In Review"}"#;
    let saved: IssuesSaved = serde_json::from_str(older).expect("an older file reads");
    assert_eq!(saved.assignee, AssigneeFilter::Me);
    assert_eq!(saved.forge, None);
    assert_eq!(saved.repository, None);

    let mut model = IssuesModel::default();
    model.restore(saved.clone());
    model.set_origin(IssueOrigin::Forge(Forge::Github));
    let written = serde_json::to_value(model.saved()).expect("it writes");
    let before = serde_json::to_value(saved).expect("it writes");
    assert_eq!(written["assignee"], before["assignee"]);
    assert_eq!(written["state"], before["state"]);
    assert_eq!(written["filter"], before["filter"]);
    assert_eq!(written["forge"], "github");
}

/// A model with `acme/api#1`, titled "Old", open with its editor.
fn editing() -> IssuesModel {
    let mut held = github("acme/api", 1, 1);
    held.title = "Old".to_owned();
    let mut model = listing(vec![list(vec![row(held.clone(), "a")])]);
    model.take_forge_detail(env(1), &detail(held, "a", "Body"));
    model.editing = true;
    model.begin_forge_edit();
    model
}

/// The open issue as somebody else retitled it.
fn theirs() -> ForgeIssueDetail {
    let mut held = github("acme/api", 1, 2);
    held.title = "Theirs".to_owned();
    detail(held, "a", "Body")
}

#[test]
fn a_conflict_keeps_the_draft_and_the_next_save_overwrites_knowingly() {
    let mut model = editing();
    let patch = model.forge_patch(&retitle("Mine"));
    let edit = patch.title.as_ref().expect("the title is sent");
    assert_eq!((edit.from.as_str(), edit.to.as_str()), ("Old", "Mine"));

    model.begin_forge_write(1);
    assert!(!model.forge_writable(), "one write at a time");
    let conflict = ForgeIssueOutcome::Conflict {
        changed: vec![ForgeIssueField::Title],
    };
    model.take_forge_saved(conflict.clone(), &theirs(), &patch, Some(model.draft));
    assert!(model.editing);
    let open = model.forge_open.as_ref().expect("still open");
    assert_eq!(open.outcome, Some(conflict));

    let again = model.forge_patch(&retitle("Mine"));
    assert_eq!(again.title.expect("sent again").from, "Theirs");
}

#[test]
fn a_field_the_user_left_alone_is_never_written_back() {
    let mut model = editing();
    let mut fresh = theirs();
    fresh.detail.description = Some("Body".to_owned());
    model.take_forge_detail(env(1), &fresh);
    let patch = model.forge_patch(&IssuePatch {
        title: Some("Old".to_owned()),
        description: Some("Mine".to_owned()),
        ..IssuePatch::default()
    });
    assert_eq!(patch.title, None, "the other person's title stays");
    assert_eq!(patch.description.expect("changed").from, "Body");
}

#[test]
fn a_dropped_field_keeps_the_editor_open_and_a_save_closes_it() {
    let mut model = editing();
    let patch = model.forge_patch(&retitle("Mine"));
    model.begin_forge_write(1);
    let partly = ForgeIssueOutcome::Partly {
        dropped: vec![ForgeIssueField::Title],
    };
    model.take_forge_saved(partly, &theirs(), &patch, Some(model.draft));
    assert!(model.editing);

    model.begin_forge_write(1);
    model.take_forge_saved(
        ForgeIssueOutcome::Saved,
        &theirs(),
        &patch,
        Some(model.draft),
    );
    assert!(!model.editing);
}

#[test]
fn a_machine_that_drops_stops_writes_until_the_issue_is_read_again() {
    let mut model = editing();
    model.forges.retain(&[]);
    model.lose_forge_env(env(1));
    assert!(!model.forge_writable());
    assert!(model.editing, "the draft stays");
    assert!(model.detail.is_some());

    model.forges.admit(&[env(1)], env(1));
    model.take_forge_detail(env(1), &theirs());
    assert!(model.forge_writable());
    let patch = model.forge_patch(&retitle("Mine"));
    assert_eq!(patch.title.expect("changed").from, "Old", "what was opened");
}

#[test]
fn a_lost_answer_is_settled_by_reading_again() {
    let mut model = editing();
    let patch = model.forge_patch(&retitle("Theirs"));
    model.begin_forge_write(1);
    model.fail_forge_write(patch, Some(model.draft), true);
    assert!(!model.forge_writable(), "never sent twice");

    model.take_forge_detail(env(1), &theirs());
    assert!(!model.editing, "the forge has it");
}

#[test]
fn a_capped_repository_is_named_while_the_filters_show_it() {
    let mut capped = list(vec![row(github("acme/api", 1, 1), "a")]);
    capped.cut = vec![ContainerId::from("github.com/acme/api".to_owned())];
    let mut model = listing(vec![capped]);
    assert_eq!(model.capped_repositories(), ["acme/api"]);
    let shown = model.shown()[0].clone();
    assert!(model.offers_issue(&shown, |capabilities| capabilities.update_state));
    assert!(!model.offers_issue(&shown, |capabilities| capabilities.update_priority));

    model.set_origin(IssueOrigin::Account(
        "00000000-0000-0000-0000-000000000001"
            .parse()
            .expect("an id"),
    ));
    assert_eq!(model.capped_repositories(), Vec::<String>::new());
    model.set_origin(IssueOrigin::All);
    assert_eq!(model.container(), None);
}

#[test]
fn an_issue_opened_under_an_open_editor_is_edited_against_its_own_text() {
    let mut model = editing();
    let mut other = github("acme/web", 2, 1);
    other.title = "Other".to_owned();
    model.take_forge_detail(env(1), &detail(other.clone(), "b", "Body"));
    other.title = "Retitled".to_owned();
    model.take_forge_detail(env(1), &detail(other, "b", "Body"));
    let patch = model.forge_patch(&retitle("Mine"));
    assert_eq!(patch.title.expect("changed").from, "Other");
}

#[test]
fn the_second_menu_hides_with_one_repository_and_names_what_it_lists() {
    let one = listing(vec![list(vec![row(github("acme/api", 1, 1), "a")])]);
    assert_eq!(one.container_menu(), None);
    let two = listing(vec![list(vec![
        row(github("acme/api", 1, 1), "a"),
        row(github("acme/web", 2, 2), "b"),
    ])]);
    let labels: Vec<_> = two
        .container_menu()
        .expect("two repositories are a choice")
        .into_iter()
        .map(|(_, label)| label)
        .collect();
    assert_eq!(labels, ["All repositories", "acme/api", "acme/web"]);
}

#[test]
fn a_closed_issue_reads_closed_however_it_was_closed() {
    for state in [IssueState::Completed, IssueState::Canceled] {
        let mut issue = github("acme/api", 1, 1);
        issue.state = state;
        assert_eq!(StateKey::of(&issue).label(), "Closed");
        assert_eq!(crate::model::issue_mark::state_label(&issue), "Closed");
    }
}

#[test]
fn a_long_path_reads_as_its_repository_on_a_button_and_a_short_one_whole() {
    use super::origin::short_path;

    assert_eq!(short_path("acme/api"), "acme/api");
    assert_eq!(
        short_path("git.example.com/platform/infrastructure/terraform-modules"),
        "terraform-modules"
    );
}

#[test]
fn no_team_menu_shows_while_the_repositories_of_somebody_without_an_account_load() {
    let mut model = IssuesModel::default();
    model.set_info(one_connected_account(
        "00000000-0000-0000-0000-000000000001".parse().unwrap(),
    ));
    assert!(model.container_menu().is_some());
    if let Some(info) = &mut model.info {
        info.linear.clear();
    }
    assert_eq!(model.container_menu(), None);
}
