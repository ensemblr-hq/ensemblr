use std::sync::{Arc, Mutex};

use ensemblr_client::integrations::{LinkState, Listed};
use ensemblr_core::integrations::{IssueLink, LinkKind};
use ensemblr_ui::probe;
use gpui::{Bounds, Entity, Pixels, TestAppContext, VisualTestContext};
use serde_json::{Value, json};

use super::*;
use crate::model::workspaces::testing::{project, project_id};
use crate::runtime::{self, Io};
use crate::state::fake_daemon::{
    FakeDaemon, done, gate, overview, subscribed, wait_closed, wait_until, wait_until_window,
};
use crate::ui::snapshots::issue_links::{account, choice, row as link, tracker};

/// What the fake daemon answers for the links, which a test changes.
type Held = Arc<Mutex<IssueLinksInfo>>;

/// The links of a repository with the team `OPS` from its settings file, over
/// the choices Next, a project, and Engineering, a team.
fn from_file() -> IssueLinksInfo {
    let next = link(LinkKind::Project, "next", "", "Next", "Acme");
    let team = link(LinkKind::Container, "team", "ENG", "Engineering", "Acme");
    let ops = LinkRow {
        organizations: Vec::new(),
        state: LinkState::Missing,
        ..link(LinkKind::Container, "OPS", "", "OPS", "")
    };
    let accounts = vec![account("Acme", Listed::Listed)];
    IssueLinksInfo {
        file: RepoFile::Parsed,
        reach: LinkReach::OutsideFleet,
        linear: tracker(
            LinkSource::File,
            vec![ops],
            vec![choice(&next), choice(&team)],
            accounts,
        ),
        kaneo: tracker(LinkSource::Nowhere, Vec::new(), Vec::new(), Vec::new()),
    }
}

/// The links of a repository with none, over the Linear projects `names`.
fn offering(names: &[&str]) -> IssueLinksInfo {
    let choices = names
        .iter()
        .map(|name| choice(&link(LinkKind::Project, name, "", name, "Acme")))
        .collect();
    let accounts = vec![account("Acme", Listed::Listed)];
    IssueLinksInfo {
        linear: tracker(LinkSource::Picked, Vec::new(), choices, accounts),
        ..from_file()
    }
}

/// A daemon with one repository, whose links are what `held` says and whose
/// changes it takes without making them, or refuses with `refusal`.
fn daemon(held: &Held, refusal: Option<Value>) -> FakeDaemon {
    let held = Arc::clone(held);
    FakeDaemon::start(move |request| {
        match (request["type"].as_str(), request["integrations"].as_str()) {
            (Some("subscribe_workspaces"), _) => {
                subscribed(&json!([project(1, "web")]), &json!([]))
            }
            (_, Some("overview" | "subscribe")) => overview(&[(1, "acme")], &[]),
            (_, Some("issue_links")) => {
                let held = held.lock().expect("no test thread panicked holding it");
                json!({"ok": {
                    "type": "integrations", "integrations": "issue_links", "info": *held,
                }})
            }
            (_, Some("change_issue_links")) => refusal
                .clone()
                .map_or_else(done, |refusal| json!({"err": refusal})),
            _ => done(),
        }
    })
}

/// The changes `fake` was sent, in order.
fn sent(fake: &FakeDaemon) -> Vec<LinkChange> {
    fake.requests("integrations")
        .iter()
        .filter(|request| request["integrations"] == "change_issue_links")
        .map(|request| {
            assert_eq!(request["tracker"], "linear");
            serde_json::from_value(request["change"].clone()).expect("a change")
        })
        .collect()
}

/// Makes `info` what the daemon behind `held` and `fake` has, and has it say so.
fn announce(fake: &FakeDaemon, held: &Held, info: IssueLinksInfo) {
    *held.lock().expect("no test thread panicked holding it") = info;
    fake.trackers_changed();
}

/// The pane for the repository of `fake`, in a window whose root shows dialogs,
/// before its links are there.
fn opening<'a>(
    fake: &FakeDaemon,
    cx: &'a mut TestAppContext,
) -> (
    Entity<IssuesPane>,
    &'a mut VisualTestContext,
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
    cx.update(gpui_component::init);
    cx.update(ensemblr_ui::theme::init);
    let pane = cx.new(|cx| IssuesPane::new(app, Some(project_id(1)), cx));
    let body = pane.clone();
    let (_, window) = cx.add_window_view(|window, cx| gpui::base::Root::new(body, window, cx));
    (pane, window, runtime)
}

/// [`opening`] the pane for the repository of `fake`, once its links are there,
/// drawn.
fn on_issues<'a>(
    fake: &FakeDaemon,
    cx: &'a mut TestAppContext,
) -> (
    Entity<IssuesPane>,
    &'a mut VisualTestContext,
    tokio::runtime::Runtime,
) {
    let (pane, window, runtime) = opening(fake, cx);
    wait_until_window(window, |cx| source(&pane, cx).is_some());
    draw(window);
    (pane, window, runtime)
}

