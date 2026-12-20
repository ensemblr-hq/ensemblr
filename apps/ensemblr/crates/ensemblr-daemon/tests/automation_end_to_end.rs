//! The "Done when" of Project automations (ADR 0250, 0251, 0252), end to end
//! on a headless daemon: no app subscribes while the run happens. A
//! repository's Base branch holds `[automations.factory-dispatch]` and
//! `.ensemblr-factory/dispatch.sh`; the automation is turned on through the
//! daemon's own request; the engine fires it on its interval, with the clock
//! moved instead of waited for; the run is a real compute-queue job whose
//! script calls the Control layer with the run's token. The answers are read
//! back against the contract's fields. The Orchestrator the run started then
//! reaches the user with no Concierge connected: a notification an app that
//! connects afterwards is shown. Temporary places only; nothing is real but
//! the shell, `git` and the loopback control server.
#![expect(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "the helpers outside #[test] functions fail the test on a broken fixture"
)]

#[expect(
    dead_code,
    reason = "each test binary uses a different part of the control helpers"
)]
#[path = "control_transport/support.rs"]
mod control;
#[path = "automation_end_to_end/rig.rs"]
mod rig;
#[path = "automation_end_to_end/script.rs"]
mod script;
#[expect(
    dead_code,
    reason = "each test binary uses a different part of the support module"
)]
mod support;

use std::collections::BTreeMap;

use control::{Endpoint, http};
use ensemblr_client::Client;
use ensemblr_core::SessionId;
use ensemblr_core::activity::{Mark, NeedsYou};
use ensemblr_core::timeline::EntryKind;
use ensemblr_protocol::RunOutcome;
use rig::Rig;
use serde_json::{Value, json};
use support::sessions::{Follow, eventually};

/// The longest `firstPrompt` the contract allows, in characters.
const FIRST_PROMPT_MAX: usize = 500;

/// The vocabulary of a tab's `status`: the Session states' words (ADR 0251).
const STATUSES: [&str; 8] = [
    "starting",
    "running",
    "awaiting-approval",
    "awaiting-answer",
    "awaiting-plan-review",
    "idle",
    "failed",
    "closed",
];

/// The `result` of the answer saved as `name`, which must be `ok`.
fn result(rig: &Rig, name: &str) -> Value {
    let answer = rig.answer(name);
    assert_eq!(answer["ok"], true, "{name}: {answer}");
    answer["result"].clone()
}

/// The refusal code of the answer saved as `name`, which must be a refusal.
fn refusal(rig: &Rig, name: &str) -> String {
    let answer = rig.answer(name);
    assert_eq!(answer["ok"], false, "{name}: {answer}");
    answer["code"].as_str().unwrap().to_owned()
}

/// The text of `value`, which must be a string.
fn text(value: &Value) -> &str {
    value
        .as_str()
        .unwrap_or_else(|| panic!("not a string: {value}"))
}

