use std::sync::mpsc;
use std::sync::{Mutex, PoisonError};
use std::time::Duration;

use concierge_client::ProjectInfo;
use concierge_core::ProjectId;
use gpui::{AppContext as _, Entity, Modifiers, TestAppContext, VisualTestContext};
use serde_json::{Value, json};
use tokio::runtime::Runtime;

use super::{ProjectView, bind_keys};
use crate::model::projects::screen::ProjectTab;
use crate::runtime::{self, Io};
use crate::state::app::{AppState, ListFeed};
use crate::state::fake_daemon::{FakeDaemon, refused, wait_until};
use crate::state::project::Read;

fn project_id() -> ProjectId {
    "0190f0e2-6c1e-7b1a-9f00-0000000001bb".parse().unwrap()
}

fn taxes(name: &str) -> ProjectInfo {
    ProjectInfo {
        id: project_id(),
        name: name.to_owned(),
        folders: vec!["/home/ada/Receipts".into()],
        read_only: Vec::new(),
        places: Vec::new(),
        conflicts: Vec::new(),
        account: concierge_core::AccountChoice::ThisMachineOnly,
        ensemblr_projects: Vec::new(),
    }
}

/// What the fake daemon answers `request` with: the screen's reads, and a
/// renamed Project for a rename.
fn answer(request: &Value) -> Value {
    match request["type"].as_str() {
        Some("project_outputs") => json!({"ok": {"type": "project_outputs", "outputs": [{
            "task": "0190f0e2-6c1e-7b1a-9f00-000000000001",
            "path": "/home/ada/Receipts/summary.pdf",
            "change": "created",
            "modified": 1_760_000_000_000_u64,
        }]}}),
        Some("preview_instructions") => json!({"ok": {"type": "instructions_preview",
            "preview": {"text": "Answer in German.", "truncated": false}}}),
        Some("project_memory") => json!({"ok": {"type": "memory", "memory": {
            "directory": "/home/ada/.claude/projects/p/memory",
            "files": [],
        }}}),
        Some("rename_project") => json!({"ok": {"type": "project",
            "project": serde_json::to_value(taxes(request["name"].as_str().unwrap_or_default())).unwrap()}}),
        Some("detach_project_folder") => json!({"ok": {"type": "project",
            "project": {"id": project_id().to_string(), "name": "Taxes", "folders": [], "read_only": [],
                "places": [], "conflicts": [], "account": "this-machine", "ensemblr_projects": []}}}),
        Some("list_projects") => json!({"ok": {"type": "projects", "projects": [taxes("Taxes")]}}),
        _ => refused("unsupported", "not in this test"),
    }
}

/// The screen of the Project "Taxes" in a window of its own, with the
/// screen's keys bound and the keyboard in it, connected to `fake`.
fn screen<'a>(
    fake: &FakeDaemon,
    cx: &'a mut TestAppContext,
) -> (
    Entity<ProjectView>,
    Entity<AppState>,
    &'a mut VisualTestContext,
    Runtime,
) {
    let runtime = runtime::start().unwrap();
    let client = fake.client(&runtime, cx);
    cx.update(|cx| {
        gpui_component::init(cx);
        bind_keys(cx);
    });
    let app = cx.new(|_| AppState::new(Io::new(runtime.handle().clone())));
    app.update(cx, |app, cx| {
        app.receive(
            ListFeed::Connected {
                client,
                tasks: Vec::new(),
            },
            cx,
        );
        app.projects_loaded(vec![taxes("Taxes")], cx);
    });
    let mut shown: Option<Entity<ProjectView>> = None;
    let (_root, cx) = cx.add_window_view(|window, cx| {
        let view = cx.new(|cx| ProjectView::new(app.clone(), project_id(), window, cx));
        view.update(cx, |view, cx| view.focus(window, cx));
        shown = Some(view.clone());
        gpui::base::Root::new(view, window, cx)
    });
    cx.update(|window, _| window.activate_window());
    cx.run_until_parked();
    (shown.unwrap(), app, cx, runtime)
}

