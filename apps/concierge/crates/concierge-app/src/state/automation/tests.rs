use std::sync::{Arc, Mutex};

use concierge_client::{
    AutomationInfo, AutomationSpec, ConnectorScope, RunMachinesSpec, RunNow, TaskInfo,
    TaskListEvent, TaskStatus, TriggerSpec,
};
use concierge_core::{
    AccessLevel, ApprovalMode, AutomationId, ConnectorSetting, ProjectId, TaskId,
};
use gpui::{AppContext as _, Entity, TestAppContext};
use serde_json::json;
use tokio::runtime::Runtime;

use super::{AutomationModel, Pending, prompt_file, run_now_note};
use crate::model::automations::form::Field;
use crate::model::automations::tabs::{AutomationTab, Mark};
use crate::model::automations::{AutomationDraft, DraftError};
use crate::model::grants::HELD_BACK;
use crate::model::selection::Selection;
use crate::runtime::{self, Io};
use crate::state::app::{AppState, ListFeed, NOT_CONNECTED};
use crate::state::connectors::Target;
use crate::state::fake_daemon::{FakeDaemon, refused, wait_until};

fn app(cx: &mut TestAppContext) -> (Entity<AppState>, Runtime) {
    let runtime = runtime::start().unwrap();
    let io = Io::new(runtime.handle().clone());
    (cx.new(|_| AppState::new(io)), runtime)
}

pub(super) fn automation_id() -> AutomationId {
    "0190f0e2-6c1e-7b1a-9f00-000000000201".parse().unwrap()
}

fn task_id() -> TaskId {
    "0190f0e2-6c1e-7b1a-9f00-000000000007".parse().unwrap()
}

pub(super) fn receipts() -> AutomationInfo {
    AutomationInfo {
        id: automation_id(),
        slug: "receipts".to_owned(),
        spec: AutomationSpec {
            name: "Receipts".to_owned(),
            prompt: "Sort the new receipts".to_owned(),
            project: None,
            folders: vec!["/home/me/Receipts".into()],
            read_only: Vec::new(),
            access: AccessLevel::FolderAccess,
            grants: Vec::new(),
            approval_mode: ApprovalMode::Auto,
            trigger: TriggerSpec::Schedule {
                cron: "0 9 * * MON".to_owned(),
            },
            machines: None,
        },
        machine_names: Vec::new(),
        runs_here: true,
        enabled: true,
        armed: true,
        problem: None,
        next_run: Some(1),
        last_run: None,
        webhook: None,
        account: concierge_core::AccountChoice::ThisMachineOnly,
    }
}

fn run_task() -> TaskInfo {
    TaskInfo {
        id: task_id(),
        title: Some("Sort the new receipts".to_owned()),
        archived: false,
        pinned: None,
        project: None,
        folders: Vec::new(),
        read_only: Vec::new(),
        access: AccessLevel::FolderAccess,
        grants: Vec::new(),
        approval_mode: ApprovalMode::Auto,
        model: None,
        thinking_level: None,
        harness: concierge_core::Harness::ClaudeCode,
        harness_missing: false,
        can_change_harness: false,
        status: TaskStatus::Idle,
        created: 0,
        last_activity: 0,
        place: 0,
        places: Vec::new(),
        account: concierge_core::AccountChoice::ThisMachineOnly,
        can_change_account: false,
        ensemblr_projects: Vec::new(),
    }
}

#[gpui::test]
fn an_open_automation_fills_the_form_from_what_the_daemon_has(cx: &mut TestAppContext) {
    let (app, _runtime) = app(cx);
    app.update(cx, |app, cx| app.automations_loaded(vec![receipts()], cx));

    let editor = cx.new(|cx| AutomationModel::new(app.clone(), Some(automation_id()), cx));

    editor.read_with(cx, |editor, _| {
        assert_eq!(editor.draft(), &AutomationDraft::from_info(&receipts()));
        assert_eq!(editor.draft().to_spec(), Ok(receipts().spec));
        assert!(!editor.is_dirty());
    });
}

#[gpui::test]
fn saving_without_the_daemon_says_so_and_keeps_the_draft(cx: &mut TestAppContext) {
    let (app, _runtime) = app(cx);
    let editor = cx.new(|cx| AutomationModel::new(app.clone(), None, cx));
    editor.update(cx, |editor, cx| {
        editor.edit(
            |draft| {
                draft.name = "Receipts".to_owned();
                draft.prompt = "Sort the new receipts".to_owned();
                draft.schedule = "0 9 * * MON".to_owned();
            },
            cx,
        );
    });
    let written = editor.read_with(cx, |editor, _| editor.draft().clone());

    editor.update(cx, AutomationModel::save);
    cx.run_until_parked();

    editor.read_with(cx, |editor, _| {
        assert_eq!(editor.error(), Some(NOT_CONNECTED.get()));
        assert_eq!(editor.draft(), &written);
        assert_eq!(editor.pending(), None);
        assert_eq!(editor.id(), None);
        assert!(editor.is_dirty());
    });
    app.read_with(cx, |app, _| assert_eq!(app.selection(), None));
}

