//! The search box, a partial list and the Refresh button against the scripted
//! daemons of [`super::forge_race_tests`].

use ensemblr_client::WorkspacesEvent;
use ensemblr_client::integrations::{
    ForgeIssueList, SourceFreshness, SourceProblem, TrackerSource,
};
use ensemblr_core::integrations::IssueState;
use gpui::TestAppContext;
use serde_json::{Value, json};

use super::forge_race_tests::{had, listed_as, of, own_only, read_as, scripted, until};
use super::forge_tests::{PAGE, Pair, api, asked, found, listed, pair, unchanged};
use crate::model::View;
use crate::model::issues::forge_tests::{github, list, row};
use crate::state::app::AppState;
use crate::state::fake_daemon::{FakeDaemon, wait_until};

/// Types `text` into the search box and lets the typing pause.
fn search(pair: &Pair, text: &str, cx: &mut TestAppContext) {
    pair.app
        .update(cx, |app, cx| app.set_issues_search(text, cx));
    cx.executor()
        .advance_clock(std::time::Duration::from_secs(1));
    cx.run_until_parked();
}

/// Says the search words `fake` was asked for, in order.
fn queries(fake: &FakeDaemon) -> Vec<Value> {
    asked(fake, "search_forge_issues")
        .into_iter()
        .map(|request| request["term"].clone())
        .collect()
}

#[gpui::test]
fn one_search_runs_per_machine_and_the_newest_words_follow_it(cx: &mut TestAppContext) {
    let held = api("Old");
    let (pair, own) = own_only(cx, &of(&held), &held);
    pair.list(1, cx);
    own.now(|says| says.held = Some("search_forge_issues"));

    search(&pair, "a", cx);
    had(&pair.own, "search_forge_issues", 1, cx);
    search(&pair, "ab", cx);
    search(&pair, "abc", cx);
    assert_eq!(queries(&pair.own), [json!("a")]);

    own.now(|says| says.held = None);
    own.release();
    until(&pair, cx, |app| !app.issues.forges.searching());

    assert_eq!(queries(&pair.own), [json!("a"), json!("abc")]);
}

#[gpui::test]
fn a_waiting_search_ends_though_the_last_repository_went_meanwhile(cx: &mut TestAppContext) {
    let held = api("Old");
    let (pair, own) = own_only(cx, &of(&held), &held);
    pair.list(1, cx);
    own.now(|says| says.held = Some("search_forge_issues"));
    search(&pair, "a", cx);
    had(&pair.own, "search_forge_issues", 1, cx);
    search(&pair, "ab", cx);

    own.now(|says| {
        says.list = listed(&ForgeIssueList::default());
        says.held = None;
    });
    pair.list(0, cx);
    own.release();

    until(&pair, cx, |app| !app.issues.searching);
    assert_eq!(queries(&pair.own), [json!("a"), json!("ab")]);
}

#[gpui::test]
fn a_machine_arriving_under_search_words_is_searched(cx: &mut TestAppContext) {
    let held = api("Old");
    let mut done_issue = github("acme/web", 7, 1);
    done_issue.state = IssueState::Completed;
    let (own, _mine) = scripted(&ForgeIssueList::default(), &held);
    let (studio, theirs) = scripted(&ForgeIssueList::default(), &held);
    theirs.now(|says| says.found = found(&list(vec![row(done_issue, "node-7")])));
    let pair = pair(cx, own, studio);
    pair.studio_says(WorkspacesEvent::Disconnected, cx);
    pair.app.update(cx, |app, cx| {
        app.show(View::Issues, cx);
    });
    search(&pair, "acme", cx);

    pair.studio_says(
        WorkspacesEvent::Resubscribed {
            projects: Vec::new(),
            workspaces: Vec::new(),
            sessions: Vec::new(),
            harnesses: Vec::new(),
        },
        cx,
    );

    until(&pair, cx, |app| app.issues.forges.rows().len() == 1);
    assert_eq!(queries(&pair.studio), [json!("acme")]);
}

