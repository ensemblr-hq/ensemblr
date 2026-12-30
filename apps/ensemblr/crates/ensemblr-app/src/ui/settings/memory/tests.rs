//! Memory's pages and dialogs against fake daemons: which daemon a page asks,
//! what each dialog sends, and that a refusal stays where it was asked.

use std::cell::Cell;
use std::collections::BTreeMap;
use std::rc::Rc;

use ensemblr_client::{Client, FleetView, ListenSetting, MemoryInfo, ProjectInfo, WorkspacesEvent};
use ensemblr_core::fleet::{FleetList, FleetMember, MachineKey};
use ensemblr_core::memory::{MemoryKind, MemoryPlace, SavedBy};
use ensemblr_core::{EnvironmentId, ProjectId};
use ensemblr_ui::probe;
use gpui::{AppContext as _, Context, Entity, TestAppContext, VisualTestContext};
use gpui_component::WindowExt;
use serde_json::{Value, json};

use super::MemoryPane;
use super::dialogs;
use super::unsorted::Unsorted;
use crate::model::workspaces::testing::{project, project_id};
use crate::runtime::{self, Io};
use crate::state::app::AppState;
use crate::state::fake_daemon::{FakeDaemon, done, subscribed, wait_closed, wait_until_window};
use crate::state::memory::{MemoryModel, Scope};

/// The id of the memory each fake daemon holds.
const HELD: &str = "0190a000-0000-7000-8000-000000000001";

/// The id it answers a save with.
const SAVED: &str = "0190a000-0000-7000-8000-000000000002";

/// The stored text, with whitespace an edit of another field keeps.
const TEXT: &str = "Never the whole suite.\n";

/// The `n`th Environment's id: This Machine is 1, Studio 2.
fn env(n: u128) -> EnvironmentId {
    EnvironmentId::from_uuid(uuid::Uuid::from_u128(n))
}

/// The memory held, as the list shows it.
fn info() -> MemoryInfo {
    MemoryInfo {
        id: HELD.parse().expect("an id"),
        name: "test-scope".to_owned(),
        kind: MemoryKind::Project,
        description: "Run only the changed crate's tests".to_owned(),
        by: SavedBy::Imported,
    }
}

/// The repository both Environments have a clone of.
fn shared_repository() -> MemoryPlace {
    MemoryPlace::Repository {
        origin: "github.com/o/r".to_owned(),
    }
}

/// An Unfiled folder.
fn folder() -> MemoryPlace {
    MemoryPlace::Unfiled {
        folder: "-Users-robin-code-old-shop".to_owned(),
    }
}

/// A daemon holding [`info`] in `place`, which takes every change, or refuses
/// it with `refusal`.
fn daemon(place: MemoryPlace, refusal: Option<Value>) -> FakeDaemon {
    daemon_holding(TEXT, place, refusal)
}

/// [`daemon`], the held memory's text being `text`.
fn daemon_holding(text: &str, place: MemoryPlace, refusal: Option<Value>) -> FakeDaemon {
    let text = text.to_owned();
    FakeDaemon::start(move |request| {
        let answer = |body: Value| json!({"ok": body});
        match (request["type"].as_str(), request["op"].as_str()) {
            (Some("subscribe_workspaces"), _) => subscribed(&json!([]), &json!([])),
            (Some("memory"), Some("subscribe")) => answer(json!({
                "type": "memory", "answer": "subscribed",
                "list": {"on": true, "groups": [{"place": place, "rows": [info()]}]},
            })),
            (Some("memory"), Some("read")) => answer(json!({
                "type": "memory", "answer": "memory", "memory": {
                    "id": HELD, "place": place, "by": SavedBy::Imported,
                    "draft": {
                        "name": "test-scope", "kind": MemoryKind::Project,
                        "description": "Run only the changed crate's tests",
                        "text": text,
                    },
                },
            })),
            (Some("memory"), Some(op)) => refusal.clone().map_or_else(
                || match op {
                    "save" => answer(json!({"type": "memory", "answer": "saved", "id": SAVED})),
                    _ => answer(json!({"type": "memory", "answer": "done"})),
                },
                |refusal| json!({"err": refusal}),
            ),
            _ => done(),
        }
    })
}