/// Draws `window` once more.
fn draw(window: &mut VisualTestContext) {
    window.run_until_parked();
    window.update(|window, cx| window.draw(cx).clear(cx));
}

/// Where `window`, drawn anew, has the control whose probe is `probe`; `None`
/// when it has none.
fn place(window: &mut VisualTestContext, probe: &str) -> Option<Bounds<Pixels>> {
    probe::clear();
    window.update(|window, _| window.refresh());
    draw(window);
    probe::bounds(probe)
}

/// Clicks the control of `window` whose probe is `probe`.
fn click(window: &mut VisualTestContext, probe: &str) {
    let bounds = place(window, probe).expect("the control is drawn");
    window.simulate_click(bounds.center(), gpui::Modifiers::default());
}

/// Clicks the Remove of a row, and answers the question the last link asks.
fn remove_last(window: &mut VisualTestContext, probe: &str) {
    click(window, probe);
    window.run_until_parked();
    window.update(ensemblr_ui::dialog::submit);
}

/// Waits until `fake` got `count` changes and `pane` has the answer to the last.
fn landed(
    fake: &FakeDaemon,
    pane: &Entity<IssuesPane>,
    count: usize,
    window: &mut VisualTestContext,
) {
    wait_until_window(window, |cx| {
        sent(fake).len() == count && !pane.read_with(cx, |pane, cx| pane.links.read(cx).pending())
    });
}

/// Opens the dialog for Linear over `pane`.
fn open(pane: &Entity<IssuesPane>, window: &mut VisualTestContext) {
    let links = pane.read_with(window, |pane, _| pane.links.clone());
    window.update(|window, cx| {
        dialog::open(&links, LinkTracker::Linear, window, cx);
    });
    window.run_until_parked();
}

/// The Linear project `name` as the dialog sends it.
fn added(id: &str, name: &str) -> LinkChange {
    LinkChange::Add {
        link: IssueLink {
            kind: LinkKind::Project,
            id: id.to_owned(),
            name: name.to_owned(),
            teams: Vec::new(),
        },
    }
}

/// The settings, which the other Repository panes read, are never asked for:
/// what this one shows is all in the one answer.
#[gpui::test]
fn a_first_read_that_breaks_off_is_made_again_and_drawn(cx: &mut TestAppContext) {
    let (release, hold) = gate();
    let fake = FakeDaemon::start(move |request| {
        match (request["type"].as_str(), request["integrations"].as_str()) {
            (Some("subscribe_workspaces"), _) => {
                subscribed(&json!([project(1, "web")]), &json!([]))
            }
            (_, Some("overview" | "subscribe")) => overview(&[(1, "acme")], &[]),
            (_, Some("issue_links")) => {
                hold();
                json!({"ok": {
                    "type": "integrations", "integrations": "issue_links", "info": from_file(),
                }})
            }
            _ => json!({"err": {"code": "internal"}}),
        }
    });
    let (_pane, window, _runtime) = opening(&fake, cx);
    let asked = |fake: &FakeDaemon| {
        let requests = fake.requests("integrations");
        requests
            .iter()
            .any(|request| request["integrations"] == "issue_links")
    };
    wait_until_window(window, |_| asked(&fake));

    fake.drop_connections();
    drop(release);

    wait_until_window(window, |window| {
        place(window, "issue-links-remove-linear-0").is_some()
    });
    assert_eq!(fake.requests("read_repo_settings"), Vec::<Value>::new());
}

#[gpui::test]
fn enter_in_the_dialog_sends_the_one_thing_picked_and_closes(cx: &mut TestAppContext) {
    let held = Arc::new(Mutex::new(from_file()));
    let fake = daemon(&held, None);
    let (pane, window, _runtime) = on_issues(&fake, cx);

    open(&pane, window);
    window.simulate_input("nex");
    window.run_until_parked();
    window.simulate_keystrokes("enter");

    wait_closed(window);
    landed(&fake, &pane, 1, window);
    assert_eq!(sent(&fake), [added("next", "Next")]);
}

#[gpui::test]
fn picking_what_is_linked_already_only_closes_the_dialog(cx: &mut TestAppContext) {
    let mut info = from_file();
    info.linear.choices[0].linked = true;
    let fake = daemon(&Arc::new(Mutex::new(info)), None);
    let (pane, window, _runtime) = on_issues(&fake, cx);

    open(&pane, window);
    window.simulate_keystrokes("enter");

    wait_closed(window);
    assert_eq!(sent(&fake), []);
}