#[gpui::test]
fn a_sign_out_drops_the_hits_and_the_reply_still_on_its_way(cx: &mut TestAppContext) {
    let held = read_as("mia", api("Secret"));
    let mine = listed_as("mia", &held);
    let (pair, own) = own_only(cx, &mine.clone(), &held);
    pair.list(1, cx);
    own.now(|says| {
        says.found = found(&mine);
        says.held = Some("search_forge_issues");
    });
    search(&pair, "secret", cx);
    had(&pair.own, "search_forge_issues", 1, cx);

    let mut signed_out = mine.clone();
    signed_out.rows.clear();
    signed_out.repositories[0].viewer = None;
    own.now(|says| {
        says.list = listed(&signed_out);
        says.found = found(&ForgeIssueList::default());
        says.held = None;
    });
    pair.list(0, cx);
    own.release();

    had(&pair.own, "search_forge_issues", 2, cx);
    until(&pair, cx, |app| !app.issues.forges.searching());
    pair.app.read_with(cx, |app, _| {
        assert_eq!(app.issues.forges.rows().len(), 0);
    });
}

/// `rows` with a repository the daemon still reads.
fn still_reading(mut rows: ForgeIssueList) -> ForgeIssueList {
    rows.sources = vec![SourceFreshness {
        source: TrackerSource::Github {
            project: crate::model::workspaces::testing::project_id(1),
            repo: Some("acme/web".to_owned()),
        },
        fetched_at: None,
        refreshing: true,
        failure: None,
        failure_since: None,
    }];
    rows
}

#[gpui::test]
fn a_partial_answer_is_followed_at_once_until_nothing_is_being_read(cx: &mut TestAppContext) {
    let held = api("Old");
    let (pair, own) = own_only(cx, &still_reading(of(&held)), &held);
    own.now(|says| says.held = Some("forge_issues"));
    pair.app.update(cx, |app, cx| {
        app.show(View::Issues, cx);
        app.refresh_issues(cx);
    });
    had(&pair.own, "forge_issues", 1, cx);

    own.release();
    had(&pair.own, "forge_issues", 2, cx);
    pair.app.read_with(cx, |app, _| {
        assert_eq!(app.issues.forges.rows().len(), 1, "what it holds shows");
        assert!(app.issues.forges.shown_reading(), "Refresh still turns");
    });
    own.now(|says| {
        says.list = listed(&of(&held));
        says.held = None;
    });
    own.release();
    until(&pair, cx, |app| {
        !app.issues.forges.shown_reading() && !app.issues.forges.reading()
    });

    assert_eq!(asked(&pair.own, "forge_issues").len(), 3);
}

#[gpui::test]
fn only_a_read_the_user_asked_for_turns_refresh_and_it_stops_unchanged(cx: &mut TestAppContext) {
    let held = api("Old");
    let (pair, own) = own_only(cx, &of(&held), &held);
    pair.list(1, cx);
    until(&pair, cx, |app| !app.issues.forges.reading());
    own.now(|says| says.held = Some("forge_issues"));

    pair.app.update(cx, AppState::refresh_issues_quietly);
    pair.app.read_with(cx, |app, _| {
        assert!(app.issues.forges.reading());
        assert!(!app.issues.forges.shown_reading());
    });
    own.release();
    until(&pair, cx, |app| !app.issues.forges.reading());

    let notified = std::rc::Rc::new(std::cell::Cell::new(false));
    let saw = std::rc::Rc::clone(&notified);
    pair.app.update(cx, AppState::reload_issues);
    let _watch = cx.update(|cx| {
        cx.observe(&pair.app, move |app, cx| {
            saw.set(!app.read(cx).issues.forges.shown_reading());
        })
    });
    had(&pair.own, "forge_issues", 3, cx);
    own.release();

    wait_until(cx, |_| notified.get());
}

#[gpui::test]
fn a_follow_up_names_the_revision_it_saw_and_no_change_keeps_the_rows(cx: &mut TestAppContext) {
    let held = api("Old");
    let (pair, own) = own_only(cx, &still_reading(of(&held)), &held);
    own.now(|says| says.held = Some("forge_issues"));
    pair.app.update(cx, |app, cx| {
        app.show(View::Issues, cx);
        app.refresh_issues(cx);
    });
    had(&pair.own, "forge_issues", 1, cx);
    own.release();
    had(&pair.own, "forge_issues", 2, cx);
    own.now(|says| says.list = unchanged());
    own.release();
    had(&pair.own, "forge_issues", 3, cx);
    own.release();
    had(&pair.own, "forge_issues", 4, cx);

    pair.app.read_with(cx, |app, _| {
        assert_eq!(app.issues.forges.rows().len(), 1, "what it holds stays");
        assert!(app.issues.forges.shown_reading(), "Refresh still turns");
    });
    let seen: Vec<_> = asked(&pair.own, "forge_issues")
        .iter()
        .map(|request| request["seen"].as_u64())
        .collect();
    assert_eq!(seen, [None, Some(1), Some(1), Some(1)]);
    own.now(|says| {
        says.list = listed(&of(&held));
        says.held = None;
    });
    own.release();
    until(&pair, cx, |app| !app.issues.forges.shown_reading());
}