#[gpui::test]
fn a_draft_that_lacks_something_is_not_sent(cx: &mut TestAppContext) {
    let (app, _runtime) = app(cx);
    let editor = cx.new(|cx| AutomationModel::new(app.clone(), None, cx));

    editor.update(cx, AutomationModel::save);

    editor.read_with(cx, |editor, _| {
        assert_eq!(
            editor.error(),
            Some("Can't save yet. Check the Name, the Prompt and the Schedule.")
        );
        assert_eq!(editor.field_error(Field::Name), Some(DraftError::BlankName));
        assert_eq!(editor.pending(), None);
    });
}

#[gpui::test]
fn the_save_banner_follows_the_edits_after_a_refused_save(cx: &mut TestAppContext) {
    let (app, _runtime) = app(cx);
    let editor = cx.new(|cx| AutomationModel::new(app.clone(), None, cx));
    editor.update(cx, AutomationModel::save);

    // Fixing the Name and the Prompt leaves only the Schedule to name.
    editor.update(cx, |editor, cx| {
        editor.edit(
            |draft| {
                draft.name = "Receipts".to_owned();
                draft.prompt = "Sort them".to_owned();
                draft.schedule = "0 9 * *".to_owned();
            },
            cx,
        );
    });
    editor.read_with(cx, |editor, _| {
        assert_eq!(editor.error(), Some("Can't save yet. Check the Schedule."));
    });

    // Fixing the last one clears the banner.
    editor.update(cx, |editor, cx| {
        editor.edit(|draft| draft.schedule = "0 9 * * MON".to_owned(), cx);
    });
    editor.read_with(cx, |editor, _| assert_eq!(editor.error(), None));
}

#[gpui::test]
fn a_field_shows_its_error_once_it_is_left(cx: &mut TestAppContext) {
    let (app, _runtime) = app(cx);
    let editor = cx.new(|cx| AutomationModel::new(app.clone(), None, cx));

    editor.update(cx, |editor, cx| {
        editor.edit(|draft| draft.schedule = "0 9 * *".to_owned(), cx);
    });
    editor.read_with(cx, |editor, _| {
        assert_eq!(editor.field_error(Field::Schedule), None);
    });

    editor.update(cx, |editor, cx| editor.leave(Field::Schedule, cx));
    editor.read_with(cx, |editor, _| {
        assert!(matches!(
            editor.field_error(Field::Schedule),
            Some(DraftError::BadSchedule(_))
        ));
        assert_eq!(editor.field_error(Field::Name), None);
    });

    // Typing on fixes it at once.
    editor.update(cx, |editor, cx| {
        editor.edit(|draft| draft.schedule = "0 9 * * MON".to_owned(), cx);
    });
    editor.read_with(cx, |editor, _| {
        assert_eq!(editor.field_error(Field::Schedule), None);
    });
}

#[gpui::test]
fn running_now_and_deleting_wait_for_the_automation_to_be_saved(cx: &mut TestAppContext) {
    let (app, _runtime) = app(cx);
    let editor = cx.new(|cx| AutomationModel::new(app.clone(), None, cx));

    editor.update(cx, |editor, cx| {
        editor.run_now(cx);
        editor.rotate_secret(cx);
        editor.delete(cx);
    });

    editor.read_with(cx, |editor, _| {
        assert_eq!(editor.pending(), None);
        assert_eq!(editor.error(), None);
    });
}

#[gpui::test]
fn a_delete_the_daemon_cant_do_says_why_and_keeps_the_automation(cx: &mut TestAppContext) {
    let (app, _runtime) = app(cx);
    app.update(cx, |app, cx| app.automations_loaded(vec![receipts()], cx));
    let editor = cx.new(|cx| AutomationModel::new(app.clone(), Some(automation_id()), cx));

    // Confirmed, with no daemon to do it.
    editor.update(cx, AutomationModel::delete);
    cx.run_until_parked();
    editor.read_with(cx, |editor, _| {
        assert_eq!(editor.error(), Some(NOT_CONNECTED.get()));
        assert_eq!(editor.pending(), None);
    });
    app.read_with(cx, |app, _| {
        assert!(app.automations().get(automation_id()).is_some());
    });
}