/// The memory changes `fake` was sent, in order.
fn sent(fake: &FakeDaemon) -> Vec<Value> {
    fake.requests("memory")
        .into_iter()
        .filter(|request| !matches!(request["op"].as_str(), Some("subscribe" | "read")))
        .collect()
}

/// A Fleet of This Machine and Studio.
fn fleet() -> FleetView {
    let member = |n: u8| FleetMember {
        key: MachineKey([n; 32]),
        environment: env(u128::from(n)),
        name: format!("machine-{n}"),
        added_by: MachineKey([1; 32]),
        revision: 1,
        addresses: Vec::new(),
        hostnames: Vec::new(),
        port: 7733,
    };
    FleetView {
        me: Some(member(1)),
        list: FleetList {
            members: BTreeMap::from([1, 2].map(|n| (member(n).key, member(n)))),
            ..FleetList::default()
        },
        listening: Vec::new(),
        setting: ListenSetting::default(),
        listen_problem: None,
    }
}

/// The page of `scope` over This Machine, served by `here`, and Studio, served
/// by `there` while it can be reached, after `change`; in a window whose root
/// shows dialogs, once the page has its list or says why not.
fn opened<'a>(
    scope: Scope,
    here: &FakeDaemon,
    there: Option<&FakeDaemon>,
    change: impl FnOnce(&mut AppState, &mut Context<'_, AppState>),
    cx: &'a mut TestAppContext,
) -> (
    Entity<MemoryModel>,
    &'a mut VisualTestContext,
    tokio::runtime::Runtime,
) {
    FakeDaemon::allow(cx);
    let runtime = runtime::start().expect("the runtime starts");
    let io = Io::new(runtime.handle().clone());
    let client = |fake: &FakeDaemon| {
        runtime
            .block_on(Client::connect(fake.socket(), "memory tests"))
            .expect("the fake answers")
    };
    let mut state = AppState::two_environments()
        .with_io(&io)
        .with_environment_client(env(1), client(here));
    if let Some(there) = there {
        state = state.with_environment_client(env(2), client(there));
    }
    cx.update(gpui_component::init);
    cx.update(ensemblr_ui::theme::init);
    let app = cx.new(|_| state);
    app.update(cx, change);
    let memory = cx.new(|cx| MemoryModel::new(app, scope, cx));
    let (_, window) = cx.add_window_view(|window, cx| {
        let empty = cx.new(|_| gpui::Empty);
        gpui::base::Root::new(empty, window, cx)
    });
    wait_until_window(window, |cx| {
        memory.read_with(cx, |memory, _| {
            memory.list().is_some() || memory.failure().is_some()
        })
    });
    (memory, window, runtime)
}

/// [`opened`] on You, over `fake` alone.
fn you<'a>(
    fake: &FakeDaemon,
    cx: &'a mut TestAppContext,
) -> (
    Entity<MemoryModel>,
    &'a mut VisualTestContext,
    tokio::runtime::Runtime,
) {
    opened(Scope::You, fake, None, |_, _| {}, cx)
}

/// Presses the open dialog's button.
fn press(window: &mut VisualTestContext) {
    window.run_until_parked();
    window.update(ensemblr_ui::dialog::submit);
}

/// Opens the memory held in `place` and waits until it is read.
fn edit(
    memory: &Entity<MemoryModel>,
    place: MemoryPlace,
    window: &mut VisualTestContext,
) -> Entity<dialogs::Editor> {
    let editor = window
        .update(|window, cx| dialogs::edit(memory, &info(), place, window, cx))
        .expect("the page has a daemon");
    wait_until_window(window, |cx| {
        editor.read_with(cx, |editor, _| editor.has_read())
    });
    editor
}

