//! Secret rows and Infisical's values against native chats and the compute
//! queue (phase 14, Builder A; the plan's tests 17 and 18): a native chat's
//! process gets the plain rows and neither a Secret row nor an Infisical
//! value, not even a name; a queued job gets both, and its tail, its log
//! and `redactText` show them as `[redacted:NAME]`. A daemon on the fake
//! Harness, a fake Infisical on loopback, temporary folders, secrets in
//! memory. And a pin that no native chat's launch reaches the layers.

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

use std::path::Path;
use std::sync::Arc;

use control::{control_fake, endpoint, ok, played};
use ensemblr_core::integrations::SecretScope;
use ensemblr_core::settings::Infisical;
use ensemblr_fake_harness::{FakeConfig, Script};
use ensemblr_infisical::fake::{FakeInfisical, Project};
use ensemblr_protocol::SecretValue;
use serde_json::json;
use support::sessions::World;

const INFISICAL_NAME: &str = "TSC312_INFISICAL_SENTINEL_E3C91A";
const API_KEY: &str = "sk-live-chat-test-31c9";
const SECRET_ROW_NAME: &str = "TSC312_SECRET_ROW_SENTINEL_9E77B4";
const TOKEN: &str = "ghp_chat-row-secret-9e";
const CLIENT_SECRET: &str = "client-secret-chat-77";
const PLAIN: &str = "plain-row-value-04";

/// The control fake, with a script whose one `Bash` call prints its whole
/// environment.
fn fake() -> FakeConfig {
    let base = control_fake();
    let mut scripts = (*base.scripts).clone();
    let dump = format!(
        r#"{{"step":"tool","name":"Bash","input":{{"command":"env | grep -E 'PLAIN_ROW|{INFISICAL_NAME}|{SECRET_ROW_NAME}|{API_KEY}|{TOKEN}|{CLIENT_SECRET}' || true"}},"result":""}}"#
    );
    scripts.insert(
        "full-env".to_owned(),
        Script::parse(Path::new("full-env.jsonl"), &dump)
            .unwrap_or_else(|error| panic!("the full environment script must parse: {error}")),
    );
    FakeConfig {
        scripts: Arc::new(scripts),
        ..base
    }
}

/// A daemon on the fake whose Workspace has a plain row, a Secret row and
/// a committed link to `infisical`, with a Machine Identity for it.
async fn world(infisical: &FakeInfisical) -> World {
    let config = json!({"schemaVersion": 1, "environment": {"PLAIN_ROW": PLAIN}}).to_string();
    let world = World::new(fake(), Some(&config)).await;
    world
        .client
        .set_secret_row(
            SecretScope::App,
            SECRET_ROW_NAME.to_owned(),
            SecretValue::new(TOKEN.to_owned()),
            None,
        )
        .await
        .unwrap_or_else(|error| panic!("the Secret row must save: {error}"));
    world
        .client
        .add_infisical_account(
            Some("Web".to_owned()),
            infisical.url(),
            "machine-chat".to_owned(),
            SecretValue::new(CLIENT_SECRET.to_owned()),
        )
        .await
        .unwrap_or_else(|error| panic!("the Machine Identity must save: {error}"));
    let link = Infisical {
        project_id: "proj-chat".to_owned(),
        environment: "dev".to_owned(),
        path: None,
        recursive: None,
        site_url: Some(infisical.url()),
        project_name: Some("Chat".to_owned()),
    };
    world
        .client
        .write_infisical(world.workspace, Some(link))
        .await
        .unwrap_or_else(|error| panic!("the Infisical link must save: {error}"));
    world
}

async fn seeded() -> FakeInfisical {
    let fake = FakeInfisical::start()
        .await
        .unwrap_or_else(|error| panic!("the fake Infisical must start: {error}"));
    fake.identity("machine-chat", CLIENT_SECRET);
    let project = Project {
        id: "proj-chat".to_owned(),
        name: "Chat".to_owned(),
        environments: vec!["dev".to_owned()],
    };
    fake.seed(project, "dev", "/", &[(INFISICAL_NAME, API_KEY)]);
    fake
}

#[tokio::test(flavor = "multi_thread")]
async fn a_native_chat_gets_the_plain_rows_and_never_a_secret() {
    let infisical = seeded().await;
    let world = world(&infisical).await;

    let (_, results) = played(&world, "full-env").await;
    let (dump, _) = results.first().expect("the dump's result");

    assert!(dump.contains(&format!("PLAIN_ROW={PLAIN}")), "{dump}");
    for absent in [
        INFISICAL_NAME,
        SECRET_ROW_NAME,
        API_KEY,
        TOKEN,
        CLIENT_SECRET,
    ] {
        assert!(!dump.contains(absent), "a native chat got {absent}");
    }
    world.shutdown().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_queued_job_gets_the_secrets_and_its_tail_log_and_redact_text_hide_them() {
    let infisical = seeded().await;
    let world = world(&infisical).await;
    let found = endpoint(&world).await;

    let ran = ok(
        &found,
        "runQueued",
        &json!({"command": format!(
            "echo one=${INFISICAL_NAME} two=${SECRET_ROW_NAME} three=$PLAIN_ROW"
        )}),
    )
    .await;
    let redacted = ok(
        &found,
        "redactText",
        &json!({"text": format!("{API_KEY} and {TOKEN}")}),
    )
    .await;

    let job = &ran["jobs"][0];
    let tail = job["tail"].as_str().unwrap();
    assert!(
        tail.contains(&format!(
            "one=[redacted:{INFISICAL_NAME}] two=[redacted:{SECRET_ROW_NAME}] three={PLAIN}"
        )),
        "{ran}"
    );
    let summary = world
        .client
        .list_workspaces(None, false)
        .await
        .unwrap()
        .into_iter()
        .find(|summary| summary.id == world.workspace)
        .unwrap();
    let log = world
        .fixture
        .worktree(&summary)
        .join(job["logPath"].as_str().unwrap());
    let log = std::fs::read_to_string(log).unwrap();
    assert!(!log.contains(API_KEY) && !log.contains(TOKEN), "{log}");
    assert_eq!(
        redacted,
        json!({"text": format!(
            "[redacted:{INFISICAL_NAME}] and [redacted:{SECRET_ROW_NAME}]"
        ), "redacted": true})
    );
    world.shutdown().await;
}

/// No native chat's launch reaches the secret layers: `sessions` never
/// names them, nor the terminals' environment that holds them.
#[test]
fn no_native_chats_launch_reaches_the_secret_layers() {
    let sessions = Path::new(env!("CARGO_MANIFEST_DIR")).join("src/sessions");
    let mut files = Vec::new();
    let mut pending = vec![sessions];
    while let Some(dir) = pending.pop() {
        for entry in std::fs::read_dir(&dir).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                pending.push(path);
            } else if path.extension().is_some_and(|extension| extension == "rs") {
                files.push(path);
            }
        }
    }
    assert!(files.len() > 3, "{files:?}");
    for file in files {
        let text = std::fs::read_to_string(&file).unwrap();
        for forbidden in [
            "integrations::secrets",
            "integrations::infisical",
            "secrets::for_process",
            "terminals::environment",
            "env::environment",
        ] {
            assert!(
                !text.contains(forbidden),
                "{} reaches {forbidden}",
                file.display()
            );
        }
    }
}
