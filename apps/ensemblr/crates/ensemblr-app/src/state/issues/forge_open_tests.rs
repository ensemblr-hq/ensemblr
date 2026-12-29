//! An open belongs to the action that started it: what a later action, a move
//! elsewhere or a new listing leaves of an answer still on its way.

use ensemblr_client::integrations::{
    ForgeIssueDetail, ForgeIssueField, ForgeIssueList, ForgeIssueOutcome, ForgeIssueRefusal,
    SourceProblem,
};
use gpui::TestAppContext;
use serde_json::Value;

use super::forge_race_tests::{
    Machine, block, had, in_turn, linked, listed_as, of, page, read_as, refused, retitle, scripted,
    title, until,
};
use super::forge_tests::{PAGE, Pair, api, asked, listed, one, pair, saved};
use crate::model::View;
use crate::model::issues::IssueTarget;
use crate::model::issues::forge_open::Block;
use crate::model::issues::forge_tests::{detail, env, github};
use crate::model::workspaces::testing::workspace_id;
use crate::state::app::AppState;

/// `acme/web#1`, the second issue.
fn web() -> ForgeIssueDetail {
    detail(github("acme/web", 1, 1), "node-2", "Theirs")
}

/// The page of [`web`].
fn web_page() -> String {
    github("acme/web", 1, 1).url
}

/// A pair with `acme/api#1` listed by this Machine and open in the Issues view,
/// and `acme/web#1` listed by the other one, whose reads are held.
fn two_issues(cx: &mut TestAppContext) -> (Pair, Machine, Machine) {
    let (held, theirs) = (api("Old"), web());
    let (own, mine) = scripted(&of(&held), &held);
    let (studio, other) = in_turn(&of(&theirs), &theirs);
    let pair = pair(cx, own, studio);
    pair.list(2, cx);
    pair.open(cx);
    pair.app.update(cx, |app, cx| app.show(View::Issues, cx));
    other.now(|says| says.held = Some("forge_issue"));
    (pair, mine, other)
}

