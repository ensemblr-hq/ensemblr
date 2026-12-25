//! Root protection survives a stopped Ensemblr and changes during a turn.
use super::*;
use concierge_client::{NoticeRemedy, TurnOutcome};

#[tokio::test(flavor = "multi_thread")]
async fn a_stopped_ensemblr_keeps_its_custom_root_after_concierge_restarts() {
    let ensemblr = FakeEnsemblr::start().await;
    let custom = ensemblr.make_root();
    let default = ensemblr.root().join("default-root");
    std::fs::create_dir(&default).unwrap();
    let default = std::fs::canonicalize(default).unwrap();
    let data = ensemblr.root().join("data");
    std::fs::create_dir(&data).unwrap();
    let mut harness = installable(&ensemblr, &data, &default);
    let client = harness.client().await;
    running(&client).await;
    harness.stop().await;
    ensemblr.remove_file();
    harness.restart();
    let client = harness.client().await;
    bridge_state(&client, EnsemblrState::NotRunning).await;
    let task = full_access_task(&client).await;
    send_and_finish(&client, task).await;
    let arguments = harness.sandbox_arguments().unwrap().join("\n");
    assert!(
        arguments.contains(&custom.display().to_string()),
        "{arguments}"
    );
    assert!(
        arguments.contains(&default.display().to_string()),
        "{arguments}"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn installing_ensemblr_stops_a_running_task_even_with_the_connector_off() {
    root_change_stops_a_running_task(false).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn moving_ensemblrs_root_stops_a_running_task_even_with_the_connector_off() {
    root_change_stops_a_running_task(true).await;
}

async fn root_change_stops_a_running_task(moving: bool) {
    let ensemblr = FakeEnsemblr::start().await;
    if !moving {
        ensemblr.remove_file();
    }
    let root = ensemblr.make_root();
    let data = ensemblr.root().join("data");
    if moving {
        std::fs::create_dir(&data).unwrap();
    }
    let scenario = format!(
        "{HANDSHAKE}<\n{}{}",
        r#"> {"type":"system","subtype":"init","session_id":"{{session_id}}"}
> {"type":"stream_event","event":{"type":"content_block_delta","index":0,"delta":{"type":"text_delta","text":"Hel"}},"session_id":"{{session_id}}","parent_tool_use_id":null}
"#,
        r#"<
> {"type":"control_response","response":{"subtype":"success","request_id":"{{request_id}}","response":{}}}
> {"type":"result","subtype":"error_during_execution","is_error":true}
"#
    );
    let harness = Harness::with(&Fake {
        scenario: &scenario,
        sandbox: true,
        ensemblr: Some(ensemblr.file()),
        ensemblr_data_dir: Some(&data),
        ensemblr_root: Some(&root),
        ..Fake::default()
    });
    let client = harness.client().await;
    bridge_state(
        &client,
        if moving {
            EnsemblrState::Running
        } else {
            EnsemblrState::NotInstalled
        },
    )
    .await;
    let task = full_access_task(&client).await;
    let mut subscription = client.subscribe_task(task).await.unwrap();
    client.send_message(task, "work", Vec::new()).await.unwrap();
    updates_until(&mut subscription, |update| {
        matches!(update, Update::Text { .. })
    })
    .await;
    if moving {
        let moved = ensemblr.root().join("moved-root");
        std::fs::create_dir(&moved).unwrap();
        let mut control: serde_json::Value =
            serde_json::from_slice(&std::fs::read(ensemblr.file()).unwrap()).unwrap();
        control["root"] = serde_json::json!(moved);
        std::fs::write(ensemblr.file(), serde_json::to_vec(&control).unwrap()).unwrap();
    } else {
        std::fs::create_dir(&data).unwrap();
    }
    updates_until(&mut subscription, |update| {
        matches!(
            update,
            Update::TurnFinished {
                outcome: TurnOutcome::Interrupted
            }
        )
    })
    .await;
    updates_until(&mut subscription, |update| {
        matches!(update,
            Update::Entry { entry } if matches!(&entry.kind,
                EntryKind::Notice { text, remedy: Some(NoticeRemedy::Continue) }
                    if text.contains("Ensemblr's root protection changed")
            )
        )
    })
    .await;
    assert_eq!(harness.ensemblr_tokens(), ["unset"]);
}