#[gpui::test]
fn while_a_session_runs_the_editor_saves_runs_and_turns_on_nothing(cx: &mut TestAppContext) {
    let (app, _runtime) = app(cx);
    let off = AutomationInfo {
        enabled: false,
        ..receipts()
    };
    app.update(cx, |app, cx| {
        app.automations_loaded(vec![off], cx);
        app.set_computer_use_session(Some(task_id()), cx);
    });
    let editor = cx.new(|cx| AutomationModel::new(app.clone(), Some(automation_id()), cx));
    editor.update(cx, |editor, cx| {
        editor.edit(|draft| draft.prompt = "Sort them by month".to_owned(), cx);
    });
    editor.read_with(cx, |editor, cx| assert!(editor.held_back(cx)));

    for ask in [
        AutomationModel::save as fn(&mut AutomationModel, &mut gpui::Context<'_, AutomationModel>),
        AutomationModel::run_now,
        |editor, cx| editor.set_enabled(true, cx),
    ] {
        editor.update(cx, |editor, cx| {
            editor.error = None;
            ask(editor, cx);
        });
        cx.run_until_parked();

        // Without the guard the answer would be that no daemon is here.
        editor.read_with(cx, |editor, _| {
            assert_eq!(editor.error(), Some(HELD_BACK.get()));
            assert_eq!(editor.pending(), None);
        });
    }

    // Turning it off needs nothing the session could reach for: it goes
    // for the daemon, which isn't here.
    editor.update(cx, |editor, cx| editor.set_enabled(false, cx));
    cx.run_until_parked();
    editor.read_with(cx, |editor, _| {
        assert_ne!(editor.error(), Some(HELD_BACK.get()));
    });
}

#[gpui::test]
fn edits_typed_while_a_save_is_on_its_way_are_refused(cx: &mut TestAppContext) {
    let (app, _runtime) = app(cx);
    app.update(cx, |app, cx| app.automations_loaded(vec![receipts()], cx));
    let editor = cx.new(|cx| AutomationModel::new(app.clone(), Some(automation_id()), cx));

    editor.update(cx, |editor, cx| {
        editor.pending = Some(Pending::Saving);
        editor.edit(|draft| draft.name = "Typed too late".to_owned(), cx);
    });

    editor.read_with(cx, |editor, cx| {
        assert!(!editor.is_editable(cx));
        assert_eq!(editor.draft().name, "Receipts");
        assert!(!editor.has_unsaved_changes());
    });
}

#[gpui::test]
fn the_app_asks_before_opening_something_else_over_unsaved_edits(cx: &mut TestAppContext) {
    let (app, _runtime) = app(cx);
    app.update(cx, |app, cx| {
        app.receive(
            ListFeed::Event(TaskListEvent::Resubscribed(vec![run_task()])),
            cx,
        );
        app.automations_loaded(vec![receipts()], cx);
        app.select_automation(automation_id(), cx);
    });
    let editor = cx.new(|cx| AutomationModel::new(app.clone(), Some(automation_id()), cx));

    // Nothing typed yet: a Run opens at once.
    editor.update(cx, |editor, cx| editor.open_run(Some(task_id()), cx));
    app.read_with(cx, |app, _| assert_eq!(app.selected(), Some(task_id())));

    app.update(cx, |app, cx| app.select_automation(automation_id(), cx));
    editor.update(cx, |editor, cx| {
        editor.edit(|draft| draft.prompt = "Sort them by month".to_owned(), cx);
        editor.open_run(Some(task_id()), cx);
    });
    app.read_with(cx, |app, _| {
        assert!(app.is_asking_to_discard());
        assert_eq!(
            app.selection(),
            Some(Selection::Automation(automation_id()))
        );
    });

    // Saved edits are nothing to lose: the question goes away.
    editor.update(cx, |editor, cx| {
        editor.baseline = editor.draft.clone();
        editor.report_draft(cx);
    });
    app.read_with(cx, |app, _| assert!(!app.is_asking_to_discard()));
}

#[gpui::test]
fn a_change_the_daemon_reports_comes_into_every_field_the_user_left_alone(cx: &mut TestAppContext) {
    let (app, _runtime) = app(cx);
    app.update(cx, |app, cx| app.automations_loaded(vec![receipts()], cx));
    let editor = cx.new(|cx| AutomationModel::new(app.clone(), Some(automation_id()), cx));
    let renamed = |name: &str| {
        let mut changed = receipts();
        changed.spec.name = name.to_owned();
        changed
    };

    app.update(cx, |app, cx| {
        app.automations_loaded(vec![renamed("Receipts 2026")], cx);
    });
    editor.read_with(cx, |editor, _| {
        assert_eq!(editor.draft().name, "Receipts 2026");
        assert!(!editor.has_unsaved_changes());
    });

    editor.update(cx, |editor, cx| {
        editor.edit(|draft| draft.prompt = "Mine".to_owned(), cx);
    });
    app.update(cx, |app, cx| {
        app.automations_loaded(vec![renamed("Receipts 2027")], cx);
    });
    editor.read_with(cx, |editor, _| {
        assert_eq!(editor.draft().name, "Receipts 2027");
        assert_eq!(editor.draft().prompt, "Mine");
        assert!(editor.has_unsaved_changes());
    });

    editor.update(cx, |editor, cx| {
        editor.edit(|draft| draft.name = "My receipts".to_owned(), cx);
    });
    app.update(cx, |app, cx| {
        app.automations_loaded(vec![renamed("Receipts 2028")], cx);
    });
    editor.read_with(cx, |editor, _| {
        assert_eq!(editor.draft().name, "My receipts");
        assert_eq!(editor.draft().prompt, "Mine");
    });
}

#[gpui::test]
fn switching_the_automation_off_goes_out_at_once_and_spares_a_dirty_draft(cx: &mut TestAppContext) {
    // What the daemon has, which the switch changes.
    let known = Arc::new(Mutex::new(receipts()));
    let fake = FakeDaemon::start(move |request| {
        let mut known = known.lock().unwrap();
        match request["type"].as_str() {
            Some("list_automations") => {
                json!({"ok": {"type": "automations", "automations": [*known]}})
            }
            Some("set_automation_enabled") => {
                known.enabled = request["enabled"].as_bool().unwrap();
                known.armed = known.enabled;
                json!({"ok": {"type": "automation", "automation": *known}})
            }
            _ => refused("unsupported", "not in this test"),
        }
    });
    let runtime = runtime::start().unwrap();
    let client = fake.client(&runtime, cx);
    let app = cx.new(|_| AppState::new(Io::new(runtime.handle().clone())));
    app.update(cx, |app, cx| {
        app.receive(
            ListFeed::Connected {
                client,
                tasks: Vec::new(),
            },
            cx,
        );
    });
    wait_until(cx, |cx| {
        app.read_with(cx, |app, _| {
            app.automations().get(automation_id()).is_some()
        })
    });
    let editor = cx.new(|cx| AutomationModel::new(app.clone(), Some(automation_id()), cx));
    editor.update(cx, |editor, cx| {
        editor.edit(|draft| draft.prompt = "Mine".to_owned(), cx);
    });

    editor.update(cx, |editor, cx| editor.set_enabled(false, cx));
    // The switch shows what was asked while the daemon answers.
    editor.read_with(cx, |editor, cx| {
        assert_eq!(editor.shows_enabled(cx), Some(false));
    });
    wait_until(cx, |cx| {
        editor.read_with(cx, |editor, _| editor.pending().is_none())
    });

    assert_eq!(
        fake.requests("set_automation_enabled"),
        [json!({
            "type": "set_automation_enabled",
            "automation": automation_id().to_string(),
            "enabled": false,
        })]
    );
    assert_eq!(
        fake.requests("update_automation"),
        Vec::<serde_json::Value>::new()
    );
    app.read_with(cx, |app, _| {
        assert!(!app.automations().get(automation_id()).unwrap().enabled);
    });
    editor.read_with(cx, |editor, cx| {
        assert_eq!(editor.shows_enabled(cx), Some(false));
        assert_eq!(editor.error(), None);
        assert_eq!(editor.draft().prompt, "Mine");
        assert!(editor.has_unsaved_changes());
    });
}

#[gpui::test]
fn an_unsaved_automation_has_no_switch(cx: &mut TestAppContext) {
    let (app, _runtime) = app(cx);
    let editor = cx.new(|cx| AutomationModel::new(app.clone(), None, cx));

    editor.update(cx, |editor, cx| editor.set_enabled(false, cx));

    editor.read_with(cx, |editor, cx| {
        assert_eq!(editor.shows_enabled(cx), None);
        assert_eq!(editor.pending(), None);
    });
}

#[gpui::test]
fn a_run_whose_task_was_deleted_opens_nothing(cx: &mut TestAppContext) {
    let (app, _runtime) = app(cx);
    app.update(cx, |app, cx| {
        app.automations_loaded(vec![receipts()], cx);
        app.select_automation(automation_id(), cx);
    });
    let editor = cx.new(|cx| AutomationModel::new(app.clone(), Some(automation_id()), cx));

    editor.update(cx, |editor, cx| editor.open_run(None, cx));

    app.read_with(cx, |app, _| {
        assert_eq!(
            app.selection(),
            Some(Selection::Automation(automation_id()))
        );
        assert_eq!(app.selected(), None);
    });
}

#[gpui::test]
fn a_new_automation_is_created_with_its_connectors_in_one_request(cx: &mut TestAppContext) {
    let connectors = json!({
        "connectors": [{
            "name": "claude.ai Slack",
            "kind": "online_service",
            "status": "connected",
            "tools": [],
            "default": "allowed",
            "inherited": "allowed",
            "effective": "allowed",
            "seen": 1,
        }],
        "named": [],
    });
    let saved = serde_json::to_value(receipts()).unwrap();
    let fake = FakeDaemon::start(move |request| match request["type"].as_str() {
        Some("connectors") => json!({"ok": {"type": "connectors", "report": connectors}}),
        Some("create_automation") => json!({"ok": {"type": "automation", "automation": saved}}),
        Some("automation_runs") => json!({"ok": {"type": "runs", "runs": []}}),
        _ => refused("unsupported", "not in this test"),
    });
    let (app, runtime) = app(cx);
    let client = fake.client(&runtime, cx);
    app.update(cx, |app, cx| {
        app.receive(
            ListFeed::Connected {
                client,
                tasks: Vec::new(),
            },
            cx,
        );
    });
    let editor = cx.new(|cx| AutomationModel::new(app.clone(), None, cx));
    let list = editor.read_with(cx, |editor, _| editor.connectors().clone());
    wait_until(cx, |cx| {
        list.read_with(cx, |list, _| list.shown().is_some())
    });
    list.update(cx, |list, cx| {
        list.set(None, Some(ConnectorSetting::Off), cx);
        list.set(
            Some("claude.ai Slack".to_owned()),
            Some(ConnectorSetting::Allowed),
            cx,
        );
    });
    editor.update(cx, |editor, cx| {
        editor.edit(|draft| *draft = AutomationDraft::from_info(&receipts()), cx);
        editor.save(cx);
    });
    wait_until(cx, |cx| {
        editor.read_with(cx, |editor, _| editor.id().is_some())
    });

    let created = fake.requests("create_automation");
    assert_eq!(created.len(), 1);
    assert_eq!(
        created[0]["connectors"],
        json!([
            {"connector": "claude.ai Slack", "setting": "allowed"},
            {"connector": null, "setting": "off"},
        ])
    );
    assert_eq!(fake.requests("set_connectors").len(), 0);
    // The editor keeps its list, which now follows the saved Automation.
    editor.read_with(cx, |editor, _| assert_eq!(editor.connectors(), &list));
    list.read_with(cx, |list, _| {
        assert_eq!(
            list.target(),
            Target::Scope(ConnectorScope::Automation {
                automation: automation_id()
            })
        );
    });
}

#[gpui::test]
fn saving_a_new_automation_to_leave_it_opens_what_the_user_asked_for(cx: &mut TestAppContext) {
    let saved = serde_json::to_value(receipts()).unwrap();
    let fake = FakeDaemon::start(move |request| match request["type"].as_str() {
        Some("create_automation") => json!({"ok": {"type": "automation", "automation": saved}}),
        _ => refused("unsupported", "not in this test"),
    });
    let (app, runtime) = app(cx);
    let client = fake.client(&runtime, cx);
    app.update(cx, |app, cx| {
        app.receive(
            ListFeed::Connected {
                client,
                tasks: vec![run_task()],
            },
            cx,
        );
        app.start_new_automation(cx);
    });
    let editor = cx.new(|cx| AutomationModel::new(app.clone(), None, cx));
    editor.update(cx, |editor, cx| {
        editor.edit(|draft| *draft = AutomationDraft::from_info(&receipts()), cx);
    });
    app.update(cx, |app, cx| {
        app.select(Some(task_id()), cx);
        app.save_edits(cx);
    });
    wait_until(cx, |cx| {
        editor.read_with(cx, |editor, _| editor.id().is_some())
    });

    // The Task opens, not the Automation just saved.
    app.read_with(cx, |app, _| {
        assert_eq!(app.selected(), Some(task_id()));
        assert!(!app.is_asking_to_discard());
    });
}

#[gpui::test]
fn a_save_the_daemon_refuses_keeps_the_user_who_chose_it_to_leave(cx: &mut TestAppContext) {
    let fake = FakeDaemon::start(|_| refused("invalid_request", "No such Project."));
    let (app, runtime) = app(cx);
    let client = fake.client(&runtime, cx);
    app.update(cx, |app, cx| {
        app.receive(
            ListFeed::Connected {
                client,
                tasks: vec![run_task()],
            },
            cx,
        );
        app.start_new_automation(cx);
    });
    let editor = cx.new(|cx| AutomationModel::new(app.clone(), None, cx));
    editor.update(cx, |editor, cx| {
        editor.edit(|draft| *draft = AutomationDraft::from_info(&receipts()), cx);
    });
    app.update(cx, |app, cx| {
        app.select(Some(task_id()), cx);
        app.save_edits(cx);
    });
    wait_until(cx, |cx| {
        editor.read_with(cx, |editor, _| editor.error().is_some())
    });

    app.read_with(cx, |app, _| {
        assert!(!app.is_saving_to_switch());
        assert!(!app.is_asking_to_discard());
        assert_eq!(app.selection(), Some(Selection::NewAutomation(None)));
    });
    editor.read_with(cx, |editor, _| {
        assert_eq!(editor.id(), None);
        assert!(editor.has_unsaved_changes());
    });
}

#[gpui::test]
fn connectors_chosen_for_a_new_automation_are_unsaved_edits(cx: &mut TestAppContext) {
    let connectors = json!({
        "connectors": [{
            "name": "claude.ai Slack",
            "kind": "online_service",
            "status": "connected",
            "tools": [],
            "default": "allowed",
            "inherited": "allowed",
            "effective": "allowed",
            "seen": 1,
        }],
        "named": [],
    });
    let fake = FakeDaemon::start(move |request| match request["type"].as_str() {
        Some("connectors") => json!({"ok": {"type": "connectors", "report": connectors}}),
        _ => refused("unsupported", "not in this test"),
    });
    let (app, runtime) = app(cx);
    let client = fake.client(&runtime, cx);
    app.update(cx, |app, cx| {
        app.receive(
            ListFeed::Connected {
                client,
                tasks: vec![run_task()],
            },
            cx,
        );
        app.start_new_automation(cx);
    });
    let editor = cx.new(|cx| AutomationModel::new(app.clone(), None, cx));
    let list = editor.read_with(cx, |editor, _| editor.connectors().clone());
    wait_until(cx, |cx| {
        list.read_with(cx, |list, _| list.shown().is_some())
    });

    list.update(cx, |list, cx| {
        list.set(
            Some("claude.ai Slack".to_owned()),
            Some(ConnectorSetting::Off),
            cx,
        );
    });
    cx.run_until_parked();

    editor.read_with(cx, |editor, _| {
        assert!(editor.has_unsaved_changes());
        assert_eq!(editor.mark(AutomationTab::Connectors), Some(Mark::Unsaved));
    });
    app.update(cx, |app, cx| app.select(Some(task_id()), cx));
    app.read_with(cx, |app, _| assert!(app.is_asking_to_discard()));
}

#[gpui::test]
fn a_save_that_cant_go_keeps_the_user_who_chose_it_to_leave(cx: &mut TestAppContext) {
    let (app, _runtime) = app(cx);
    app.update(cx, |app, cx| {
        app.receive(
            ListFeed::Event(TaskListEvent::Resubscribed(vec![run_task()])),
            cx,
        );
        app.start_new_automation(cx);
    });
    let editor = cx.new(|cx| AutomationModel::new(app.clone(), None, cx));
    editor.update(cx, |editor, cx| {
        editor.edit(|draft| draft.name = "Receipts".to_owned(), cx);
    });
    app.update(cx, |app, cx| {
        app.select(Some(task_id()), cx);
        // It has no prompt, so Save refuses it before asking the daemon.
        app.save_edits(cx);
    });

    app.read_with(cx, |app, _| {
        assert!(!app.is_asking_to_discard());
        assert_eq!(app.selection(), Some(Selection::NewAutomation(None)));
    });
    editor.read_with(cx, |editor, _| {
        assert_eq!(editor.mark(AutomationTab::Prompt), Some(Mark::Invalid));
    });
}

#[gpui::test]
fn the_tabs_dots_follow_the_edits(cx: &mut TestAppContext) {
    let (app, _runtime) = app(cx);
    app.update(cx, |app, cx| app.automations_loaded(vec![receipts()], cx));
    let editor = cx.new(|cx| AutomationModel::new(app.clone(), Some(automation_id()), cx));
    let marks = |cx: &mut TestAppContext| {
        editor.read_with(cx, |editor, _| {
            AutomationTab::ALL.map(|tab| editor.mark(tab))
        })
    };
    assert_eq!(marks(cx), [None; 4]);

    editor.update(cx, |editor, cx| {
        editor.edit(|draft| draft.schedule = "0 9 * *".to_owned(), cx);
        editor.leave(Field::Schedule, cx);
    });

    assert_eq!(marks(cx), [None, Some(Mark::Invalid), None, None]);
    editor.read_with(cx, |editor, cx| assert!(editor.can_save(cx)));
}

#[gpui::test]
fn a_prompt_saved_in_the_users_editor_comes_into_the_draft(cx: &mut TestAppContext) {
    let directory = tempfile::tempdir().unwrap();
    let (app, _runtime) = app(cx);
    app.update(cx, |app, cx| {
        app.automations_loaded(vec![receipts()], cx);
        app.keep_prompts_in(Some(directory.path().join("prompts")));
    });
    let editor = cx.new(|cx| AutomationModel::new(app.clone(), Some(automation_id()), cx));
    let opened = Arc::new(Mutex::new(Vec::new()));

    editor.update(cx, |editor, cx| {
        let opened = Arc::clone(&opened);
        editor.write_prompt_file(
            move |path, _| opened.lock().unwrap().push(path.to_path_buf()),
            cx,
        );
    });
    cx.run_until_parked();

    let path = directory.path().join("prompts/receipts.md");
    assert_eq!(*opened.lock().unwrap(), vec![path.clone()]);
    assert_eq!(
        std::fs::read_to_string(&path).unwrap(),
        "Sort the new receipts\n"
    );
    editor.read_with(cx, |editor, _| {
        assert_eq!(editor.prompt_file(), Some(path.as_path()));
    });

    // Looking again before anything changed takes nothing in.
    cx.executor().advance_clock(prompt_file::POLL);
    cx.run_until_parked();
    editor.read_with(cx, |editor, _| assert!(!editor.has_unsaved_changes()));

    std::fs::write(&path, "# Step 1\n\nSort the new receipts by month\n").unwrap();
    // The first look sees the change, the next one sees it settled.
    cx.executor().advance_clock(prompt_file::POLL);
    cx.run_until_parked();
    editor.read_with(cx, |editor, _| assert!(!editor.has_unsaved_changes()));
    cx.executor().advance_clock(prompt_file::POLL);
    cx.run_until_parked();

    editor.read_with(cx, |editor, _| {
        assert_eq!(
            editor.draft().prompt,
            "# Step 1\n\nSort the new receipts by month"
        );
        assert!(editor.has_unsaved_changes());
        assert_eq!(editor.mark(AutomationTab::Prompt), Some(Mark::Unsaved));
    });
}

#[gpui::test]
fn a_prompt_saved_in_another_encoding_says_it_cant_be_read(cx: &mut TestAppContext) {
    let directory = tempfile::tempdir().unwrap();
    let (app, _runtime) = app(cx);
    app.update(cx, |app, cx| {
        app.automations_loaded(vec![receipts()], cx);
        app.keep_prompts_in(Some(directory.path().join("prompts")));
    });
    let editor = cx.new(|cx| AutomationModel::new(app.clone(), Some(automation_id()), cx));
    editor.update(cx, |editor, cx| editor.write_prompt_file(|_, _| {}, cx));
    cx.run_until_parked();

    let path = directory.path().join("prompts/receipts.md");
    std::fs::write(&path, b"Sort the caf\xe9 receipts\n").unwrap();
    for _ in 0..2 {
        cx.executor().advance_clock(prompt_file::POLL);
        cx.run_until_parked();
    }
    editor.read_with(cx, |editor, _| {
        assert!(
            editor
                .error()
                .is_some_and(|error| error.starts_with("Couldn't read the prompt"))
        );
        assert!(!editor.has_unsaved_changes());
    });

    std::fs::write(&path, "Sort the café receipts\n").unwrap();
    for _ in 0..2 {
        cx.executor().advance_clock(prompt_file::POLL);
        cx.run_until_parked();
    }
    editor.read_with(cx, |editor, _| {
        assert_eq!(editor.error(), None);
        assert_eq!(editor.draft().prompt, "Sort the café receipts");
    });
}

#[cfg(unix)]
#[gpui::test]
fn a_save_that_couldnt_be_opened_is_read_once_it_can_be(cx: &mut TestAppContext) {
    use std::os::unix::fs::PermissionsExt as _;

    let directory = tempfile::tempdir().unwrap();
    let (app, _runtime) = app(cx);
    app.update(cx, |app, cx| {
        app.automations_loaded(vec![receipts()], cx);
        app.keep_prompts_in(Some(directory.path().join("prompts")));
    });
    let editor = cx.new(|cx| AutomationModel::new(app.clone(), Some(automation_id()), cx));
    editor.update(cx, |editor, cx| editor.write_prompt_file(|_, _| {}, cx));
    cx.run_until_parked();

    let path = directory.path().join("prompts/receipts.md");
    let allow = |mode| {
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(mode)).unwrap();
    };
    std::fs::write(&path, "Sort them by month\n").unwrap();
    allow(0o000);
    for _ in 0..3 {
        cx.executor().advance_clock(prompt_file::POLL);
        cx.run_until_parked();
    }
    editor.read_with(cx, |editor, _| {
        assert!(
            editor
                .error()
                .is_some_and(|error| error.starts_with("Couldn't read the prompt"))
        );
    });

    allow(0o600);
    cx.executor().advance_clock(prompt_file::POLL);
    cx.run_until_parked();

    editor.read_with(cx, |editor, _| {
        assert_eq!(editor.error(), None);
        assert_eq!(editor.draft().prompt, "Sort them by month");
    });
}