/// The environment `session`'s Bash dump shows, as an endpoint of the control
/// server, once its first turn ended.
async fn endpoint_of(client: &Client, session: SessionId) -> Endpoint {
    let subscription = client.subscribe_session(session).await.unwrap();
    let view = subscription.view().clone();
    let mut follow = Follow { subscription, view };
    follow.until_idle().await;
    let dump = follow
        .view
        .entries
        .iter()
        .find_map(|entry| match &entry.kind {
            EntryKind::ToolResult { output, .. } => Some(output.clone()),
            _ => None,
        })
        .expect("the dump's result");
    let variables: BTreeMap<String, String> = dump
        .lines()
        .filter_map(|line| line.split_once('='))
        .map(|(name, value)| (name.to_owned(), value.to_owned()))
        .collect();
    Endpoint {
        session,
        address: variables["ENSEMBLR_CONTROL_URL"]
            .strip_prefix("http://")
            .unwrap()
            .to_owned(),
        token: variables["ENSEMBLR_CONTROL_TOKEN"].clone(),
        variables,
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_headless_daemon_runs_the_dispatch_automation_on_its_interval() {
    let rig = Rig::new().await;
    rig.enable().await;
    assert!(
        rig.latest().await.is_none(),
        "nothing runs before it is due"
    );

    rig.fire_on_the_interval().await;
    let run = rig.wait_ended().await;

    assert_eq!(run.outcome, RunOutcome::Succeeded, "{run:?}");
    assert_eq!(run.exit_code, Some(0));
    for name in script::ANSWERS {
        assert!(
            rig.out.join(format!("{name}.json")).exists(),
            "the script never wrote {name}"
        );
    }
    rig.shutdown().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn the_run_calls_the_five_ops_and_reads_the_contracts_fields() {
    let rig = Rig::new().await;
    rig.run().await;

    let models = result(&rig, "01-list-models");
    let models = models["models"].as_array().expect("models[]");
    for model in models {
        for field in ["id", "runtime", "tier"] {
            assert!(model[field].is_string(), "{field}: {model}");
        }
        for field in ["roles", "thinkingLevels"] {
            assert!(model[field].is_array(), "{field}: {model}");
        }
    }
    assert!(models.iter().any(|model| model["id"] == "fake/control-env"));

    let listed = result(&rig, "02-list-workspaces");
    let workspaces = listed["workspaces"].as_array().expect("workspaces[]");
    assert_eq!(listed["omittedWorkspaces"], 0, "{listed}");
    assert_eq!(workspaces.len(), 1, "only the run's Project: {listed}");
    assert_eq!(workspaces[0]["workspaceId"], rig.existing.to_string());
    for workspace in workspaces {
        for field in ["workspaceId", "projectId", "name", "branch", "status"] {
            assert!(workspace.get(field).is_some(), "{field}: {workspace}");
        }
        assert_eq!(workspace["projectId"], rig.project.to_string());
        assert_ne!(workspace["workspaceId"], rig.other_workspace.to_string());
    }

    let created = |name: &str| {
        let made = result(&rig, name);
        assert!(made["workspaceId"].is_string(), "{name}: {made}");
        assert!(made["branch"].is_string(), "{name}: {made}");
        made
    };
    created("03-create-base");
    assert_eq!(text(&created("04-create-branch")["branch"]), "feature");
    assert_eq!(
        text(&created("05-create-pull-request")["branch"]),
        "pr-head"
    );
    created("06-create-linear-issue");
    created("07-create-forge-issue");
    assert_eq!(refusal(&rig, "08-create-other-project"), "denied-scope");

    let before = result(&rig, "09-list-tabs-before");
    assert_eq!(before["tabs"], json!([]));
    assert_eq!(before["omittedOpenTabs"], 0);
    let started = result(&rig, "10-start-conversation");
    assert!(started["agentSessionId"].is_string(), "{started}");
    assert!(started["chatTabId"].is_string(), "{started}");
    let after = result(&rig, "11-list-tabs-after");
    let [tab] = after["tabs"].as_array().unwrap().as_slice() else {
        panic!("one tab: {after}");
    };
    assert_eq!(tab["agentSessionId"], started["agentSessionId"]);
    assert!(tab.get("title").is_some(), "{tab}");
    assert!(STATUSES.contains(&text(&tab["status"])), "{tab}");
    assert_eq!(after["omittedOpenTabs"], 0);
    let (token, _) = rig.token_and_address();
    let first = text(&tab["firstPrompt"]);
    assert!(first.chars().count() <= FIRST_PROMPT_MAX, "{first}");
    assert!(first.contains("[redacted:"), "{first}");
    assert!(
        !first.contains(&token[..16]),
        "a prefix of the token is left"
    );

    assert_eq!(
        refusal(&rig, "12-set-workspace-status"),
        "denied-permission"
    );
    rig.shutdown().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn the_orchestrator_it_started_reaches_the_user_with_no_concierge() {
    let rig = Rig::new().await;
    rig.run().await;
    let started = result(&rig, "10-start-conversation");
    let workspace = text(&result(&rig, "03-create-base")["workspaceId"]).to_owned();
    let agent: SessionId = text(&started["agentSessionId"]).parse().unwrap();
    let orchestrator = endpoint_of(&rig.client, agent).await;

    let message = json!({"reason": "blocked", "message": "Which Project do I dispatch to?"});
    let sent = control::invoke(&orchestrator, "messageConcierge", &message).await;

    assert_eq!(sent["ok"], true, "{sent}");
    assert_eq!(
        sent["result"],
        json!({"status": "delivered", "delivered": "notification"})
    );
    let app = Client::connect(rig.daemon.socket(), "an app that connects afterwards")
        .await
        .unwrap();
    let feed = app.subscribe_control().await.unwrap();
    let [notice] = feed.notifications() else {
        panic!("one notification: {:?}", feed.notifications());
    };
    assert_eq!(notice.message, "Which Project do I dispatch to?");
    assert_eq!(notice.workspace.to_string(), workspace);
    assert_eq!(notice.session, Some(agent));
    let mark = eventually(async || {
        let summaries = app.subscribe_workspaces().await.unwrap();
        summaries
            .workspaces()
            .iter()
            .find(|summary| summary.id.to_string() == workspace)
            .map(|summary| summary.activity.mark)
            .filter(|mark| matches!(mark, Mark::NeedsYou { .. }))
    })
    .await;
    assert_eq!(
        mark,
        Mark::NeedsYou {
            why: NeedsYou::Notification
        }
    );
    rig.shutdown().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn the_runs_token_is_refused_after_it_ends() {
    let rig = Rig::new().await;
    let run = rig.run().await;
    let (token, address) = rig.token_and_address();

    let refused = eventually(async || {
        let body = json!({"op": "listModels", "args": {}}).to_string();
        let answer = http(&address, "POST", "/invoke", Some(&token), &body).await;
        (answer.status == 401).then_some(answer)
    })
    .await;

    assert_eq!(refused.json()["code"], "denied-permission");
    assert_eq!(run.outcome, RunOutcome::Succeeded);
    assert_eq!(run.exit_code, Some(0));
    let log = rig
        .client
        .automation_log(rig.project, Rig::name(), Some(run.id))
        .await
        .unwrap();
    assert!(
        log.text.contains("dispatch finished with token"),
        "{}",
        log.text
    );
    assert!(log.text.contains("[redacted:"), "{}", log.text);
    assert!(!log.text.contains(&token), "the token is in the log");
    rig.shutdown().await;
}
