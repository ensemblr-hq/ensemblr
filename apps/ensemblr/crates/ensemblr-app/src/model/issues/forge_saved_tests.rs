//! What a write, a second Machine and a change of sign-in leave of the merged
//! forge rows.

use std::sync::Arc;

use ensemblr_client::integrations::{ForgeIssueList, ForgeListing, SourceFreshness, TrackerSource};
use ensemblr_core::integrations::{ContainerId, IssueState, Person, TrackerIssue};

use super::forge::Taken;
use super::forge_open::ForgeRef;
use super::forge_tests::{at, detail, env, github, list, listing, row, titles};
use super::{AssigneeFilter, IssuesModel, LinkedIssue};

/// `list` as the signed-in user `viewer` read it.
fn read_as(viewer: &str, mut held: ForgeIssueList) -> ForgeIssueList {
    for repository in &mut held.repositories {
        repository.viewer = Some(viewer.to_owned());
    }
    for row in &mut held.rows {
        row.issue.viewer = Some(viewer.to_owned());
    }
    held
}

/// Answers a new list read of the `n`th Environment with `answer`.
fn answer(model: &mut IssuesModel, n: u128, answer: ForgeIssueList) {
    let number = model.forges.begin_read(env(n), false).expect("it is ready");
    model.forges.take_list(env(n), number, Ok(at(1, answer)));
}

/// `acme/api#1`, updated on day `day` and titled `title`.
fn api(day: u8, title: &str) -> TrackerIssue {
    let mut issue = github("acme/api", 1, day);
    title.clone_into(&mut issue.title);
    issue
}

/// [`api`], closed.
fn closed(day: u8) -> TrackerIssue {
    let mut issue = api(day, "Done");
    issue.state = IssueState::Completed;
    issue
}

/// The person `mia`.
fn mia() -> Person {
    Person {
        id: "mia".to_owned(),
        name: "Mia".to_owned(),
    }
}

#[test]
fn a_saved_title_shows_in_the_list_at_once_and_no_older_reply_brings_the_old_one_back() {
    let old = list(vec![row(api(1, "Old"), "node-1")]);
    let mut model = listing(vec![old.clone(), old.clone()]);
    let slow = model.forges.begin_read(env(1), false).expect("it is ready");

    model
        .forges
        .take_saved(env(1), &detail(api(3, "New"), "node-1", ""));
    assert_eq!(titles(&model), ["New"]);

    model.forges.take_list(env(1), slow, Ok(at(1, old.clone())));
    answer(&mut model, 2, old);
    assert_eq!(titles(&model), ["New"]);

    answer(&mut model, 1, list(vec![row(api(4, "Later"), "node-1")]));
    assert_eq!(titles(&model), ["Later"], "a newer change still shows");
}

#[test]
fn a_closed_issue_leaves_the_open_list_and_stays_away() {
    let open = list(vec![
        row(api(1, "Old"), "node-1"),
        row(github("acme/api", 2, 1), "node-2"),
    ]);
    let mut model = listing(vec![open.clone(), open.clone()]);
    let slow = model.forges.begin_read(env(1), false).expect("it is ready");

    model
        .forges
        .take_saved(env(1), &detail(closed(3), "node-1", ""));
    assert_eq!(titles(&model), ["acme/api 2"]);

    model
        .forges
        .take_list(env(1), slow, Ok(at(1, open.clone())));
    answer(&mut model, 2, open);
    assert_eq!(titles(&model), ["acme/api 2"]);
}

#[test]
fn a_closed_issue_stays_findable_under_a_search_and_in_its_hits() {
    let open = list(vec![row(api(1, "Retry queue"), "node-1")]);
    let mut model = listing(vec![open.clone()]);
    model.set_search("done");
    model.forges.begin_search(&[env(1)]);
    model
        .forges
        .take_hits(env(1), Ok(list(vec![row(api(1, "Retry queue"), "node-1")])));

    model
        .forges
        .take_saved(env(1), &detail(closed(3), "node-1", ""));

    assert_eq!(titles(&model), ["Done"]);
    assert_eq!(model.forges.rows()[0].issue.state, IssueState::Completed);
}

#[test]
fn a_reopened_issue_is_listed_until_a_later_read_says_where_it_stands() {
    let mut model = listing(vec![list(Vec::new())]);
    let slow = model.forges.begin_read(env(1), false).expect("it is ready");

    model
        .forges
        .take_saved(env(1), &detail(api(3, "Again"), "node-1", ""));
    model
        .forges
        .take_list(env(1), slow, Ok(at(1, list(Vec::new()))));
    assert_eq!(titles(&model), ["Again"]);

    answer(
        &mut model,
        1,
        list(vec![row(github("acme/web", 1, 1), "w")]),
    );
    assert_eq!(titles(&model), ["acme/web 1"]);
}

#[test]
fn a_saved_assignee_change_moves_the_issue_under_the_assignee_filter() {
    let mut mine = api(1, "Mine");
    mine.assignee = Some(mia());
    let mut model = listing(vec![read_as("mia", list(vec![row(mine, "node-1")]))]);
    model.assignee = AssigneeFilter::Me;
    assert_eq!(titles(&model), ["Mine"]);

    let mut given_away = api(3, "Mine");
    given_away.viewer = Some("mia".to_owned());
    model
        .forges
        .take_saved(env(1), &detail(given_away, "node-1", ""));

    assert_eq!(titles(&model), Vec::<String>::new());
}