/// Types `summary` and `details` into `editor`, picking `place` when given.
fn type_in(
    editor: &Entity<dialogs::Editor>,
    summary: &str,
    details: &str,
    place: Option<MemoryPlace>,
    window: &mut VisualTestContext,
) {
    window.update(|window, cx| {
        editor.update(cx, |editor, cx| {
            editor.type_in(summary, details, place, window, cx);
        });
    });
}

#[gpui::test]
fn a_delete_sends_the_id(cx: &mut TestAppContext) {
    let fake = daemon(MemoryPlace::All, None);
    let (memory, window, _runtime) = you(&fake, cx);

    window.update(|window, cx| {
        dialogs::delete(&memory, &info(), window, cx);
    });
    press(window);

    wait_closed(window);
    assert_eq!(
        sent(&fake),
        [json!({"type": "memory", "op": "delete", "id": HELD})]
    );
}

#[gpui::test]
fn an_edit_that_changes_nothing_sends_nothing(cx: &mut TestAppContext) {
    let fake = daemon(MemoryPlace::All, None);
    let (memory, window, _runtime) = you(&fake, cx);

    edit(&memory, MemoryPlace::All, window);
    press(window);

    wait_closed(window);
    assert_eq!(sent(&fake), [] as [Value; 0]);
}

#[gpui::test]
fn an_unsorted_memory_is_corrected_in_place_and_moves_by_itself(cx: &mut TestAppContext) {
    let fake = daemon(folder(), None);
    let (memory, window, _runtime) = you(&fake, cx);

    let editor = edit(&memory, folder(), window);
    type_in(&editor, "Images live elsewhere", TEXT, None, window);
    press(window);
    wait_closed(window);
    let corrected = sent(&fake);
    assert_eq!(corrected.len(), 1);
    assert_eq!(corrected[0]["replaces"], HELD);
    assert_eq!(corrected[0]["place"], json!(folder()));
    assert_eq!(
        corrected[0]["draft"]["description"],
        "Images live elsewhere"
    );
    assert_eq!(
        corrected[0]["draft"]["text"], TEXT,
        "untouched details stay"
    );

    let editor = edit(&memory, folder(), window);
    let summary = info().description;
    type_in(&editor, &summary, TEXT, Some(MemoryPlace::All), window);
    press(window);
    wait_closed(window);
    let moved = sent(&fake);
    assert_eq!(moved.len(), 2, "one request moves it");
    assert_eq!(moved[1]["op"], "save");
    assert_eq!(moved[1]["place"], json!(MemoryPlace::All));
    assert_eq!(moved[1]["draft"]["name"], "test-scope");
    assert_eq!(moved[1]["draft"]["kind"], json!(MemoryKind::Project));
}

#[gpui::test]
fn closing_the_dialog_while_it_saves_loses_nothing(cx: &mut TestAppContext) {
    let fake = daemon(MemoryPlace::All, None);
    let (memory, window, _runtime) = you(&fake, cx);

    let editor = edit(&memory, MemoryPlace::All, window);
    type_in(
        &editor,
        "Changed",
        "All of it.",
        Some(shared_repository()),
        window,
    );
    press(window);
    window.update(ensemblr_ui::dialog::dismiss);
    wait_closed(window);
    wait_until_window(window, |_| !sent(&fake).is_empty());

    let saved = sent(&fake);
    assert_eq!(saved.len(), 1);
    assert_eq!(saved[0]["place"], json!(shared_repository()));
    assert_eq!(saved[0]["draft"]["text"], "All of it.");
}

#[gpui::test]
fn an_add_without_details_says_its_summary(cx: &mut TestAppContext) {
    let fake = daemon(MemoryPlace::All, None);
    let (memory, window, _runtime) = you(&fake, cx);

    let editor = window
        .update(|window, cx| dialogs::add(&memory, window, cx))
        .expect("the page has a place");
    press(window);
    window.run_until_parked();
    assert_eq!(sent(&fake), [] as [Value; 0], "nothing is filled in yet");
    type_in(&editor, " Releases are cut from main ", "", None, window);
    press(window);

    wait_closed(window);
    let saved = sent(&fake);
    assert_eq!(saved[0]["place"], json!(MemoryPlace::All));
    assert_eq!(saved[0]["replaces"], Value::Null);
    assert_eq!(
        saved[0]["draft"],
        json!({
            "name": "Releases are cut from main",
            "kind": MemoryKind::Feedback,
            "description": "Releases are cut from main",
            "text": "Releases are cut from main",
        })
    );
}

