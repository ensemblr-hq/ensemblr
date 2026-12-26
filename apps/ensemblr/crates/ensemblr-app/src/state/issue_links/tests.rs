use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

use ensemblr_client::integrations::{LinkReach, LinkSource, LinkState};
use ensemblr_core::EnvironmentId;
use ensemblr_core::integrations::LinkKind;
use gpui::{AppContext as _, TestAppContext};
use serde_json::{Value, json};

use super::*;
use crate::model::workspaces::testing::{project, project_id};
use crate::runtime::{self, Io};
use crate::state::fake_daemon::{FakeDaemon, done, gate, overview, subscribed, wait_until};
use crate::ui::snapshots::issue_links::{choice, row, tracker};

/// The links of a repository that takes issues from the Linear project `name`
/// alone, or of one with no link and nothing to choose.
fn links(name: Option<&str>) -> IssueLinksInfo {
    let rows: Vec<_> = name
        .into_iter()
        .map(|name| row(LinkKind::Project, name, "", name, "Acme"))
        .collect();
    let choices = rows.iter().map(choice).collect();
    IssueLinksInfo {
        reach: LinkReach::OutsideFleet,
        linear: tracker(LinkSource::Picked, rows, choices, Vec::new()),
        kaneo: tracker(LinkSource::Nowhere, Vec::new(), Vec::new(), Vec::new()),
    }
}

/// The daemon's answer that holds `info`.
fn answer(info: &IssueLinksInfo) -> Value {
    json!({"ok": {"type": "integrations", "integrations": "issue_links", "info": info}})
}

/// A daemon with Project 1 that answers the question for its links with what
/// `asked` makes of the question's number, from 1.
fn daemon(asked: impl Fn(u64) -> Value + Send + Sync + 'static) -> FakeDaemon {
    let count = AtomicU64::new(0);
    FakeDaemon::start(move |request| {
        match (request["type"].as_str(), request["integrations"].as_str()) {
            (Some("subscribe_workspaces"), _) => {
                subscribed(&json!([project(1, "web")]), &json!([]))
            }
            (_, Some("overview" | "subscribe")) => overview(&[(1, "acme")], &[]),
            (_, Some("issue_links")) => asked(count.fetch_add(1, Ordering::SeqCst) + 1),
            _ => done(),
        }
    })
}

/// How many times `fake` was asked for the links.
fn asked(fake: &FakeDaemon) -> usize {
    let requests = fake.requests("integrations");
    let asked = requests
        .iter()
        .filter(|request| request["integrations"] == "issue_links");
    asked.count()
}

/// The names of the Linear links `links` shows, in order; `None` before there
/// is an answer.
fn shown(links: &Entity<IssueLinks>, cx: &TestAppContext) -> Option<Vec<String>> {
    links.read_with(cx, |links, _| {
        let rows = &links.info()?.linear.rows;
        Some(rows.iter().filter_map(|row| row.name.clone()).collect())
    })
}

/// The links of Project 1 of `fake`, whose app and runtime come beside them:
/// both have to stay for as long as the links are asked for.
fn links_of(
    fake: &FakeDaemon,
    cx: &mut TestAppContext,
) -> (
    Entity<IssueLinks>,
    Entity<AppState>,
    tokio::runtime::Runtime,
) {
    FakeDaemon::allow(cx);
    let runtime = runtime::start().expect("the runtime starts");
    let io = Io::new(runtime.handle().clone());
    let app =
        cx.new(|cx| AppState::connect(&io, crate::state::app::tests::places(fake.socket()), cx));
    wait_until(cx, |cx| {
        app.read_with(cx, |app, _| app.store().project(project_id(1)).is_some())
    });
    let links = cx.new(|cx| IssueLinks::new(app.clone(), Some(project_id(1)), cx));
    (links, app, runtime)
}

/// A cache change alone, with no account changed: how a team that was added in
/// the tracker, or a slow account's late answer, reaches an open pane.
#[gpui::test]
fn a_cache_change_after_an_empty_list_brings_the_new_choices(cx: &mut TestAppContext) {
    let fake = daemon(|asked| answer(&links((asked > 1).then_some("Next"))));
    let (links, _app, _runtime) = links_of(&fake, cx);
    wait_until(cx, |cx| shown(&links, cx) == Some(Vec::new()));

    fake.trackers_changed();

    wait_until(cx, |cx| shown(&links, cx) == Some(vec!["Next".to_owned()]));
    links.read_with(cx, |links, _| {
        let linear = &links.info().expect("it was answered").linear;
        assert_eq!(linear.choices.len(), 1);
        assert_eq!(linear.rows[0].state, LinkState::Found);
    });
}

