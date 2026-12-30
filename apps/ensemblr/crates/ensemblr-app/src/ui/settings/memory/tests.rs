//! Memory's list and dialogs against a fake daemon: what each sends, and that
//! a refusal stays in the dialog.

use ensemblr_client::{MemoryInfo, MemoryList};
use ensemblr_core::memory::{MemoryKind, MemoryPlace, SavedBy};
use gpui::{AppContext as _, Entity, TestAppContext, VisualTestContext};
use gpui_component::WindowExt;
use serde_json::{Value, json};

use super::dialogs;
use crate::model::memory::Destination;
use crate::runtime::{self, Io};
use crate::state::app::AppState;
use crate::state::fake_daemon::{
    FakeDaemon, done, subscribed, wait_closed, wait_until, wait_until_window,
};
use crate::state::memory::{MemoryModel, Scope};

/// The id of the memory the fake daemon holds.
const HELD: &str = "0190a000-0000-7000-8000-000000000001";

/// The id it answers a save with.
const SAVED: &str = "0190a000-0000-7000-8000-000000000002";

/// The list: one memory for all repositories.
fn list() -> Value {
    json!({"groups": [{
        "place": MemoryPlace::All,
        "projects": [],
        "rows": [info()],
    }]})
}

/// The memory held, as the list shows it.
fn info() -> MemoryInfo {
    MemoryInfo {
        id: HELD.parse().expect("an id"),
        name: "test-scope".to_owned(),
        kind: MemoryKind::Feedback,
        description: "Run only the changed crate's tests".to_owned(),
        by: SavedBy::Imported,
    }
}

/// The places a memory can go: all repositories and one repository.
fn places() -> Vec<Destination> {
    vec![
        Destination {
            place: MemoryPlace::All,
            label: "All repositories".to_owned(),
        },
        Destination {
            place: MemoryPlace::Repository {
                origin: "example.com/acme/shop".to_owned(),
            },
            label: "shop".to_owned(),
        },
    ]
}

