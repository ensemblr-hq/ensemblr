use concierge_client::ProjectInfo;
use concierge_core::ProjectId;
use gpui::{AppContext as _, Entity, TestAppContext, VisualTestContext};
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
    }
}

/// What the fake daemon answers the screen's reads with, and a renamed
/// Project for a rename.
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
            "project": {"id": project_id().to_string(), "name": "Taxes", "folders": []}}}),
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
fn the_tab_keys_show_each_tab_and_the_project_opens_on_it_again(cx: &mut TestAppContext) {
    let fake = FakeDaemon::start(answer);
    let (view, app, cx, _runtime) = screen(&fake, cx);
    assert_eq!(view.read_with(cx, |view, _| view.tab()), ProjectTab::Tasks);

    cx.simulate_keystrokes("secondary-5");
    assert_eq!(
        view.read_with(cx, |view, _| view.tab()),
        ProjectTab::Instructions
    );
    cx.simulate_keystrokes("secondary-7");
    assert_eq!(
        view.read_with(cx, |view, _| view.tab()),
        ProjectTab::Connectors
    );
    cx.simulate_keystrokes("secondary-2");
    assert_eq!(
        view.read_with(cx, |view, _| view.tab()),
        ProjectTab::Outputs
    );

    assert_eq!(
        app.read_with(cx, |app, _| app.project_tab(project_id())),
        ProjectTab::Outputs
    );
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

    wait_until(cx, |_| !fake.requests("list_projects").is_empty());
    let detached = fake.requests("detach_project_folder");
    assert_eq!(detached[0]["project"], json!(project_id().to_string()));
    assert_eq!(detached[0]["path"], json!("/home/ada/Receipts"));
}