#[gpui::test]
fn a_memory_of_its_summary_alone_reopens_without_details_and_is_corrected_whole(
    cx: &mut TestAppContext,
) {
    let fake = daemon_holding(&info().description, MemoryPlace::All, None);
    let (memory, window, _runtime) = you(&fake, cx);

    let editor = edit(&memory, MemoryPlace::All, window);
    assert_eq!(editor.read_with(window, dialogs::Editor::details), "");
    window.update(|window, cx| {
        editor.update(cx, |editor, cx| {
            editor.type_in("Run the whole suite", "", None, window, cx);
        });
    });
    press(window);

    wait_closed(window);
    let saved = sent(&fake);
    assert_eq!(saved[0]["draft"]["description"], "Run the whole suite");
    assert_eq!(saved[0]["draft"]["text"], "Run the whole suite");
}

#[gpui::test]
fn a_repositorys_first_origin_moves_the_open_page_to_it(cx: &mut TestAppContext) {
    let here = daemon(shared_repository(), None);
    let (memory, window, _runtime) = opened(repository_page(102), &here, None, |_, _| {}, cx);
    let app = memory.read_with(window, |memory, _| memory.app().clone());
    let notified = Rc::new(Cell::new(false));
    let seen = notified.clone();
    let _watching = window.update(|_, cx| cx.observe(&memory, move |_, _| seen.set(true)));

    app.update(window, |app, cx| {
        let cloned = ProjectInfo {
            origin: Some("github.com/o/r".to_owned()),
            ..project(102, "only there")
        };
        app.hear_from(env(2), WorkspacesEvent::ProjectChanged(cloned), cx);
    });
    window.run_until_parked();

    assert!(notified.get(), "the page is drawn again");
    let place = memory.read_with(window, |memory, cx| memory.home(cx).map(|(_, place)| place));
    assert_eq!(place, Some(shared_repository()));
}

#[gpui::test]
fn a_group_moves_the_ids_it_shows(cx: &mut TestAppContext) {
    let fake = daemon(folder(), None);
    let (memory, window, _runtime) = you(&fake, cx);

    let unsorted = window.update(|window, cx| cx.new(|cx| Unsorted::new(memory, window, cx)));
    window.update(|_, cx| {
        unsorted.update(cx, |unsorted, cx| {
            unsorted.move_to(folder(), vec![info().id], MemoryPlace::All, cx);
        });
    });
    wait_until_window(window, |_| !sent(&fake).is_empty());

    assert_eq!(
        sent(&fake),
        [json!({"type": "memory", "op": "move", "ids": [HELD], "to": MemoryPlace::All})]
    );
}

#[gpui::test]
fn a_refused_delete_stays_in_its_dialog(cx: &mut TestAppContext) {
    let fake = daemon(
        MemoryPlace::All,
        Some(json!({"code": "memory", "refusal": "gone"})),
    );
    let (memory, window, _runtime) = you(&fake, cx);

    let view = window
        .update(|window, cx| dialogs::delete(&memory, &info(), window, cx))
        .expect("the page has a daemon")
        .entity_id();
    press(window);
    wait_until_window(window, |_| {
        !sent(&fake).is_empty() && !ensemblr_ui::dialog::working(view)
    });
    window.run_until_parked();

    assert!(window.update(WindowExt::has_active_dialog));
}

/// Adds a memory on the page of `memory` and waits for the dialog to close.
fn add_one(memory: &Entity<MemoryModel>, window: &mut VisualTestContext) {
    let editor = window
        .update(|window, cx| dialogs::add(memory, window, cx))
        .expect("the page has a place");
    type_in(&editor, "A fact", "", None, window);
    press(window);
    wait_closed(window);
}