#[gpui::test]
fn the_screen_reads_the_outputs_the_instructions_and_the_memory(cx: &mut TestAppContext) {
    let fake = FakeDaemon::start(answer);
    let (view, _app, cx, _runtime) = screen(&fake, cx);
    let model = view.read_with(cx, |view, _| view.model.clone());

    wait_until(cx, |cx| {
        model.read_with(cx, |model, _| {
            matches!(model.outputs(), Read::Loaded(_))
                && matches!(model.instructions(), Read::Loaded(_))
                && matches!(model.memory(), Read::Loaded(_))
        })
    });

    model.read_with(cx, |model, _| {
        let Read::Loaded(outputs) = model.outputs() else {
            unreachable!()
        };
        assert_eq!(outputs.len(), 1);
        let Read::Loaded(preview) = model.instructions() else {
            unreachable!()
        };
        assert_eq!(preview.text, "Answer in German.");
    });
    for kind in ["project_outputs", "preview_instructions", "project_memory"] {
        assert_eq!(
            fake.requests(kind)[0]["project"],
            json!(project_id().to_string())
        );
    }
}

#[gpui::test]
fn an_output_only_another_machine_has_says_where_it_is_and_opens_nothing(cx: &mut TestAppContext) {
    let fake = FakeDaemon::start(|request| match request["type"].as_str() {
        Some("project_outputs") => json!({"ok": {"type": "project_outputs", "outputs": [{
            "task": "0190f0e2-6c1e-7b1a-9f00-000000000001",
            "path": "/Users/bob/Receipts/summary.pdf",
            "change": "created",
            "elsewhere": "Studio",
        }]}}),
        _ => answer(request),
    });
    let (view, app, cx, _runtime) = screen(&fake, cx);
    let model = view.read_with(cx, |view, _| view.model.clone());
    wait_until(cx, |cx| {
        model.read_with(cx, |model, _| matches!(model.outputs(), Read::Loaded(_)))
    });
    view.update(cx, |view, cx| view.show_tab(ProjectTab::Outputs, cx));
    cx.run_until_parked();
    cx.update(|window, cx| {
        let _drawn = window.draw(cx);
    });

    let row = cx.debug_bounds("elsewhere-output").unwrap();
    cx.simulate_click(row.center(), Modifiers::none());
    cx.run_until_parked();

    assert_eq!(app.read_with(cx, |app, _| app.desktop_asked().to_vec()), []);
}

#[gpui::test]
fn the_tab_keys_show_each_tab_and_the_project_opens_on_it_again(cx: &mut TestAppContext) {
    let fake = FakeDaemon::start(answer);
    let (view, app, cx, _runtime) = screen(&fake, cx);
    assert_eq!(view.read_with(cx, ProjectView::tab), ProjectTab::Tasks);

    cx.simulate_keystrokes("secondary-5");
    assert_eq!(
        view.read_with(cx, ProjectView::tab),
        ProjectTab::Instructions
    );
    cx.simulate_keystrokes("secondary-7");
    assert_eq!(view.read_with(cx, ProjectView::tab), ProjectTab::Connectors);
    cx.simulate_keystrokes("secondary-2");
    assert_eq!(view.read_with(cx, ProjectView::tab), ProjectTab::Outputs);

    assert_eq!(
        app.read_with(cx, |app, _| app.project_tab(project_id())),
        ProjectTab::Outputs
    );
}

/// A daemon that lists the Ensemblr Connector with Ensemblr in `state`.
fn with_ensemblr(state: &Value) -> FakeDaemon {
    let report = json!({
        "connectors": [{
            "name": "ensemblr",
            "kind": "app_on_this_computer",
            "status": "failed",
            "tools": [],
            "default": "off",
            "inherited": "off",
            "effective": "off",
            "seen": 0,
        }],
        "named": [],
        "ensemblr": {"state": state},
    });
    FakeDaemon::start(move |request| match request["type"].as_str() {
        Some("connectors") => json!({"ok": {"type": "connectors", "report": report}}),
        _ => answer(request),
    })
}