#[gpui::test]
fn each_button_sends_what_it_says_and_nothing_else(cx: &mut TestAppContext) {
    let mut info = from_file();
    info.reach = LinkReach::ThisClone;
    info.linear.source = LinkSource::Picked;
    info.linear.this_clone = true;
    let held = Arc::new(Mutex::new(info));
    let fake = daemon(&held, None);
    let (pane, window, _runtime) = on_issues(&fake, cx);
    let removed = LinkChange::Remove {
        kind: LinkKind::Container,
        id: "OPS".to_owned(),
    };

    let clicks = [
        ("issue-links-remove-linear-0", removed),
        ("issue-links-use-file-linear", LinkChange::FollowFile),
        ("issue-links-share-linear", LinkChange::Share),
    ];
    for (at, (probe, change)) in clicks.into_iter().enumerate() {
        if matches!(change, LinkChange::Remove { .. }) {
            remove_last(window, probe);
        } else {
            click(window, probe);
        }
        landed(&fake, &pane, at + 1, window);
        assert_eq!(sent(&fake)[at], change);
    }

    assert!(place(window, "issue-links-add-linear").is_some());
    let mut unreadable = from_file();
    unreadable.linear.source = LinkSource::Unreadable;
    unreadable.linear.rows.clear();
    announce(&fake, &held, unreadable);
    wait_until_window(window, |cx| {
        source(&pane, cx) == Some(LinkSource::Unreadable)
    });
    assert_eq!(place(window, "issue-links-add-linear"), None);
    click(window, "issue-links-use-file-linear");
    landed(&fake, &pane, 4, window);
    assert_eq!(sent(&fake)[3], LinkChange::FollowFile);
}

/// Where `pane` says Linear's links come from.
fn source(pane: &Entity<IssuesPane>, cx: &VisualTestContext) -> Option<LinkSource> {
    pane.read_with(cx, |pane, cx| {
        Some(pane.links.read(cx).info()?.linear.source)
    })
}

#[gpui::test]
fn a_refused_change_is_said_and_outlives_what_the_feed_brings(cx: &mut TestAppContext) {
    let held = Arc::new(Mutex::new(from_file()));
    let refusal = json!({"code": "integrations", "problem": "issue_links_unreadable"});
    let fake = daemon(&held, Some(refusal));
    let (pane, window, _runtime) = on_issues(&fake, cx);
    let refused = |cx: &VisualTestContext| {
        pane.read_with(cx, |pane, cx| pane.links.read(cx).refused().cloned())
    };

    remove_last(window, "issue-links-remove-linear-0");
    landed(&fake, &pane, 1, window);
    let said = refused(window).expect("the refusal is said");

    announce(&fake, &held, offering(&["next"]));
    wait_until_window(window, |cx| source(&pane, cx) == Some(LinkSource::Picked));
    assert_eq!(refused(window), Some(said));
}

#[gpui::test]
fn the_selected_row_stays_in_view_and_enter_never_links_another_in_its_place(
    cx: &mut TestAppContext,
) {
    const EARLIER: [&str; 11] = [
        "a0", "a1", "a2", "a3", "a4", "a5", "a6", "a7", "a8", "a9", "pear",
    ];
    let held = Arc::new(Mutex::new(offering(&["pear"])));
    let fake = daemon(&held, None);
    let (pane, window, _runtime) = on_issues(&fake, cx);
    let show = |names: &[&str], window: &mut VisualTestContext| {
        announce(&fake, &held, offering(names));
        wait_until_window(window, |cx| {
            pane.read_with(cx, |pane, cx| {
                let info = pane.links.read(cx).info();
                info.is_some_and(|info| info.linear.choices.len() == names.len())
            })
        });
        draw(window);
    };
    open(&pane, window);
    draw(window);
    window.simulate_keystrokes("down");
    assert!(window.debug_bounds("issue-links-row-0").is_some());

    show(&EARLIER, window);
    assert!(
        window.debug_bounds("issue-links-row-10").is_some(),
        "the selected row is scrolled into view"
    );

    show(&EARLIER[..10], window);
    window.simulate_keystrokes("enter");
    window.run_until_parked();
    assert_eq!(sent(&fake), []);

    window.simulate_keystrokes("down enter");
    wait_closed(window);
    landed(&fake, &pane, 1, window);
    assert_eq!(sent(&fake), [added("a0", "a0")]);
}

/// Set where [`the_accessibility_tree_names_every_control`] runs its body: GPUI
/// reads the switch that has it build the tree once per process.
const IN_CHILD: &str = "GPUI_A11Y_ACTIVE";