/// A daemon holding [`list`], which takes every change, or refuses it with
/// `refusal`.
fn daemon(refusal: Option<Value>) -> FakeDaemon {
    FakeDaemon::start(move |request| {
        let answer = |body: Value| json!({"ok": body});
        match (request["type"].as_str(), request["op"].as_str()) {
            (Some("subscribe_workspaces"), _) => subscribed(&json!([]), &json!([])),
            (Some("memory"), Some("subscribe")) => {
                answer(json!({"type": "memory", "answer": "subscribed", "list": list()}))
            }
            (Some("memory"), Some("read")) => answer(json!({
                "type": "memory", "answer": "memory", "memory": {
                    "id": HELD, "place": MemoryPlace::All, "by": SavedBy::Imported,
                    "draft": {
                        "name": "test-scope", "kind": MemoryKind::Feedback,
                        "description": "Run only the changed crate's tests",
                        "text": "Never the whole suite.",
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

/// The model over `fake`, its list read, in a window whose root shows dialogs.
fn opened<'a>(
    fake: &FakeDaemon,
    cx: &'a mut TestAppContext,
) -> (
    Entity<MemoryModel>,
    &'a mut VisualTestContext,
    tokio::runtime::Runtime,
) {
    FakeDaemon::allow(cx);
    let runtime = runtime::start().expect("the runtime starts");
    let io = Io::new(runtime.handle().clone());
    let app =
        cx.new(|cx| AppState::connect(&io, crate::state::app::tests::places(fake.socket()), cx));
    wait_until(cx, |cx| app.read_with(cx, |app, _| app.client().is_some()));
    cx.update(gpui_component::init);
    cx.update(ensemblr_ui::theme::init);
    let memory = cx.new(|cx| MemoryModel::new(app, Scope::Environment(None), cx));
    let (_, window) = cx.add_window_view(|window, cx| {
        let empty = cx.new(|_| gpui::Empty);
        gpui::base::Root::new(empty, window, cx)
    });
    wait_until_window(window, |cx| {
        memory.read_with(cx, |memory, _| memory.list().is_some())
    });
    (memory, window, runtime)
}

/// Presses the open dialog's button.
fn press(window: &mut VisualTestContext) {
    window.run_until_parked();
    window.update(ensemblr_ui::dialog::submit);
}

#[gpui::test]
fn the_list_is_the_daemons_and_a_delete_sends_the_id(cx: &mut TestAppContext) {
    let fake = daemon(None);
    let (memory, window, _runtime) = opened(&fake, cx);
    let shown: Option<MemoryList> = memory.read_with(window, |memory, _| memory.list().cloned());
    assert_eq!(shown, Some(serde_json::from_value(list()).expect("a list")));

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
fn an_edit_saves_over_the_memory_in_its_place(cx: &mut TestAppContext) {
    let fake = daemon(None);
    let (memory, window, _runtime) = opened(&fake, cx);

    window.update(|window, cx| {
        dialogs::edit(&memory, &info(), MemoryPlace::All, &places(), window, cx);
    });
    wait_until_window(window, |_| {
        fake.requests("memory")
            .iter()
            .any(|request| request["op"] == "read")
    });
    window.run_until_parked();
    press(window);

    wait_closed(window);
    let saved = sent(&fake);
    assert_eq!(saved.len(), 1);
    assert_eq!(saved[0]["op"], "save");
    assert_eq!(saved[0]["replaces"], HELD);
    assert_eq!(saved[0]["draft"]["text"], "Never the whole suite.");
}

#[gpui::test]
fn add_saves_what_was_typed_for_all_repositories(cx: &mut TestAppContext) {
    let fake = daemon(None);
    let (memory, window, _runtime) = opened(&fake, cx);

    let editor = window.update(|window, cx| dialogs::add(&memory, window, cx));
    press(window);
    window.run_until_parked();
    assert_eq!(sent(&fake), [] as [Value; 0], "nothing is filled in yet");
    window.update(|window, cx| {
        editor.update(cx, |editor, cx| {
            editor.type_in("releases", "Where releases are cut", "Main.", window, cx);
        });
    });
    press(window);

    wait_closed(window);
    let saved = sent(&fake);
    assert_eq!(saved[0]["op"], "save");
    assert_eq!(saved[0]["place"], json!(MemoryPlace::All));
    assert_eq!(saved[0]["replaces"], Value::Null);
    assert_eq!(saved[0]["draft"]["description"], "Where releases are cut");
}

#[gpui::test]
fn a_group_moves_the_ids_it_shows_once_a_place_is_chosen(cx: &mut TestAppContext) {
    let fake = daemon(None);
    let (memory, window, _runtime) = opened(&fake, cx);

    let mover = window.update(|window, cx| dialogs::move_to(&memory, vec![info().id], window, cx));
    press(window);
    window.run_until_parked();
    assert_eq!(sent(&fake), [] as [Value; 0], "no place is chosen yet");
    window.update(|_, cx| mover.update(cx, |mover, cx| mover.choose(MemoryPlace::All, cx)));
    press(window);

    wait_closed(window);
    assert_eq!(
        sent(&fake),
        [json!({"type": "memory", "op": "move", "ids": [HELD], "to": MemoryPlace::All})]
    );
}

#[gpui::test]
fn a_refused_delete_stays_in_its_dialog(cx: &mut TestAppContext) {
    let fake = daemon(Some(json!({"code": "memory", "refusal": "gone"})));
    let (memory, window, _runtime) = opened(&fake, cx);

    window.update(|window, cx| {
        dialogs::delete(&memory, &info(), window, cx);
    });
    press(window);
    wait_until_window(window, |_| !sent(&fake).is_empty());
    window.run_until_parked();

    assert!(window.update(WindowExt::has_active_dialog));
}
