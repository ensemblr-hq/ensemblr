//! Attaching a Folder read only and switching a Folder's mode (ADR 0093).

use concierge_core::{FolderMode, TaskId};
use gpui::TestAppContext;
use serde_json::json;

use super::tests::{TASK, connected, start_session};
use crate::model::grants::HELD_BACK;
use crate::state::fake_daemon::{FakeDaemon, done, refused, wait_until};

#[gpui::test]
fn a_folder_picked_read_only_is_attached_read_only(cx: &mut TestAppContext) {
    let fake = FakeDaemon::start(|request| match request["type"].as_str() {
        Some("attach_folder") => done(),
        _ => refused("unsupported", "not in this test"),
    });
    let (model, _runtime) = connected(&fake, cx);

    model.update(cx, |model, cx| {
        model.attach_folder(FolderMode::ReadOnly, cx);
    });
    cx.run_until_parked();
    cx.simulate_path_prompt_response(|_| Some(vec!["/home/me/Photos".into()]));
    wait_until(cx, |_| !fake.requests("attach_folder").is_empty());

    assert_eq!(
        fake.requests("attach_folder"),
        [json!({
            "type": "attach_folder",
            "task": TASK,
            "path": "/home/me/Photos",
            "read_only": true
        })]
    );
}

#[gpui::test]
fn switching_a_folders_mode_goes_to_the_daemon_for_the_task(cx: &mut TestAppContext) {
    let fake = FakeDaemon::start(|request| match request["type"].as_str() {
        Some("set_folder_mode") => done(),
        _ => refused("unsupported", "not in this test"),
    });
    let (model, _runtime) = connected(&fake, cx);

    model.update(cx, |model, cx| {
        model.set_folder_mode("/home/me/Taxes".into(), FolderMode::ReadOnly, cx);
    });
    wait_until(cx, |_| !fake.requests("set_folder_mode").is_empty());

    model.read_with(cx, |model, _| assert_eq!(model.error(), None));
    assert_eq!(
        fake.requests("set_folder_mode"),
        [json!({
            "type": "set_folder_mode",
            "target": {"type": "task", "id": TASK},
            "folder": "/home/me/Taxes",
            "read_only": true
        })]
    );
}

#[gpui::test]
fn while_another_task_uses_the_computer_no_folder_becomes_writable(cx: &mut TestAppContext) {
    let fake = FakeDaemon::start(|_| done());
    let (model, _runtime) = connected(&fake, cx);
    let other = "0190f0e2-6c1e-7b1a-9f00-000000000002"
        .parse::<TaskId>()
        .unwrap();
    start_session(&model, Some(other), cx);

    model.update(cx, |model, cx| {
        model.set_folder_mode("/home/me/Taxes".into(), FolderMode::ReadAndWrite, cx);
    });
    cx.run_until_parked();

    model.read_with(cx, |model, _| {
        assert_eq!(model.error(), Some(HELD_BACK.get()));
    });
    assert_eq!(fake.requests("set_folder_mode").len(), 0);
}