/// Runs itself again in a process whose windows build their accessibility tree,
/// and there checks the tree of the pane and of the dialog.
#[test]
fn the_accessibility_tree_names_every_control() {
    if std::env::var_os(IN_CHILD).is_some() {
        let mut cx = TestAppContext::single();
        check_the_tree(&mut cx);
        cx.quit();
        return;
    }
    let test = std::thread::current();
    let test = test.name().expect("a test's thread has its name");
    let ran = std::process::Command::new(std::env::current_exe().expect("a test has a binary"))
        .args([test, "--exact", "--nocapture"])
        .env(IN_CHILD, "1")
        .output()
        .expect("the test runs again");
    assert!(
        ran.status.success(),
        "{}{}",
        String::from_utf8_lossy(&ran.stdout),
        String::from_utf8_lossy(&ran.stderr)
    );
}

/// Every node of `window`'s accessibility tree as last drawn, as JSON.
fn nodes(window: &mut VisualTestContext) -> Vec<Value> {
    draw(window);
    let tree = window.update(|window, _| window.debug_a11y_tree_json());
    let tree: Value = serde_json::from_str(&tree.expect("a tree was built")).expect("it is JSON");
    let mut nodes = Vec::new();
    let mut left = vec![tree];
    while let Some(node) = left.pop() {
        match &node {
            Value::Array(items) => left.extend(items.iter().cloned()),
            Value::Object(fields) => {
                left.extend(fields.values().filter(|field| !field.is_string()).cloned());
                nodes.push(node);
            }
            _ => {}
        }
    }
    nodes
}

/// The names of the nodes among `nodes` whose role is `role`, sorted.
fn names(nodes: &[Value], role: &str) -> Vec<String> {
    let mut names: Vec<String> = nodes
        .iter()
        .filter(|node| node["role"] == role)
        .filter_map(|node| node["label"].as_str().map(str::to_owned))
        .collect();
    names.sort();
    names
}

/// Checks in `cx` that two links of one name are told apart by their
/// organization and that both sections' buttons have names of their own, then
/// the dialog's rows ([`check_the_rows`]).
fn check_the_tree(cx: &mut TestAppContext) {
    let twin = |id: &str, organization: &str| {
        link(LinkKind::Container, id, "WEB", "Website", organization)
    };
    let twins = [twin("one", "Acme"), twin("two", "Globex")];
    let part = |rows: &[LinkRow]| TrackerLinksInfo {
        this_clone: true,
        ..tracker(
            LinkSource::Picked,
            rows.to_vec(),
            twins.iter().map(choice).collect(),
            vec![account("Acme", Listed::Listed)],
        )
    };
    let info = IssueLinksInfo {
        file: RepoFile::Parsed,
        reach: LinkReach::ThisClone,
        linear: part(&twins[1..]),
        kaneo: part(&twins),
    };
    let fake = daemon(&Arc::new(Mutex::new(info)), None);
    let (pane, window, _runtime) = on_issues(&fake, cx);

    let buttons = names(&nodes(window), "Button");
    for expected in [
        words::add_to(LinkTracker::Linear).to_owned(),
        words::add_to(LinkTracker::Kaneo).to_owned(),
        words::use_file(LinkTracker::Linear).to_owned(),
        words::use_file(LinkTracker::Kaneo).to_owned(),
        words::share(LinkTracker::Linear),
        words::share(LinkTracker::Kaneo),
        words::remove(&twins[0], LinkTracker::Kaneo),
        words::remove(&twins[1], LinkTracker::Kaneo),
        words::remove(&twins[1], LinkTracker::Linear),
    ] {
        let named = buttons.iter().filter(|name| **name == expected).count();
        assert_eq!(named, 1, "{expected}: {buttons:?}");
    }

    open(&pane, window);
    window.simulate_keystrokes("down");
    check_the_rows(&nodes(window), &twins[0]);
}

/// Checks that the dialog's rows among `nodes` tell two choices of one name
/// apart by their organization, and say which is selected and which is linked.
/// `twin` is the one of Acme, and the one of Globex is both.
fn check_the_rows(nodes: &[Value], twin: &LinkRow) {
    assert_eq!(
        names(nodes, "ListBox"),
        [words::search(LinkTracker::Linear).get()]
    );
    let options = names(nodes, "ListBoxOption");
    assert_eq!(options.len(), 2);
    assert!(options.iter().any(|name| name.contains("Acme")));
    let globex = options.iter().find(|name| name.contains("Globex"));
    let globex = globex.expect("the other organization's is told apart");
    let unlinked = LinkRow {
        organizations: vec!["Globex".to_owned()],
        ..twin.clone()
    };
    assert_ne!(
        *globex,
        words::choice(&choice(&unlinked), LinkTracker::Linear),
        "it says that it is linked"
    );
    let selected: Vec<&str> = nodes
        .iter()
        .filter(|node| node["role"] == "ListBoxOption" && is_selected(node))
        .filter_map(|node| node["label"].as_str())
        .collect();
    assert_eq!(selected, [globex.as_str()]);
}

/// Whether `node` of an accessibility tree is selected.
fn is_selected(node: &Value) -> bool {
    node["selected"] == true
}