#[gpui::test]
fn the_ensemblr_tab_isnt_there_while_ensemblr_was_never_run(cx: &mut TestAppContext) {
    let fake = with_ensemblr(&json!({"kind": "not_installed"}));
    let (view, app, cx, _runtime) = screen(&fake, cx);
    cx.run_until_parked();
    assert!(view.read_with(cx, ProjectView::ensemblr_hidden));

    // Its key does nothing.
    cx.simulate_keystrokes("secondary-8");
    assert_eq!(view.read_with(cx, ProjectView::tab), ProjectTab::Tasks);
    assert_eq!(
        app.read_with(cx, |app, _| app.project_tab(project_id())),
        ProjectTab::Tasks
    );
}

#[gpui::test]
fn a_chosen_ensemblr_tab_falls_back_to_tasks_while_it_is_hidden(cx: &mut TestAppContext) {
    // The tab the Project last opened on was the Ensemblr tab, and Ensemblr
    // is gone from this computer now.
    let fake = with_ensemblr(&json!({"kind": "not_installed"}));
    let runtime = runtime::start().unwrap();
    let client = fake.client(&runtime, cx);
    cx.update(gpui_component::init);
    let app = cx.new(|_| AppState::new(Io::new(runtime.handle().clone())));
    app.update(cx, |app, cx| {
        app.receive(
            ListFeed::Connected {
                client,
                tasks: Vec::new(),
            },
            cx,
        );
        app.projects_loaded(vec![taxes("Taxes")], cx);
        app.show_project_tab(project_id(), ProjectTab::Ensemblr);
    });
    let mut shown: Option<Entity<ProjectView>> = None;
    let (_root, cx) = cx.add_window_view(|window, cx| {
        let view = cx.new(|cx| ProjectView::new(app.clone(), project_id(), window, cx));
        shown = Some(view.clone());
        gpui::base::Root::new(view, window, cx)
    });
    cx.run_until_parked();
    let view = shown.unwrap();
    assert_eq!(view.read_with(cx, ProjectView::tab), ProjectTab::Tasks);
}

#[gpui::test]
fn the_ensemblr_tab_shows_once_ensemblr_was_run(cx: &mut TestAppContext) {
    let fake = with_ensemblr(&json!({"kind": "running"}));
    let (view, _app, cx, _runtime) = screen(&fake, cx);
    let links = view.read_with(cx, |view, _| view.ensemblr_links.clone());
    wait_until(cx, |cx| {
        links.read_with(cx, |links, cx| !links.is_hidden(cx))
    });

    cx.simulate_keystrokes("secondary-8");
    assert_eq!(view.read_with(cx, ProjectView::tab), ProjectTab::Ensemblr);
    cx.update(|window, cx| {
        let _drawn = window.draw(cx);
    });
    assert!(cx.debug_bounds("ensemblr-warning").is_none());
}

#[gpui::test]
fn a_name_typed_in_place_goes_out_and_a_blank_one_puts_the_name_back(cx: &mut TestAppContext) {
    let fake = FakeDaemon::start(answer);
    let (view, _app, cx, _runtime) = screen(&fake, cx);
    let name = view.read_with(cx, |view, _| view.name.clone());
    let rename = |typed: &'static str, cx: &mut VisualTestContext| {
        name.update_in(cx, |input, window, cx| input.set_value(typed, window, cx));
        view.update_in(cx, |view, window, cx| view.finish_renaming(window, cx));
        cx.run_until_parked();
    };

    rename("   ", cx);
    assert_eq!(
        name.read_with(cx, |input, _| input.value().to_string()),
        "Taxes"
    );
    rename("Taxes", cx);
    assert_eq!(fake.requests("rename_project"), Vec::<Value>::new());

    rename("Taxes 2026", cx);
    wait_until(cx, |_| !fake.requests("rename_project").is_empty());
    assert_eq!(
        fake.requests("rename_project")[0]["name"],
        json!("Taxes 2026")
    );
}

