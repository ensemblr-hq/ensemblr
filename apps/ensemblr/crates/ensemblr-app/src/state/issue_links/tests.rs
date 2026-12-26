use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

use ensemblr_client::integrations::{LinkReach, LinkSource, LinkState};
use ensemblr_client::settings::RepoFile;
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
        file: RepoFile::Parsed,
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

/// The names of the Linear links in `info`, in order.
fn names(info: &IssueLinksInfo) -> Vec<String> {
    let rows = info.linear.rows.iter();
    rows.filter_map(|row| row.name.clone()).collect()
}

/// The names of the Linear links `links` shows, in order; `None` before there
/// is an answer.
fn shown(links: &Entity<IssueLinks>, cx: &TestAppContext) -> Option<Vec<String>> {
    links.read_with(cx, |links, _| links.info().map(names))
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

/// One thread runs the pump and the test, so the pump has sent whatever it asks
/// next by the time the test has an answer, and the overview asked after it on
/// the same connection is answered after it.
#[test]
fn what_is_announced_while_an_answer_is_out_is_asked_for_once_after_it() {
    let (release, hold) = gate();
    let (arrived, mut first) = unbounded_channel();
    let fake = daemon(move |asked| {
        if asked == 1 {
            arrived.send(()).expect("the test waits for it");
            hold();
        }
        answer(&links(Some(&format!("answer {asked}"))))
    });
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .expect("the runtime starts");
    runtime.block_on(async {
        let client = Client::connect(fake.socket(), "issue links tests")
            .await
            .expect("the fake answers");
        let (nudge, nudged) = unbounded_channel();
        let (answers, mut answered) = unbounded_channel();
        let _pump = tokio::spawn(pump(client.clone(), project_id(1), nudged, answers));
        first.recv().await.expect("the links are asked for");

        for _ in 0..3 {
            fake.trackers_changed();
            nudge.send(()).expect("the pump listens");
        }
        drop(release);

        for expected in ["answer 1", "answer 2"] {
            let info = answered.recv().await.expect("the pump runs");
            assert_eq!(names(&info.expect("it is an answer")), [expected]);
        }
        client
            .integrations_overview()
            .await
            .expect("the fake answers");
        assert_eq!(asked(&fake), 2);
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

    links.update(cx, IssueLinks::nudge);
    wait_until(cx, |cx| {
        links.read_with(cx, |links, _| links.failure().is_some())
    });
    assert_eq!(shown(&links, cx), Some(vec!["Next".to_owned()]));

    links.update(cx, IssueLinks::nudge);
    wait_until(cx, |cx| {
        links.read_with(cx, |links, _| links.failure().is_none())
    });
}

/// Another Machine's daemon, whose Project 101 the app follows through a client
/// the test makes, and what has to stay for as long as it does.
struct Studio {
    app: Entity<AppState>,
    links: Entity<IssueLinks>,
    runtime: tokio::runtime::Runtime,
}

impl Studio {
    /// The links of `fake`'s Project, followed in `cx`.
    fn follow(fake: &FakeDaemon, cx: &mut TestAppContext) -> Self {
        FakeDaemon::allow(cx);
        let runtime = runtime::start().expect("the runtime starts");
        let io = Io::new(runtime.handle().clone());
        let client = Self::client(&runtime, fake);
        let app = cx.new(|_| {
            AppState::two_environments()
                .with_io(&io)
                .with_environment_client(Self::id(), client)
        });
        let links = cx.new(|cx| IssueLinks::new(app.clone(), Some(project_id(101)), cx));
        Self {
            app,
            links,
            runtime,
        }
    }

    /// The Environment's id.
    fn id() -> EnvironmentId {
        EnvironmentId::from_uuid(uuid::Uuid::from_u128(2))
    }

    /// A client of `fake`, connected on `runtime`.
    fn client(runtime: &tokio::runtime::Runtime, fake: &FakeDaemon) -> Client {
        runtime
            .block_on(Client::connect(fake.socket(), "issue links tests"))
            .expect("the fake answers")
    }

    /// Reaches the Machine through a new client from now on, of `fake`.
    fn reconnect(&self, fake: &FakeDaemon, cx: &mut TestAppContext) {
        let again = Self::client(&self.runtime, fake);
        self.app.update(cx, |app, cx| {
            app.set_environment_client(Self::id(), again);
            cx.notify();
        });
    }
}

#[gpui::test]
fn a_replaced_connections_late_answer_is_never_shown(cx: &mut TestAppContext) {
    let (release, hold) = gate();
    let slow = daemon(move |_| {
        hold();
        answer(&links(Some("late")))
    });
    let studio = Studio::follow(&slow, cx);
    let seen = Arc::new(Mutex::new(Vec::new()));
    let seeing = Arc::clone(&seen);
    let _watched = cx.update(|cx| {
        cx.observe(&studio.links, move |links, cx| {
            let info = links.read(cx).info().cloned();
            let mut seen = seeing.lock().expect("no test thread panicked holding it");
            seen.extend(info.map(|info| info.linear.rows));
        })
    });
    wait_until(cx, |_| asked(&slow) == 1);

    let link = Arc::new(Mutex::new("new"));
    let answered = Arc::clone(&link);
    let restarted = daemon(move |_| {
        let link = *answered.lock().expect("no test thread panicked holding it");
        answer(&links(Some(link)))
    });
    studio.reconnect(&restarted, cx);
    drop(release);
    let shows = |link: &str, cx: &mut TestAppContext| {
        wait_until(cx, |cx| {
            shown(&studio.links, cx) == Some(vec![link.to_owned()])
        });
    };
    shows("new", cx);

    *link.lock().expect("no test thread panicked holding it") = "newer";
    restarted.trackers_changed();
    shows("newer", cx);
    let seen = seen.lock().expect("no test thread panicked holding it");
    assert!(
        seen.iter().flatten().all(|row| row.id != "late"),
        "the first connection's answer came after it was replaced"
    );
}

#[gpui::test]
fn a_change_over_a_replaced_connection_holds_nothing_up_and_says_nothing(cx: &mut TestAppContext) {
    let (release, hold) = gate();
    let slow = FakeDaemon::start(move |request| match request["integrations"].as_str() {
        Some("subscribe") => overview(&[], &[]),
        Some("issue_links") => answer(&links(Some("old"))),
        _ => {
            hold();
            json!({"err": {"code": "internal"}})
        }
    });
    let studio = Studio::follow(&slow, cx);
    wait_until(cx, |cx| shown(&studio.links, cx).is_some());
    let pending = |cx: &TestAppContext| studio.links.read_with(cx, |links, _| links.pending());
    studio.links.update(cx, |links, cx| {
        links.change(LinkTracker::Linear, LinkChange::FollowFile, cx);
    });
    wait_until(cx, |_| {
        let requests = slow.requests("integrations");
        requests
            .iter()
            .any(|request| request["integrations"] == "change_issue_links")
    });
    assert!(pending(cx));

    let restarted = daemon(|_| answer(&links(Some("new"))));
    studio.reconnect(&restarted, cx);
    cx.run_until_parked();
    assert!(!pending(cx), "the new connection has no change on its way");
    drop(release);

    wait_until(cx, |cx| {
        shown(&studio.links, cx) == Some(vec!["new".to_owned()])
    });
    studio.links.read_with(cx, |links, _| {
        assert_eq!((links.refused(), links.failure()), (None, None));
    });
}

/// A daemon that answers the first request for the feed with what `first`
/// makes, and each later one as it should.
fn opens_late(first: impl Fn() -> Value + Send + Sync + 'static) -> FakeDaemon {
    let opened = AtomicU64::new(0);
    FakeDaemon::start(move |request| match request["integrations"].as_str() {
        Some("subscribe") if opened.fetch_add(1, Ordering::SeqCst) == 0 => first(),
        Some("issue_links") => answer(&links(Some("Next"))),
        _ => overview(&[], &[]),
    })
}

#[gpui::test]
fn a_feed_that_breaks_off_as_it_opens_is_opened_again(cx: &mut TestAppContext) {
    let (_release, hold) = gate();
    let fake = opens_late(move || {
        hold();
        done()
    });
    let studio = Studio::follow(&fake, cx);
    wait_until(cx, |_| !fake.requests("integrations").is_empty());

    fake.drop_connections();

    wait_until(cx, |cx| shown(&studio.links, cx).is_some());
    studio
        .links
        .read_with(cx, |links, _| assert_eq!(links.failure(), None));
}

#[gpui::test]
fn a_feed_the_daemon_refused_is_asked_for_again_with_the_dialog(cx: &mut TestAppContext) {
    let fake = opens_late(|| json!({"err": {"code": "internal"}}));
    let studio = Studio::follow(&fake, cx);
    wait_until(cx, |cx| {
        let failed = |links: &IssueLinks, _: &gpui::App| links.failure().is_some();
        studio.links.read_with(cx, failed)
    });

    wait_until(cx, |cx| {
        studio.links.update(cx, IssueLinks::nudge);
        shown(&studio.links, cx).is_some()
    });
}
