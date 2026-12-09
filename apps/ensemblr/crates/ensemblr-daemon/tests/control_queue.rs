//! The compute queue's ops through the control server (phase 12, rows
//! 15–17 and `redactText`), as a Session: a queued command run and
//! reported, a wait that is a lap, a cancel, another Workspace's or an
//! unknown job refused, a `cwd` outside the worktree refused, the fake's
//! own `run_queued`, the live token redacted, and a waited-for job
//! counted once against its tree's limit.

#[allow(
    dead_code,
    reason = "each test binary uses a different part of the control helpers"
)]
#[path = "control_transport/support.rs"]
mod control;
#[allow(
    dead_code,
    reason = "each test binary uses a different part of the support module"
)]
mod support;

use control::{control_fake, endpoint, invoke, ok, played, refused};
use serde_json::{Value, json};
use support::sessions::World;

#[tokio::test(flavor = "multi_thread")]
async fn a_cwd_outside_the_worktree_is_refused_before_anything_runs() {
    let world = World::new(control_fake(), None).await;
    let found = endpoint(&world).await;

    let answer = invoke(
        &found,
        "runQueued",
        &json!({"command": "cargo test", "cwd": "../elsewhere"}),
    )
    .await;

    assert_eq!(answer["code"], "invalid-args");
    world.shutdown().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_harness_launch_is_refused_before_it_is_queued() {
    let world = World::new(control_fake(), None).await;
    let found = endpoint(&world).await;

    let answer = invoke(
        &found,
        "runQueued",
        &json!({"command": "cd . && codex exec 'fix it'"}),
    )
    .await;

    assert_eq!(answer["code"], "denied-scope", "{answer}");
    assert!(
        answer["error"]
            .as_str()
            .unwrap()
            .contains("`codex exec` starts another agent"),
        "{answer}"
    );
    world.shutdown().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_queued_command_runs_and_is_reported_with_its_output() {
    let world = World::new(control_fake(), None).await;
    let found = endpoint(&world).await;

    let ran = ok(
        &found,
        "runQueued",
        &json!({"command": "echo queued-out", "label": "echo"}),
    )
    .await;

    let job = &ran["jobs"][0];
    assert_eq!(job["state"], "exited", "{ran}");
    assert_eq!(job["exitCode"], 0);
    assert_eq!(job["label"], "echo");
    assert!(
        job["tail"].as_str().unwrap().contains("queued-out"),
        "{ran}"
    );
    let log = job["logPath"].as_str().unwrap();
    assert!(log.starts_with(".context/compute-queue/"), "{log}");
    assert!(ran.get("timedOut").is_none());
    let id = job["jobId"].as_str().unwrap();
    let again = ok(&found, "waitForJob", &json!({"jobIds": [id, id, id]})).await;
    assert_eq!(again["jobs"].as_array().unwrap().len(), 1, "{again}");
    world.shutdown().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_queued_job_runs_with_its_sessions_agent_mark() {
    let world = World::new(control_fake(), None).await;
    let found = endpoint(&world).await;

    let ran = ok(
        &found,
        "runQueued",
        &json!({"command": "echo \"mark=$ENSEMBLR_AGENT\"", "label": "mark"}),
    )
    .await;

    let tail = ran["jobs"][0]["tail"].as_str().unwrap();
    assert!(tail.contains("mark=session:"), "{ran}");
    assert!(tail.contains("@/"), "{ran}");
    world.shutdown().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_wait_is_a_lap_and_a_cancel_ends_the_job() {
    let world = World::new(control_fake(), None).await;
    let found = endpoint(&world).await;

    let queued = ok(
        &found,
        "runQueued",
        &json!({"command": "sleep 30", "wait": false}),
    )
    .await;
    let id = queued["jobs"][0]["jobId"].as_str().unwrap().to_owned();
    let lap = ok(
        &found,
        "waitForJob",
        &json!({"jobIds": [id], "timeoutMs": 100}),
    )
    .await;
    assert_eq!(lap["timedOut"], true, "{lap}");
    assert!(
        lap["note"]
            .as_str()
            .unwrap()
            .contains("mcp__ensemblr__ensemblr_wait_for_job"),
        "{lap}"
    );
    let mine = ok(&found, "waitForJob", &json!({"timeoutMs": 50})).await;
    assert_eq!(mine["jobs"][0]["jobId"], id.as_str());

    let cancelled = ok(&found, "cancelJob", &json!({"jobId": id})).await;

    assert_eq!(cancelled["job"]["state"], "cancelled");
    let (code, _) = refused(
        &found,
        "cancelJob",
        &json!({"jobId": "0192f2a0-7c1e-7d3a-9b4e-1f2a3b4c5d6e"}),
    )
    .await;
    assert_eq!(code, "not-found");
    world.shutdown().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn the_fakes_own_run_queued_waits_for_its_job() {
    let world = World::new(control_fake(), None).await;

    let (_, results) = played(&world, "control-queue").await;

    let (output, is_error) = results.first().unwrap();
    assert!(!is_error, "{output}");
    let answer: Value = serde_json::from_str(output).unwrap();
    assert!(
        answer["jobs"][0]["tail"]
            .as_str()
            .unwrap()
            .contains("through-the-fake")
    );
    world.shutdown().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn redact_text_takes_the_live_tokens_out() {
    let world = World::new(control_fake(), None).await;
    let found = endpoint(&world).await;
    let text = format!("Authorization: Bearer {}", found.token);

    let answer = ok(&found, "redactText", &json!({"text": text})).await;

    assert_eq!(
        answer,
        json!({"text": "Authorization: Bearer [redacted:ENSEMBLR_CONTROL_TOKEN]", "redacted": true})
    );
    let clean = ok(&found, "redactText", &json!({"text": "nothing here"})).await;
    assert_eq!(clean["redacted"], false);
    world.shutdown().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn the_seventh_unfinished_job_of_a_tree_is_refused() {
    let world = World::new(control_fake(), None).await;
    let found = endpoint(&world).await;
    let mut jobs = Vec::new();
    for _ in 0..6 {
        let queued = ok(
            &found,
            "runQueued",
            &json!({"command": "sleep 30", "wait": false}),
        )
        .await;
        jobs.push(queued["jobs"][0]["jobId"].clone());
    }

    let (code, _) = refused(
        &found,
        "runQueued",
        &json!({"command": "sleep 30", "wait": false}),
    )
    .await;

    assert_eq!(code, "denied-quota");
    for job in jobs {
        ok(&found, "cancelJob", &json!({"jobId": job})).await;
    }
    world.shutdown().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_job_its_caller_waits_for_counts_once_against_the_trees_limit() {
    let world = World::new(control_fake(), None).await;
    let found = endpoint(&world).await;
    let wait_args = json!({"command": "sleep 30", "timeoutMs": 60_000});
    let waiting = || ok(&found, "runQueued", &wait_args);
    let rest = async {
        // The three waits are in the queue before the rest come.
        let mut mine = Value::Null;
        for _ in 0..500 {
            mine = ok(&found, "waitForJob", &json!({"timeoutMs": 10})).await;
            if mine["jobs"].as_array().is_some_and(|jobs| jobs.len() == 3) {
                break;
            }
        }
        assert_eq!(mine["jobs"].as_array().map(Vec::len), Some(3), "{mine}");
        for _ in 0..3 {
            ok(
                &found,
                "runQueued",
                &json!({"command": "sleep 30", "wait": false}),
            )
            .await;
        }
        let (code, _) = refused(
            &found,
            "runQueued",
            &json!({"command": "sleep 30", "wait": false}),
        )
        .await;
        assert_eq!(code, "denied-quota");
        let all = ok(&found, "waitForJob", &json!({"timeoutMs": 10})).await;
        for job in all["jobs"].as_array().unwrap() {
            ok(&found, "cancelJob", &json!({"jobId": job["jobId"]})).await;
        }
    };

    let (one, two, three, ()) = tokio::join!(waiting(), waiting(), waiting(), rest);

    for waited in [one, two, three] {
        assert_eq!(waited["jobs"][0]["state"], "cancelled", "{waited}");
    }
    world.shutdown().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn the_twenty_first_enqueue_in_a_minute_is_refused() {
    let world = World::new(control_fake(), None).await;
    let found = endpoint(&world).await;
    for _ in 0..20 {
        ok(&found, "runQueued", &json!({"command": "true"})).await;
    }

    let (code, _) = refused(&found, "runQueued", &json!({"command": "true"})).await;

    assert_eq!(code, "denied-rate");
    world.shutdown().await;
}