#[gpui::test]
fn detaching_a_folder_asks_the_daemon_with_its_path(cx: &mut TestAppContext) {
    let fake = FakeDaemon::start(answer);
    let (_view, app, cx, _runtime) = screen(&fake, cx);

    app.update(cx, |app, cx| {
        app.detach_project_folder(project_id(), "/home/ada/Receipts".into(), cx);
    });

    wait_until(cx, |_| !fake.requests("detach_project_folder").is_empty());
    let detached = fake.requests("detach_project_folder");
    assert_eq!(detached[0]["project"], json!(project_id().to_string()));
    assert_eq!(detached[0]["path"], json!("/home/ada/Receipts"));
}

#[gpui::test]
fn a_name_the_user_clicked_away_with_stays_in_the_box_until_the_list_holds_it(
    cx: &mut TestAppContext,
) {
    let (release, held) = mpsc::channel::<()>();
    let held = Mutex::new(held);
    let current = std::sync::Arc::new(Mutex::new("Taxes".to_owned()));
    let known = std::sync::Arc::clone(&current);
    let fake = FakeDaemon::start_concurrent(move |request| match request["type"].as_str() {
        Some("rename_project") => {
            let _waited = held
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .recv_timeout(Duration::from_secs(10));
            let name = request["name"].as_str().unwrap_or_default().to_owned();
            *known.lock().unwrap_or_else(PoisonError::into_inner) = name;
            answer(request)
        }
        Some("list_projects") => {
            let name = known.lock().unwrap_or_else(PoisonError::into_inner).clone();
            json!({"ok": {"type": "projects", "projects": [taxes(&name)]}})
        }
        _ => answer(request),
    });
    let (view, app, cx, _runtime) = screen(&fake, cx);
    let name = view.read_with(cx, |view, _| view.name.clone());
    let shown =
        |cx: &mut VisualTestContext| name.read_with(cx, |input, _| input.value().to_string());

    // What clicking away does: the box isn't focused, and finishes.
    name.update_in(cx, |input, window, cx| {
        input.set_value("Taxes 2026", window, cx);
    });
    view.update_in(cx, |view, window, cx| view.finish_renaming(window, cx));
    cx.run_until_parked();

    assert!(app.read_with(cx, |app, _| app.is_renaming_project(project_id())));
    assert_eq!(shown(cx), "Taxes 2026");

    release.send(()).unwrap();
    wait_until(cx, |cx| {
        app.read_with(cx, |app, _| !app.is_renaming_project(project_id()))
            && !fake.requests("list_projects").is_empty()
    });
    cx.run_until_parked();

    assert_eq!(shown(cx), "Taxes 2026");
    let listed = app.read_with(cx, |app, _| {
        app.projects()
            .get(project_id())
            .map(|info| info.name.clone())
    });
    assert_eq!(listed.as_deref(), Some("Taxes 2026"));
}

#[gpui::test]
fn escape_in_the_name_puts_the_projects_name_back_and_renames_nothing(cx: &mut TestAppContext) {
    let fake = FakeDaemon::start(answer);
    let (view, _app, cx, _runtime) = screen(&fake, cx);
    let name = view.read_with(cx, |view, _| view.name.clone());
    view.update_in(cx, |view, window, cx| view.start_renaming(window, cx));
    name.update_in(cx, |input, window, cx| {
        input.set_value("Something else", window, cx);
    });

    cx.simulate_keystrokes("escape");
    cx.run_until_parked();

    assert_eq!(
        name.read_with(cx, |input, _| input.value().to_string()),
        "Taxes"
    );
    assert_eq!(fake.requests("rename_project"), Vec::<Value>::new());
}