/// The Repository page of Project `n`.
fn repository_page(n: u128) -> Scope {
    let id: ProjectId = project_id(n);
    Scope::Project(Some(id))
}

#[gpui::test]
fn a_repository_of_a_sleeping_member_is_read_and_written_here(cx: &mut TestAppContext) {
    let here = daemon(shared_repository(), None);
    let asleep = |app: &mut AppState, cx: &mut Context<'_, AppState>| {
        app.set_fleet_for_test(fleet(), cx);
        app.lose_environment(env(2), cx);
    };
    let (memory, window, _runtime) = opened(repository_page(101), &here, None, asleep, cx);

    assert!(memory.read_with(window, |memory, _| memory.answers()));
    add_one(&memory, window);

    assert_eq!(sent(&here)[0]["place"], json!(shared_repository()));
}

#[gpui::test]
fn a_repository_outside_the_fleet_asks_the_daemon_that_holds_it(cx: &mut TestAppContext) {
    let here = daemon(shared_repository(), None);
    let there = daemon(shared_repository(), None);
    let (memory, window, _runtime) =
        opened(repository_page(101), &here, Some(&there), |_, _| {}, cx);

    add_one(&memory, window);

    assert_eq!(sent(&there)[0]["place"], json!(shared_repository()));
    assert_eq!(here.requests("memory"), [] as [Value; 0]);
}

#[gpui::test]
fn a_clone_without_origin_on_an_unreachable_machine_is_never_written_elsewhere(
    cx: &mut TestAppContext,
) {
    let here = daemon(shared_repository(), None);
    let member = |app: &mut AppState, cx: &mut Context<'_, AppState>| {
        app.set_fleet_for_test(fleet(), cx);
    };
    let (memory, window, _runtime) = opened(repository_page(102), &here, None, member, cx);

    assert!(memory.read_with(window, |memory, _| !memory.answers()));
    assert!(memory.read_with(window, |memory, _| memory.failure().is_some()));
    let editor = window.update(|window, cx| dialogs::add(&memory, window, cx));
    let editor = editor.expect("the place is known");
    type_in(&editor, "A fact", "", None, window);
    press(window);
    window.run_until_parked();

    assert!(window.update(WindowExt::has_active_dialog), "it says why");
    assert_eq!(here.requests("memory"), [] as [Value; 0]);
}

#[gpui::test]
fn a_refused_switch_says_why_and_can_be_pressed_again(cx: &mut TestAppContext) {
    let fake = daemon(
        MemoryPlace::All,
        Some(json!({"code": "memory", "refusal": "gone"})),
    );
    let (memory, window, _runtime) = you(&fake, cx);
    let app = memory.read_with(window, |memory, _| memory.app().clone());
    let slot = Rc::new(Cell::new(None));
    let made = slot.clone();
    let (_, window) = window.add_window_view(move |window, cx| {
        let pane = cx.new(|cx| MemoryPane::new(app, Scope::You, cx));
        made.set(Some(pane.clone()));
        gpui::base::Root::new(pane, window, cx)
    });
    let pane = slot.take().expect("the pane is made");
    wait_until_window(window, |cx| {
        pane.read_with(cx, |pane, cx| pane.memory.read(cx).answers())
    });
    for presses in 1..=2 {
        probe::clear();
        window.update(|window, _| window.refresh());
        window.run_until_parked();
        window.update(|window, cx| window.draw(cx).clear(cx));
        let switch = probe::bounds("shared-memory").expect("the switch is drawn");
        window.simulate_click(switch.center(), gpui::Modifiers::default());
        wait_until_window(window, |cx| {
            sent(&fake).len() == presses && !pane.read_with(cx, |pane, _| pane.turning)
        });
        assert!(pane.read_with(window, |pane, _| pane.unturned.is_some()));
    }
    assert_eq!(sent(&fake)[0]["on"], json!(false));
}