#[gpui::test]
fn what_is_announced_while_an_answer_is_out_is_asked_for_once_after_it(cx: &mut TestAppContext) {
    let (release, hold) = gate();
    let fake = daemon(move |asked| {
        if asked == 1 {
            hold();
        }
        answer(&links(Some(&format!("answer {asked}"))))
    });
    let (links, _app, _runtime) = links_of(&fake, cx);
    wait_until(cx, |_| asked(&fake) == 1);

    for _ in 0..3 {
        fake.trackers_changed();
        links.read_with(cx, |links, _| links.nudge());
    }
    assert_eq!(asked(&fake), 1, "one question at a time");
    drop(release);

    wait_until(cx, |cx| {
        shown(&links, cx).is_some_and(|names| names != ["answer 1"])
    });
}

#[gpui::test]
fn a_failure_is_said_until_the_links_are_read_and_hides_none(cx: &mut TestAppContext) {
    let fake = daemon(|asked| {
        if asked == 2 {
            json!({"err": {"code": "internal"}})
        } else {
            answer(&links(Some("Next")))
        }
    });
    let (links, _app, _runtime) = links_of(&fake, cx);
    wait_until(cx, |cx| shown(&links, cx).is_some());

    links.read_with(cx, |links, _| links.nudge());
    wait_until(cx, |cx| {
        links.read_with(cx, |links, _| links.failure().is_some())
    });
    assert_eq!(shown(&links, cx), Some(vec!["Next".to_owned()]));

    links.read_with(cx, |links, _| links.nudge());
    wait_until(cx, |cx| {
        links.read_with(cx, |links, _| links.failure().is_none())
    });
}

/// A daemon that answers from `link`, for a Project of another Machine.
fn studio_daemon(link: Arc<Mutex<Option<&'static str>>>) -> FakeDaemon {
    daemon(move |_| {
        answer(&links(
            *link.lock().expect("no test thread panicked holding it"),
        ))
    })
}

#[gpui::test]
fn a_replaced_connections_late_answer_is_never_shown(cx: &mut TestAppContext) {
    FakeDaemon::allow(cx);
    let runtime = runtime::start().expect("the runtime starts");
    let io = Io::new(runtime.handle().clone());
    let client = |fake: &FakeDaemon| {
        runtime
            .block_on(Client::connect(fake.socket(), "issue links tests"))
            .expect("the fake answers")
    };
    let studio = EnvironmentId::from_uuid(uuid::Uuid::from_u128(2));
    let (release, hold) = gate();
    let slow = daemon(move |_| {
        hold();
        answer(&links(Some("late")))
    });
    let first = client(&slow);
    let app = cx.new(|_| {
        AppState::two_environments()
            .with_io(&io)
            .with_environment_client(studio, first)
    });
    let links = cx.new(|cx| IssueLinks::new(app.clone(), Some(project_id(101)), cx));
    let seen = Arc::new(Mutex::new(Vec::new()));
    let seeing = Arc::clone(&seen);
    let _watched = cx.update(|cx| {
        cx.observe(&links, move |links, cx| {
            let info = links.read(cx).info().cloned();
            let mut seen = seeing.lock().expect("no test thread panicked holding it");
            seen.extend(info.map(|info| info.linear.rows));
        })
    });
    wait_until(cx, |_| asked(&slow) == 1);

    let link = Arc::new(Mutex::new(Some("new")));
    let restarted = studio_daemon(Arc::clone(&link));
    let again = client(&restarted);
    app.update(cx, |app, cx| {
        app.set_environment_client(studio, again);
        cx.notify();
    });
    drop(release);
    wait_until(cx, |cx| shown(&links, cx) == Some(vec!["new".to_owned()]));

    *link.lock().expect("no test thread panicked holding it") = Some("newer");
    restarted.trackers_changed();
    wait_until(cx, |cx| shown(&links, cx) == Some(vec!["newer".to_owned()]));
    let seen = seen.lock().expect("no test thread panicked holding it");
    assert!(
        seen.iter().flatten().all(|row| row.id != "late"),
        "the first connection's answer came after it was replaced"
    );
}