#[gpui::test]
fn a_prompt_with_nowhere_to_go_says_so(cx: &mut TestAppContext) {
    let (app, _runtime) = app(cx);
    let editor = cx.new(|cx| AutomationModel::new(app.clone(), None, cx));

    editor.update(cx, |editor, cx| {
        editor.write_prompt_file(|_, _| panic!("nothing to open"), cx);
    });
    cx.run_until_parked();

    editor.read_with(cx, |editor, _| {
        assert!(
            editor
                .error()
                .is_some_and(|error| error.contains("cache directory"))
        );
        assert_eq!(editor.prompt_file(), None);
    });
}

#[gpui::test]
fn choosing_a_project_for_a_new_automation_bases_its_connectors_on_it(cx: &mut TestAppContext) {
    let (app, _runtime) = app(cx);
    let editor = cx.new(|cx| AutomationModel::new(app.clone(), None, cx));
    let project: ProjectId = "0190f0e2-6c1e-7b1a-9f00-000000000301".parse().unwrap();

    editor.update(cx, |editor, cx| {
        editor.edit(|draft| draft.project = Some(project), cx);
    });

    editor.read_with(cx, |editor, cx| {
        assert_eq!(
            editor.connectors().read(cx).target(),
            Target::Unsaved {
                project: Some(project)
            }
        );
    });
}