/// A daemon whose Memory holds the index and two notes, and drops the one
/// a `delete_memory_file` names, with its line in the index; with `refusal`
/// it refuses the deletion.
fn memory_daemon(refusal: Option<&'static str>) -> FakeDaemon {
    let kept = std::sync::Arc::new(Mutex::new(vec![
        "MEMORY.md",
        "feedback_tests.md",
        "user_prefers_german.md",
    ]));
    FakeDaemon::start(move |request| {
        let mut kept = kept.lock().unwrap_or_else(PoisonError::into_inner);
        let memory = |kept: &[&str]| {
            json!({"ok": {"type": "memory", "memory": {
                "directory": "/data/projects/p/memory",
                "files": kept.iter().map(|name| json!({
                    "path": format!("/data/projects/p/memory/{name}"),
                    "description": "What the agents learned.",
                })).collect::<Vec<_>>(),
            }}})
        };
        match request["type"].as_str() {
            Some("project_memory") => memory(&kept),
            Some("delete_memory_file") => {
                if let Some(message) = refusal {
                    return refused("invalid_request", message);
                }
                let name = request["name"].as_str().unwrap_or_default().to_owned();
                kept.retain(|kept| *kept != name);
                memory(&kept)
            }
            _ => answer(request),
        }
    })
}

/// The names of the files the screen's Memory lists.
fn memory_files(
    model: &Entity<crate::state::project::ProjectModel>,
    cx: &TestAppContext,
) -> Vec<String> {
    model.read_with(cx, |model, _| match model.memory() {
        Read::Loaded(memory) => memory
            .files
            .iter()
            .filter_map(|file| file.path.file_name())
            .map(|name| name.to_string_lossy().into_owned())
            .collect(),
        _ => Vec::new(),
    })
}

#[gpui::test]
fn deleting_a_memory_file_shows_the_list_the_daemon_answers_with(cx: &mut TestAppContext) {
    let fake = memory_daemon(None);
    let (view, _app, cx, _runtime) = screen(&fake, cx);
    let model = view.read_with(cx, |view, _| view.model.clone());
    wait_until(cx, |cx| {
        model.read_with(cx, |model, _| matches!(model.memory(), Read::Loaded(_)))
    });
    assert_eq!(memory_files(&model, cx).len(), 3);

    model.update(cx, |model, cx| {
        model.delete_memory_file("feedback_tests.md", cx);
        assert!(model.is_deleting_memory("feedback_tests.md"));
        // A second click while the first is on its way sends nothing.
        model.delete_memory_file("feedback_tests.md", cx);
    });
    wait_until(cx, |cx| {
        model.read_with(cx, |model, _| {
            !model.is_deleting_memory("feedback_tests.md")
        })
    });

    let sent = fake.requests("delete_memory_file");
    assert_eq!(sent.len(), 1);
    assert_eq!(sent[0]["name"], "feedback_tests.md");
    assert_eq!(sent[0]["project"], json!(project_id().to_string()));
    assert_eq!(
        memory_files(&model, cx),
        ["MEMORY.md", "user_prefers_german.md"]
    );
    model.read_with(cx, |model, _| assert_eq!(model.memory_refusal(), None));
}

#[gpui::test]
fn a_memory_file_the_daemon_wont_delete_stays_and_says_why(cx: &mut TestAppContext) {
    let fake = memory_daemon(Some("the file is in use"));
    let (view, _app, cx, _runtime) = screen(&fake, cx);
    let model = view.read_with(cx, |view, _| view.model.clone());
    wait_until(cx, |cx| {
        model.read_with(cx, |model, _| matches!(model.memory(), Read::Loaded(_)))
    });

    model.update(cx, |model, cx| {
        model.delete_memory_file("feedback_tests.md", cx);
    });
    wait_until(cx, |cx| {
        model.read_with(cx, |model, _| model.memory_refusal().is_some())
    });

    assert_eq!(memory_files(&model, cx).len(), 3);
    model.read_with(cx, |model, _| {
        assert_eq!(
            model.memory_refusal(),
            Some("Couldn't delete feedback_tests.md. Try again. (the file is in use)")
        );
    });

    // Reading the Memory again drops the old message.
    model.update(cx, crate::state::project::ProjectModel::refresh);
    model.read_with(cx, |model, _| assert_eq!(model.memory_refusal(), None));
}