/// The two ways to open the second issue: its row, and a chip.
const WAYS: [fn(&mut AppState, &mut gpui::Context<'_, AppState>); 2] = [
    |app, cx| app.open_forge_issue(linked(&web_page()), cx),
    |app, cx| app.reveal_target(IssueTarget::Forge(linked(&web_page())), cx),
];

/// Reads every Environment's forge issues again.
fn read_again(app: &mut AppState, cx: &mut gpui::Context<'_, AppState>) {
    app.read_forge_lists((true, false), cx);
}

/// Waits until the app has taken every answer a machine answering in turn sent
/// before now: every list is read once more and answered.
fn caught_up(pair: &Pair, cx: &mut TestAppContext) {
    pair.app.update(cx, read_again);
    until(pair, cx, |app| !app.issues.forges.reading());
}

/// The page the list highlights.
fn highlighted(pair: &Pair, cx: &mut TestAppContext) -> Option<String> {
    pair.app.read_with(cx, |app, _| {
        app.issues.open.as_ref().map(|open| open.identifier.clone())
    })
}

#[gpui::test]
fn editing_ends_an_open_still_being_read(cx: &mut TestAppContext) {
    for way in WAYS {
        let (pair, _mine, other) = two_issues(cx);
        pair.app.update(cx, way);
        had(&pair.studio, "forge_issue", 1, cx);

        pair.app.update(cx, |app, cx| {
            app.edit_linear(true, cx);
            app.linear_draft_changed();
            assert!(!app.issues.loading());
        });
        assert_eq!(highlighted(&pair, cx).as_deref(), Some(PAGE));
        other.release();
        caught_up(&pair, cx);

        assert_eq!(title(&pair, cx).as_deref(), Some("Old"));
        assert_eq!(highlighted(&pair, cx).as_deref(), Some(PAGE));
        pair.app
            .read_with(cx, |app, _| assert!(app.issues.editing, "the draft stays"));
    }
}

#[gpui::test]
fn a_write_ends_an_open_still_being_read_and_keeps_its_refusal(cx: &mut TestAppContext) {
    let conflict = saved(
        &ForgeIssueOutcome::Conflict {
            changed: vec![ForgeIssueField::State],
        },
        &api("Theirs"),
    );
    let denied = refused(ForgeIssueRefusal::Denied);
    for (way, answer) in WAYS.into_iter().zip([conflict, denied]) {
        let (pair, mine, other) = two_issues(cx);
        mine.now(|says| {
            says.updated = answer;
            says.held = Some("update_forge_issue");
        });
        pair.app.update(cx, way);
        had(&pair.studio, "forge_issue", 1, cx);

        pair.app
            .update(cx, |app, cx| app.set_forge_issue_open(false, cx));
        had(&pair.own, "update_forge_issue", 1, cx);
        other.release();
        caught_up(&pair, cx);
        mine.release();
        pair.settled(cx);

        assert_eq!(highlighted(&pair, cx).as_deref(), Some(PAGE));
        pair.app.read_with(cx, |app, _| {
            let held = app.issues.detail.as_ref().expect("still open");
            assert_eq!(held.issue.url, PAGE);
            let open = app.issues.forge_open.as_ref().expect("open");
            assert!(open.outcome.is_some() || app.issues.failure.is_some());
        });
    }
}

#[gpui::test]
fn a_clicked_link_shows_as_loading_until_it_is_answered(cx: &mut TestAppContext) {
    let (pair, _mine, other) = two_issues(cx);
    pair.app.update(cx, |app, cx| app.show(View::Workspace, cx));

    pair.app.update(cx, |app, cx| {
        app.reveal_target(IssueTarget::Forge(linked(&web_page())), cx);
        assert!(app.link_pending(&web_page()));
        assert!(!app.link_pending(PAGE));
        assert_eq!(app.view(), View::Workspace);
    });
    other.release();
    until(&pair, cx, |app| app.view() == View::Issues);

    pair.app
        .read_with(cx, |app, _| assert!(!app.link_pending(&web_page())));
    assert_eq!(title(&pair, cx).as_deref(), Some("acme/web 1"));
}

/// The ways a user moves on from where a link was clicked, the last coming
/// back.
const MOVES: [fn(&mut AppState, &mut gpui::Context<'_, AppState>); 3] = [
    |app, cx| app.show(View::Board, cx),
    |app, cx| app.select(workspace_id(1), cx),
    |app, cx| {
        app.show(View::Board, cx);
        app.show(View::Workspace, cx);
    },
];

#[gpui::test]
fn a_link_the_user_moved_on_from_changes_nothing(cx: &mut TestAppContext) {
    let unread = refused(ForgeIssueRefusal::Unread {
        problem: SourceProblem::GhNotAuthenticated,
    });
    for (at, moved) in MOVES.into_iter().enumerate() {
        for answer in [one(&web()), unread.clone()] {
            let (pair, _mine, other) = two_issues(cx);
            other.now(|says| says.one = answer);
            pair.app.update(cx, |app, cx| app.show(View::Workspace, cx));
            pair.app.update(cx, |app, cx| {
                app.reveal_target(IssueTarget::Forge(linked(&web_page())), cx);
            });
            had(&pair.studio, "forge_issue", 1, cx);

            pair.app.update(cx, |app, cx| {
                moved(app, cx);
                assert!(!app.link_pending(&web_page()), "move {at}");
            });
            let view = pair.app.read_with(cx, |app, _| app.view());
            other.release();
            caught_up(&pair, cx);

            assert_eq!(title(&pair, cx).as_deref(), Some("Old"), "move {at}");
            pair.app.read_with(cx, |app, _| {
                assert_eq!(app.view(), view, "move {at}");
                assert_eq!(app.issues.failure, None, "move {at}");
            });
        }
    }
    assert_eq!(cx.opened_url(), None);
}

#[gpui::test]
fn a_link_moved_on_from_asks_no_other_machine_and_opens_no_browser(cx: &mut TestAppContext) {
    let elsewhere = "https://github.com/upstream/api/issues/3";
    let held = api("Old");
    let (own, mine) = in_turn(&ForgeIssueList::default(), &held);
    let (studio, _theirs) = scripted(&ForgeIssueList::default(), &held);
    let pair = pair(cx, own, studio);
    mine.now(|says| {
        says.one = refused(ForgeIssueRefusal::UnknownRepository);
        says.held = Some("forge_issue");
    });
    pair.app.update(cx, |app, cx| {
        app.reveal_target(IssueTarget::Forge(linked(elsewhere)), cx);
    });
    had(&pair.own, "forge_issue", 1, cx);

    pair.app.update(cx, |app, cx| app.show(View::Board, cx));
    mine.release();
    caught_up(&pair, cx);
    caught_up(&pair, cx);

    assert_eq!(asked(&pair.studio, "forge_issue"), [] as [Value; 0]);
    assert_eq!(cx.opened_url(), None);
}

/// An issue of a repository neither Machine lists.
const UNLISTED: &str = "https://github.com/upstream/api/issues/3";

/// What a Machine still naming repositories answers to a page none of them
/// holds.
fn not_named_yet() -> Value {
    refused(ForgeIssueRefusal::Unread {
        problem: SourceProblem::GhFailed,
    })
}

/// A pair whose own Machine can't say whose [`UNLISTED`] is yet, listing
/// `list`, and whose other one answers `studio` for it; the link clicked.
fn link_while_naming(
    cx: &mut TestAppContext,
    list: &ForgeIssueList,
    studio: Value,
) -> (Pair, Machine, Machine) {
    let held = api("Old");
    let (own, mine) = scripted(list, &held);
    let (other, theirs) = scripted(&ForgeIssueList::default(), &held);
    let pair = pair(cx, own, other);
    mine.now(|says| says.one = not_named_yet());
    theirs.now(|says| says.one = studio);
    (pair, mine, theirs)
}

/// Clicks a link to `url`.
fn click_link(pair: &Pair, url: &str, cx: &mut TestAppContext) {
    pair.app.update(cx, |app, cx| {
        app.reveal_target(IssueTarget::Forge(linked(url)), cx);
    });
}

#[gpui::test]
fn an_unlisted_link_a_naming_machine_cant_place_is_asked_of_the_next(cx: &mut TestAppContext) {
    let mut found = web();
    found.row.issue.url = UNLISTED.to_owned();
    found.detail.issue.url = UNLISTED.to_owned();
    let (pair, _mine, _theirs) = link_while_naming(cx, &ForgeIssueList::default(), one(&found));

    click_link(&pair, UNLISTED, cx);
    until(&pair, cx, |app| app.issues.forge_open.is_some());

    pair.app.read_with(cx, |app, _| {
        let open = app.issues.forge_open.as_ref().expect("open");
        assert_eq!(open.env, env(2));
    });
    assert_eq!(cx.opened_url(), None);
}

#[gpui::test]
fn an_unlisted_link_nobody_can_read_opens_in_the_browser(cx: &mut TestAppContext) {
    let unknown = refused(ForgeIssueRefusal::UnknownRepository);
    let cases = [
        (UNLISTED, not_named_yet()),
        ("https://github.com/upstream/api/issues/4", unknown),
    ];
    for (url, studio) in cases {
        let (pair, _mine, _theirs) = link_while_naming(cx, &ForgeIssueList::default(), studio);

        click_link(&pair, url, cx);
        crate::state::fake_daemon::wait_until(cx, |cx| cx.opened_url().as_deref() == Some(url));

        pair.app.read_with(cx, |app, _| {
            assert_eq!(app.view(), View::Workspace);
            assert_eq!(app.issues.failure, None);
        });
        assert_eq!(asked(&pair.studio, "forge_issue").len(), 1);
    }
}

#[gpui::test]
fn a_link_to_a_repository_its_machine_knows_says_the_read_error(cx: &mut TestAppContext) {
    let mut known = of(&api("Old"));
    known.rows.clear();
    let (pair, _mine, _theirs) = link_while_naming(cx, &known, one(&api("Theirs")));
    pair.app.update(cx, read_again);
    until(&pair, cx, |app| !app.issues.forges.reading());

    click_link(&pair, PAGE, cx);
    until(&pair, cx, |app| app.issues.failure.is_some());

    pair.app
        .read_with(cx, |app, _| assert_eq!(app.view(), View::Issues));
    assert_eq!(asked(&pair.studio, "forge_issue"), [] as [Value; 0]);
}

/// Lists `list` on `machine` and waits until the app's rows are as `held`
/// says.
fn relisted(
    pair: &Pair,
    machine: &Machine,
    list: &ForgeIssueList,
    held: impl Fn(&AppState) -> bool,
    cx: &mut TestAppContext,
) {
    machine.now(|says| says.list = listed(list));
    pair.app.update(cx, read_again);
    until(pair, cx, held);
}

#[gpui::test]
fn a_selected_row_is_read_as_who_listed_it_when_it_was_selected(cx: &mut TestAppContext) {
    let held = read_as("mia", api("Old"));
    let gone = ForgeIssueList {
        rows: Vec::new(),
        ..listed_as("bo", &held)
    };
    for later in [listed_as("bo", &held), gone] {
        let (own, mine) = scripted(&listed_as("mia", &held), &read_as("bo", held.clone()));
        let (studio, _theirs) = scripted(&ForgeIssueList::default(), &held);
        let pair = pair(cx, own, studio);
        pair.list(1, cx);
        mine.now(|says| says.held = Some("forge_issue"));
        pair.app
            .update(cx, |app, cx| app.open_forge_issue(page("node-1"), cx));
        had(&pair.own, "forge_issue", 1, cx);

        let rows = later.rows.len();
        relisted(
            &pair,
            &mine,
            &later,
            |app| {
                let held = app.issues.forges.rows();
                held.len() == rows
                    && held
                        .iter()
                        .all(|row| row.issue.viewer.as_deref() == Some("bo"))
            },
            cx,
        );
        mine.release();
        until(&pair, cx, |app| app.issues.forge_open.is_some());

        pair.app.update(cx, |app, cx| {
            assert!(matches!(block(app), Some(Block::SignIn(_))));
            let open = app.issues.forge_open.as_ref().expect("open");
            assert_eq!(open.viewer.as_deref(), Some("mia"));
            app.tick_forge_assignee("bo".to_owned(), true, cx);
            app.set_forge_issue_open(false, cx);
            app.save_linear_issue(retitle("Mine"), cx);
        });
        assert_eq!(asked(&pair.own, "update_forge_issue"), [] as [Value; 0]);
    }
}

#[gpui::test]
fn a_listed_row_is_asked_of_its_machine_alone(cx: &mut TestAppContext) {
    let held = api("Old");
    for link in [false, true] {
        let (own, _mine) = scripted(&ForgeIssueList::default(), &held);
        let (studio, theirs) = scripted(&of(&held), &held);
        let pair = pair(cx, own, studio);
        pair.list(1, cx);
        theirs.now(|says| says.one = refused(ForgeIssueRefusal::UnknownRepository));

        pair.app.update(cx, |app, cx| {
            if link {
                app.reveal_target(IssueTarget::Forge(linked(PAGE)), cx);
            } else {
                app.open_forge_issue(linked(PAGE), cx);
            }
        });
        if link {
            crate::state::fake_daemon::wait_until(cx, |cx| {
                cx.opened_url().as_deref() == Some(PAGE)
            });
        } else {
            until(&pair, cx, |app| app.issues.failure.is_some());
        }

        assert_eq!(asked(&pair.own, "forge_issue"), [] as [Value; 0]);
    }
}

#[gpui::test]
fn a_chip_that_reopens_the_draft_keeps_its_machine_and_user(cx: &mut TestAppContext) {
    let held = read_as("mia", api("Old"));
    let (own, mine) = scripted(&ForgeIssueList::default(), &held);
    let (studio, theirs) = scripted(&listed_as("mia", &held), &held);
    let pair = pair(cx, own, studio);
    pair.list(1, cx);
    pair.open(cx);
    pair.app.update(cx, |app, cx| {
        app.edit_linear(true, cx);
        app.linear_draft_changed();
    });
    let mut newer = read_as("jo", held.clone());
    newer.row.issue.updated_at = "2026-04-01T00:00:00Z".to_owned();
    relisted(
        &pair,
        &mine,
        &of(&newer),
        |app| app.issues.forges.rows()[0].env == env(1),
        cx,
    );
    theirs.now(|says| says.one = one(&read_as("bo", api("Bo's"))));

    pair.app.update(cx, |app, cx| {
        app.reveal_target(IssueTarget::Forge(linked(PAGE)), cx);
    });
    until(&pair, cx, |app| {
        matches!(block(app), Some(Block::SignIn(_)))
    });

    pair.app.read_with(cx, |app, _| {
        assert!(app.issues.editing, "the draft stays");
        let open = app.issues.forge_open.as_ref().expect("open");
        assert_eq!((open.env, open.viewer.as_deref()), (env(2), Some("mia")));
    });
    assert_eq!(asked(&pair.own, "forge_issue"), [] as [Value; 0]);
}

#[gpui::test]
fn a_late_save_of_somebody_signed_out_closes_the_editor_and_lists_nothing(cx: &mut TestAppContext) {
    let held = read_as("mia", api("Old"));
    let signed_out = {
        let mut list = listed_as("mia", &held);
        list.rows.clear();
        list.repositories[0].viewer = None;
        list
    };
    let another = ForgeIssueList {
        rows: Vec::new(),
        ..listed_as("bo", &held)
    };
    for later in [signed_out, another] {
        let (own, mine) = scripted(&listed_as("mia", &held), &held);
        let (studio, _theirs) = scripted(&ForgeIssueList::default(), &held);
        let pair = pair(cx, own, studio);
        pair.list(1, cx);
        pair.open(cx);
        mine.now(|says| {
            says.updated = saved(&ForgeIssueOutcome::Saved, &read_as("mia", api("Mine")));
            says.held = Some("update_forge_issue");
        });
        pair.retitle("Mine", cx);
        had(&pair.own, "update_forge_issue", 1, cx);

        relisted(
            &pair,
            &mine,
            &later,
            |app| app.issues.forges.rows().is_empty(),
            cx,
        );
        mine.release();
        pair.settled(cx);

        pair.app.update(cx, |app, cx| {
            assert!(!app.issues.editing, "the editor is done");
            assert_eq!(app.issues.forges.rows().len(), 0);
            app.close_linear_issue(cx);
        });
        relisted(&pair, &mine, &later, |app| !app.issues.forges.reading(), cx);
        pair.app
            .read_with(cx, |app, _| assert_eq!(app.issues.forges.rows().len(), 0));
    }
}

#[gpui::test]
fn an_issue_that_is_gone_keeps_the_draft_and_only_its_error_names_why(cx: &mut TestAppContext) {
    let held = api("Old");
    let (own, mine) = scripted(&of(&held), &held);
    let (studio, _theirs) = scripted(&ForgeIssueList::default(), &held);
    let pair = pair(cx, own, studio);
    pair.list(1, cx);
    pair.open(cx);
    mine.now(|says| {
        says.updated = refused(ForgeIssueRefusal::NotFound);
        says.one = refused(ForgeIssueRefusal::NotFound);
    });

    pair.retitle("Mine", cx);
    until(&pair, cx, |app| app.issues.failure.is_some());

    pair.app.read_with(cx, |app, _| {
        assert!(app.issues.editing, "the draft stays");
        assert_eq!(block(app), Some(&Block::Stale));
    });
    let note = crate::strings::integrations::forge_issues::STALE.get();
    assert!(!note.to_lowercase().contains("connection"), "{note}");
}