#[gpui::test]
fn picking_never_ask_in_the_form_asks_first_and_leaves_the_draft_alone(cx: &mut TestAppContext) {
    let (app, _runtime) = app(cx);
    let editor = cx.new(|cx| AutomationModel::new(app.clone(), None, cx));
    let before = editor.read_with(cx, |editor, _| editor.draft().approval_mode);

    let asked = editor.update(cx, |editor, cx| {
        editor.pick_approval_mode(ApprovalMode::NeverAsk, cx)
    });

    assert_eq!(asked.unwrap().confirm, "Use Never ask");
    editor.read_with(cx, |editor, _| {
        assert_eq!(editor.draft().approval_mode, before);
    });
    // The view sets it once the user says "Use Never ask".
    editor.update(cx, |editor, cx| {
        editor.edit(|draft| draft.approval_mode = ApprovalMode::NeverAsk, cx);
    });
    editor.read_with(cx, |editor, _| {
        assert_eq!(editor.draft().approval_mode, ApprovalMode::NeverAsk);
    });
}

#[gpui::test]
fn leaving_never_ask_in_the_form_needs_no_question(cx: &mut TestAppContext) {
    let (app, _runtime) = app(cx);
    let editor = cx.new(|cx| AutomationModel::new(app.clone(), None, cx));
    editor.update(cx, |editor, cx| {
        editor.edit(|draft| draft.approval_mode = ApprovalMode::NeverAsk, cx);
    });

    let asked = editor.update(cx, |editor, cx| {
        editor.pick_approval_mode(ApprovalMode::Auto, cx)
    });

    assert_eq!(asked, None);
    editor.read_with(cx, |editor, _| {
        assert_eq!(editor.draft().approval_mode, ApprovalMode::Auto);
    });
}