#[gpui::test]
fn the_memory_tab_offers_delete_on_every_file_but_the_index(cx: &mut TestAppContext) {
    let fake = memory_daemon(None);
    let (view, _app, cx, _runtime) = screen(&fake, cx);
    let model = view.read_with(cx, |view, _| view.model.clone());
    wait_until(cx, |cx| {
        model.read_with(cx, |model, _| matches!(model.memory(), Read::Loaded(_)))
    });
    view.update(cx, |view, cx| view.show_tab(ProjectTab::Memory, cx));
    cx.run_until_parked();
    cx.update(|window, cx| {
        let _drawn = window.draw(cx);
    });

    assert!(cx.debug_bounds("delete-memory-feedback_tests.md").is_some());
    assert!(
        cx.debug_bounds("delete-memory-user_prefers_german.md")
            .is_some()
    );
    assert!(cx.debug_bounds("delete-memory-MEMORY.md").is_none());
}

/// A daemon that answers each request on a thread of its own. Its Memory
/// holds two notes; while `slow` is set, a read of it is answered once `hold`
/// returns, with the Memory as it was when the read arrived.
fn slow_memory_daemon(
    slow: std::sync::Arc<std::sync::atomic::AtomicBool>,
    hold: impl Fn() + Send + Sync + 'static,
) -> FakeDaemon {
    use std::sync::atomic::Ordering;
    let kept = std::sync::Arc::new(Mutex::new(vec![
        "feedback_tests.md",
        "user_prefers_german.md",
    ]));
    FakeDaemon::start_concurrent(move |request| {
        let memory = |kept: &[&str]| {
            json!({"ok": {"type": "memory", "memory": {
                "directory": "/data/projects/p/memory",
                "files": kept.iter().map(|name| json!({
                    "path": format!("/data/projects/p/memory/{name}"),
                })).collect::<Vec<_>>(),
            }}})
        };
        match request["type"].as_str() {
            Some("project_memory") => {
                let seen = memory(&kept.lock().unwrap_or_else(PoisonError::into_inner));
                if slow.load(Ordering::SeqCst) {
                    hold();
                }
                seen
            }
            Some("delete_memory_file") => {
                let name = request["name"].as_str().unwrap_or_default().to_owned();
                let mut kept = kept.lock().unwrap_or_else(PoisonError::into_inner);
                kept.retain(|kept| *kept != name);
                memory(&kept)
            }
            _ => answer(request),
        }
    })
}

/// The read is held while the delete goes out and lands, then answers with
/// the list from before it.
#[gpui::test]
fn a_memory_read_on_its_way_cant_bring_a_deleted_file_back(cx: &mut TestAppContext) {
    let slow = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
    let (release, hold) = crate::state::fake_daemon::gate();
    let fake = slow_memory_daemon(std::sync::Arc::clone(&slow), hold);
    let (view, _app, cx, _runtime) = screen(&fake, cx);
    let model = view.read_with(cx, |view, _| view.model.clone());
    wait_until(cx, |cx| {
        model.read_with(cx, |model, _| matches!(model.memory(), Read::Loaded(_)))
    });
    assert_eq!(memory_files(&model, cx).len(), 2);

    slow.store(true, std::sync::atomic::Ordering::SeqCst);
    model.update(cx, crate::state::project::ProjectModel::refresh);
    wait_until(cx, |_| fake.requests("project_memory").len() == 2);
    model.update(cx, |model, cx| {
        model.delete_memory_file("feedback_tests.md", cx);
    });
    wait_until(cx, |cx| {
        model.read_with(cx, |model, _| {
            !model.is_deleting_memory("feedback_tests.md")
        })
    });
    assert_eq!(memory_files(&model, cx), ["user_prefers_german.md"]);

    drop(release);
    std::thread::sleep(Duration::from_millis(300));
    cx.run_until_parked();

    assert_eq!(memory_files(&model, cx), ["user_prefers_german.md"]);
}