#[test]
fn the_assignees_own_listing_beats_a_newer_copy_of_another_machine() {
    let held = |viewer: &str, day: u8| {
        let mut issue = api(day, viewer);
        issue.assignee = Some(mia());
        issue.viewer = Some(viewer.to_owned());
        list(vec![row(issue, "node-1")])
    };
    let mut model = listing(vec![held("jo", 9), held("mia", 2)]);
    model.assignee = AssigneeFilter::Me;

    assert_eq!(model.forges.rows()[0].env, env(2));
    assert_eq!(titles(&model), ["mia"]);
}

#[test]
fn a_sign_out_retires_what_that_user_found_and_nothing_else() {
    let private = || {
        let mut issue = closed(1);
        issue.viewer = Some("mia".to_owned());
        issue
    };
    let other = read_as("jo", list(vec![row(github("acme/web", 1, 1), "w")]));
    let mine = read_as("mia", list(vec![row(github("acme/api", 2, 1), "a2")]));
    let mut model = listing(vec![mine, other.clone()]);
    model.set_search("done");
    model.forges.begin_search(&[env(1)]);
    let found = read_as("mia", list(vec![row(private(), "node-1")]));
    model.forges.take_hits(env(1), Ok(found.clone()));
    assert_eq!(model.forges.rows().len(), 3);

    let mut out = list(Vec::new());
    out.repositories = found.repositories.clone();
    out.repositories[0].viewer = None;
    let number = model.forges.begin_read(env(1), false).expect("it is ready");
    let taken = model.forges.take_list(env(1), number, Ok(at(1, out)));

    assert!(taken.search);
    let ids: Vec<_> = model.forges.rows().iter().map(|r| r.id.clone()).collect();
    assert_eq!(ids, [Some("w".to_owned())], "the other Machine's stays");

    model.forges.take_hits(env(1), Ok(found));
    assert_eq!(model.forges.rows().len(), 1, "a late reply adds nothing");
}

/// `held` with a repository the daemon still reads.
fn still_read(mut held: ForgeIssueList) -> ForgeIssueList {
    held.sources = vec![SourceFreshness {
        source: TrackerSource::Github {
            project: crate::model::workspaces::testing::project_id(1),
            repo: Some("acme/api".to_owned()),
        },
        fetched_at: None,
        refreshing: true,
        failure: None,
        failure_since: None,
    }];
    held
}

#[test]
fn a_repository_still_being_named_retires_nothing() {
    let mine = read_as("mia", list(vec![row(api(1, "Mine"), "node-1")]));
    let mut model = listing(vec![still_read(mine)]);
    let mut partial = still_read(list(Vec::new()));
    partial.sources[0].source = TrackerSource::Github {
        project: crate::model::workspaces::testing::project_id(1),
        repo: None,
    };

    let number = model.forges.begin_read(env(1), false).expect("it is ready");
    let taken = model.forges.take_list(env(1), number, Ok(at(1, partial)));

    assert!(!taken.search);
    assert_eq!(taken.reread, Some(1));
    assert!(!model.forges.all_listed());
    assert!(model.forges.loading());
}

#[test]
fn an_unchanged_answer_keeps_the_rows_and_is_followed_only_while_a_repository_is_read() {
    let mine = list(vec![row(api(1, "Mine"), "node-1")]);
    let mut model = listing(vec![mine.clone()]);
    let mut answer = |answer: ForgeListing| {
        let number = model.forges.begin_read(env(1), false).expect("it is ready");
        let taken = model.forges.take_list(env(1), number, Ok(answer));
        (taken, model.forges.rows().len())
    };
    let follow = |revision| Taken {
        reread: Some(revision),
        ..Taken::default()
    };

    answer(at(7, still_read(mine.clone())));
    assert_eq!(answer(ForgeListing::Unchanged), (follow(7), 1));
    answer(at(8, mine));
    assert_eq!(answer(ForgeListing::Unchanged), (Taken::default(), 1));
}

#[test]
fn a_search_that_was_cut_names_its_repository_while_the_box_holds_words() {
    let mut model = listing(vec![list(vec![row(api(1, "Retry"), "node-1")])]);
    model.set_search("retry");
    model.forges.begin_search(&[env(1)]);
    let mut found = list(vec![row(api(1, "Retry"), "node-1")]);
    found.cut = vec![ContainerId::from("github.com/acme/api".to_owned())];
    model.forges.take_hits(env(1), Ok(found));
    assert_eq!(model.capped_repositories(), ["acme/api"]);

    model.set_search("");
    assert_eq!(model.capped_repositories(), Vec::<String>::new());
}

#[test]
fn a_draw_shares_the_forge_rows_and_copies_none() {
    let model = listing(vec![list(vec![row(api(1, "Old"), "node-1")])]);
    let listed = model.shown_listed();

    let super::Listed::Forge(shared) = &listed[0] else {
        panic!("a forge row");
    };
    assert!(Arc::ptr_eq(shared, &model.forges.rows()[0]));
}

#[test]
fn a_linked_issue_opens_with_the_workspaces_id() {
    let linked = LinkedIssue::Forge {
        label: "#1".to_owned(),
        title: "Old".to_owned(),
        url: "https://github.com/acme/api/issues/1".to_owned(),
        id: Some("node-1".to_owned()),
    };

    assert_eq!(
        linked.target(),
        Some(super::IssueTarget::Forge(ForgeRef {
            url: "https://github.com/acme/api/issues/1".to_owned(),
            id: Some("node-1".to_owned()),
        }))
    );
}