/// `rows` while a Project's repository is still being named.
fn still_naming(mut rows: ForgeIssueList) -> ForgeIssueList {
    rows.sources = vec![SourceFreshness {
        source: TrackerSource::Github {
            project: crate::model::workspaces::testing::project_id(1),
            repo: None,
        },
        fetched_at: None,
        refreshing: true,
        failure: None,
        failure_since: None,
    }];
    rows
}

/// The titles of the rows the app holds.
fn titles(app: &AppState) -> Vec<String> {
    app.issues
        .forges
        .rows()
        .iter()
        .map(|row| row.issue.title.clone())
        .collect()
}

#[gpui::test]
fn words_are_searched_again_as_repositories_are_named_and_not_for_a_quiet_poll(
    cx: &mut TestAppContext,
) {
    let held = api("Old");
    let mut closed = github("acme/web", 7, 1);
    closed.state = IssueState::Completed;
    let complete = list(vec![
        row(held.row.issue.clone(), "node-1"),
        row(github("acme/web", 2, 1), "node-2"),
    ]);
    for typed_first in [true, false] {
        for named in [ForgeIssueList::default(), of(&held)] {
            let (pair, own) = own_only(cx, &still_naming(named), &held);
            own.now(|says| says.held = Some("forge_issues"));
            pair.app.update(cx, |app, cx| {
                app.show(View::Issues, cx);
                app.refresh_issues(cx);
            });
            had(&pair.own, "forge_issues", 1, cx);
            if typed_first {
                search(&pair, "acme", cx);
            }
            own.release();
            had(&pair.own, "forge_issues", 2, cx);
            if !typed_first {
                search(&pair, "acme", cx);
            }
            until(&pair, cx, |app| !app.issues.forges.searching());

            own.now(|says| {
                says.list = listed(&complete);
                says.found = found(&list(vec![row(closed.clone(), "node-7")]));
                says.held = None;
            });
            own.release();
            until(&pair, cx, |app| {
                titles(app).iter().any(|title| title == "acme/web 7")
                    && !app.issues.forges.searching()
                    && !app.issues.forges.reading()
            });

            let searched = queries(&pair.own).len();
            pair.app.update(cx, AppState::refresh_issues_quietly);
            until(&pair, cx, |app| !app.issues.forges.reading());
            assert_eq!(queries(&pair.own).len(), searched);
        }
    }
}

#[gpui::test]
fn an_answer_as_another_user_reads_the_list_once(cx: &mut TestAppContext) {
    let held = api("Old");
    let (pair, own) = own_only(cx, &listed_as("mia", &held), &held);
    pair.list(1, cx);
    until(&pair, cx, |app| !app.issues.forges.reading());
    own.now(|says| says.found = found(&listed_as("bo", &held)));
    let lists = asked(&pair.own, "forge_issues").len();

    for words in ["old", "ol"] {
        search(&pair, words, cx);
        until(&pair, cx, |app| {
            !app.issues.forges.searching() && !app.issues.forges.reading()
        });
        assert_eq!(asked(&pair.own, "forge_issues").len(), lists + 1);
    }

    own.now(|says| says.list = listed(&listed_as("bo", &held)));
    pair.app.update(cx, AppState::refresh_issues_quietly);
    until(&pair, cx, |app| {
        app.issues
            .forges
            .rows()
            .iter()
            .any(|row| row.hit && row.issue.viewer.as_deref() == Some("bo"))
    });
}