#[gpui::test]
fn the_editor_offers_the_accounts_machines_and_a_switch_picks_one(cx: &mut TestAppContext) {
    let desktop = "0190f0e2-6c1e-7b1a-9f00-0000000000d1";
    let laptop = "0190f0e2-6c1e-7b1a-9f00-0000000000d2";
    let fake = FakeDaemon::start(move |request| match request["type"].as_str() {
        Some("accounts") => json!({"ok": {"type": "accounts", "status": {
            "accounts": [{
                "account": "0190f0e2-6c1e-7b1a-9f00-0000000000a1",
                "server": "https://sync.example.com",
                "email": "ada@example.com",
                "machines": [
                    {"id": desktop, "name": "desktop", "this": true, "signed_in": 1, "last_seen": 2},
                    {"id": laptop, "name": "laptop", "this": false, "signed_in": 1, "last_seen": 2},
                ],
            }],
        }}}),
        _ => refused("unsupported", "not in this test"),
    });
    let (app, runtime) = app(cx);
    let client = fake.client(&runtime, cx);
    app.update(cx, |app, cx| {
        app.receive(
            ListFeed::Connected {
                client,
                tasks: Vec::new(),
            },
            cx,
        );
    });

    let editor = cx.new(|cx| AutomationModel::new(app.clone(), None, cx));
    wait_until(cx, |cx| {
        editor.read_with(cx, |editor, _| editor.account_machines().len() == 2)
    });
    editor.update(cx, |editor, cx| {
        editor.switch_machine(laptop.parse().unwrap(), true, cx);
    });

    editor.read_with(cx, |editor, _| {
        assert_eq!(
            editor.draft().machines,
            Some(RunMachinesSpec::Only {
                machines: vec![desktop.parse().unwrap(), laptop.parse().unwrap()],
            })
        );
    });
    editor.update(cx, |editor, cx| {
        editor.switch_machine(desktop.parse().unwrap(), false, cx);
        editor.switch_machine(laptop.parse().unwrap(), false, cx);
    });
    editor.read_with(cx, |editor, _| {
        assert_eq!(
            editor.field_error(Field::Machines),
            Some(DraftError::NoMachines),
            "switching the last Machine off says so at once"
        );
    });
}

#[gpui::test]
fn registering_an_editor_does_not_keep_its_app_alive(cx: &mut TestAppContext) {
    let (app, _runtime) = app(cx);
    let weak = app.downgrade();
    let editor = cx.new(|cx| AutomationModel::new(app.clone(), None, cx));
    drop(editor);
    drop(app);
    cx.update(|_| {});
    cx.run_until_parked();
    assert!(weak.upgrade().is_none());
}

#[test]
fn a_run_asked_of_other_machines_is_said_in_the_apps_language() {
    let _serial = ensemblr_lang::serial();
    ensemblr_lang::set(ensemblr_lang::Language::German);
    let run = RunNow::Requested {
        machines: vec!["desktop".to_owned(), "laptop".to_owned()],
    };

    assert_eq!(
        run_now_note(&run),
        "Ausführung bei desktop und laptop angefragt."
    );
}