#[gpui::test]
fn a_detail_read_as_another_user_reads_the_list_and_opens_again(cx: &mut TestAppContext) {
    let held = api("Old");
    let (pair, own) = own_only(cx, &listed_as("mia", &held), &read_as("bo", held.clone()));
    pair.list(1, cx);
    until(&pair, cx, |app| !app.issues.forges.reading());
    own.now(|says| says.list = listed(&listed_as("bo", &held)));

    pair.open(cx);
    until(&pair, cx, |app| {
        app.issues.forges.rows()[0].issue.viewer.as_deref() == Some("bo")
    });
    pair.app.read_with(cx, |app, _| {
        assert!(
            !app.issues.forge_writable(),
            "bound to the row it came from"
        );
    });

    pair.app.update(cx, |app, cx| {
        app.open_forge_issue(
            crate::model::issues::forge_open::ForgeRef {
                url: PAGE.to_owned(),
                id: None,
            },
            cx,
        );
    });
    until(&pair, cx, |app| app.issues.forge_writable());
}

/// The closed issue only a search finds.
fn closed_hit() -> ForgeIssueList {
    let mut closed = github("acme/web", 7, 1);
    closed.state = IssueState::Completed;
    list(vec![row(closed, "node-7")])
}

#[gpui::test]
fn words_typed_while_signed_out_are_searched_at_the_sign_in(cx: &mut TestAppContext) {
    let held = api("Old");
    let mine = listed_as("mia", &held);
    let mut signed_out = mine.clone();
    signed_out.rows.clear();
    signed_out.repositories[0].viewer = None;
    signed_out.sources = vec![SourceFreshness {
        source: TrackerSource::Github {
            project: crate::model::workspaces::testing::project_id(1),
            repo: Some("acme/web".to_owned()),
        },
        fetched_at: None,
        refreshing: false,
        failure: Some(SourceProblem::GhNotAuthenticated),
        failure_since: None,
    }];
    let (pair, own) = own_only(cx, &signed_out, &held);
    pair.list(0, cx);
    until(&pair, cx, |app| !app.issues.forges.reading());
    search(&pair, "acme", cx);
    until(&pair, cx, |app| !app.issues.forges.searching());

    own.now(|says| {
        says.list = listed(&mine);
        says.found = found(&closed_hit());
    });
    pair.app.update(cx, AppState::refresh_issues_quietly);

    until(&pair, cx, |app| {
        titles(app).iter().any(|title| title == "acme/web 7")
    });
}

#[gpui::test]
fn hits_for_the_words_in_the_box_show_before_the_search_that_follows(cx: &mut TestAppContext) {
    let held = api("Old");
    let (pair, own) = own_only(cx, &of(&held), &held);
    pair.list(1, cx);
    until(&pair, cx, |app| !app.issues.forges.reading());
    own.now(|says| {
        says.found = found(&closed_hit());
        says.held = Some("search_forge_issues");
    });
    search(&pair, "acme", cx);
    had(&pair.own, "search_forge_issues", 1, cx);

    let two = list(vec![
        row(held.row.issue.clone(), "node-1"),
        row(github("acme/lib", 2, 1), "node-2"),
    ]);
    own.now(|says| says.list = listed(&two));
    pair.app.update(cx, AppState::refresh_issues_quietly);
    until(&pair, cx, |app| !app.issues.forges.reading());
    own.release();
    had(&pair.own, "search_forge_issues", 2, cx);

    pair.app.read_with(cx, |app, _| {
        assert!(titles(app).iter().any(|title| title == "acme/web 7"));
        assert!(app.issues.forges.searching(), "the next one is on its way");
    });
    own.release();
    until(&pair, cx, |app| !app.issues.forges.searching());
}

#[gpui::test]
fn a_search_with_no_hits_read_as_somebody_else_reads_the_list_at_once(cx: &mut TestAppContext) {
    let held = read_as("mia", api("Secret"));
    let (pair, own) = own_only(cx, &listed_as("mia", &held), &held);
    pair.list(1, cx);
    until(&pair, cx, |app| !app.issues.forges.reading());
    let mut theirs = listed_as("bo", &held);
    theirs.rows.clear();
    own.now(|says| {
        says.list = listed(&theirs);
        says.found = found(&theirs);
    });
    let lists = asked(&pair.own, "forge_issues").len();

    search(&pair, "secret", cx);

    until(&pair, cx, |app| {
        app.issues.forges.rows().is_empty()
            && !app.issues.forges.searching()
            && !app.issues.forges.reading()
    });
    assert_eq!(asked(&pair.own, "forge_issues").len(), lists + 1);
}
