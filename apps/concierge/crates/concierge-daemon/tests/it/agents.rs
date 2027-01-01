//! Agents a Task's agent starts on any Harness (ADR 0325): started, steered,
//! stopped and handed over, on the daemon's fake Harnesses. What they reach
//! is in `agents_access`.
#![expect(
    clippy::unwrap_used,
    reason = "the helpers outside #[test] functions fail the test on a broken fixture"
)]

use std::fs;

use concierge_client::{
    AgentSettings, Client, DefaultsWithModels, NewTaskDefaults, PermissionAnswer, TaskInfo,
    TaskStatus, TaskSubscription, TurnOutcome, Update,
};
use concierge_core::{AccessLevel, ApprovalMode, Harness as TaskHarness};
use serde_json::{Value, json};

use crate::subagents::{agent_call, launched, started as subagent_started};
use crate::support::agents::{
    HEARD, Row, Tools, answered, brief, calls, claude_making, idle, is_call, never_answers, row,
    row as row_of, runs, turn_of,
};
use crate::support::{
    Fake, Gate, HANDSHAKE, Harness, OBEYS_THE_INTERRUPT, alive, eventually, history, quick, sent,
    updates_until, users_messages, wait_for_file,
};

/// What a fake on `harness` answers every message with.
fn answer_of(harness: TaskHarness) -> &'static str {
    match harness {
        TaskHarness::ClaudeCode => "Hello",
        TaskHarness::Codex | TaskHarness::Pi | TaskHarness::Muse => "hi",
    }
}

/// A daemon with every Harness, whose `claude` plays `scenario`.
fn every_harness(scenario: &str) -> Harness {
    Harness::with(&Fake {
        scenario,
        codex: true,
        pi: true,
        muse: true,
        ..Fake::default()
    })
}

/// A Task on Claude Code in the middle of a turn in which it made calls, and
/// the tools it makes them with.
struct AtWork {
    harness: Harness,
    client: Client,
    task: TaskInfo,
    subscription: TaskSubscription,
    tools: Tools,
    /// Lets the turn end.
    turn: Gate,
}

impl AtWork {
    /// A Task in Auto whose agent made `made`, each a call's id, tool and
    /// arguments, and waits for their results.
    async fn with(made: &[(&str, &str, Value)]) -> Self {
        let turn = Gate::new();
        let steps: Vec<String> = made
            .iter()
            .map(|(call, tool, arguments)| calls(call, tool, arguments))
            .chain([turn.wait()])
            .chain(
                made.iter()
                    .map(|(call, ..)| answered(call, "Started", false)),
            )
            .collect();
        let harness = every_harness(&claude_making(&steps));
        let (client, task, mut subscription) =
            sent(&harness, ApprovalMode::Auto, "Share the work").await;
        let (last, ..) = made.last().unwrap();
        updates_until(&mut subscription, is_call(last)).await;
        let tools = Tools::of_claude(&harness);
        Self {
            harness,
            client,
            task,
            subscription,
            tools,
            turn,
        }
    }

    /// Waits until the Subagents of `calls` run and no other.
    async fn until_running(&mut self, calls: &[&str]) {
        updates_until(&mut self.subscription, runs(calls)).await;
    }

    /// The row of the agent `call` started, as the Task's history has it.
    async fn row(&self, call: &str) -> Row {
        let entries = history(&self.client, self.task.id).await.unwrap();
        row(&entries, call).unwrap()
    }

    /// What the daemon wrote to the Task's own `claude`, the handed-over
    /// messages included, once it got `count` messages.
    async fn told(&self, count: usize) -> Vec<String> {
        let messages = || -> Vec<String> {
            self.harness
                .stdin()
                .iter()
                .filter(|line| line["type"] == "user")
                .filter_map(|line| line["message"]["content"][0]["text"].as_str())
                .filter(|text| !text.contains("Do your part"))
                .map(str::to_owned)
                .collect()
        };
        eventually(|| messages().len() >= count).await;
        messages()
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn an_agent_on_any_harness_works_under_its_call_and_its_answer_is_handed_over() {
    for harness in TaskHarness::ALL {
        let asked = brief(harness, "Check the totals");
        let mut at_work = AtWork::with(&[("toolu_s", "start_agent", asked.clone())]).await;
        at_work.harness.play(&quick());

        let said = at_work.tools.call("start_agent", &asked).await.unwrap();

        assert!(
            said.starts_with(&format!("agent-1 works on {harness}")),
            "{said}"
        );
        // It ends during the turn, so its answer waits for the turn's end.
        at_work.until_running(&[]).await;
        at_work.turn.open();
        let updates = updates_until(&mut at_work.subscription, idle).await;
        let turns = updates
            .iter()
            .filter(|update| {
                matches!(
                    update,
                    Update::TurnFinished {
                        outcome: TurnOutcome::Completed
                    }
                )
            })
            .count();
        assert_eq!(turns, 2, "{harness}: {updates:#?}");
        let answer = answer_of(harness).to_owned();
        let row = at_work.row("toolu_s").await;
        assert_eq!(
            row,
            Row {
                harness,
                model: None,
                description: "Check the totals".to_owned(),
                result: Some((answer.clone(), false)),
                said: vec![answer.clone()],
            }
        );
        let told = at_work.told(2).await;
        assert!(
            told[1].contains("agent-1") && told[1].contains(&answer),
            "{told:?}"
        );
        // The history says what the user said, and nothing for them.
        assert_eq!(
            users_messages(&at_work.client, at_work.task.id).await,
            ["Share the work"]
        );

        let AtWork {
            mut harness, task, ..
        } = at_work;
        harness.stop().await;
        harness.restart();
        let entries = history(&harness.client().await, task.id).await.unwrap();
        assert_eq!(row_of(&entries, "toolu_s"), Some(row));
    }
}

/// How a fake on `harness` reports Concierge's `start_agent` as the call
/// `call-1` with `arguments`, and its result once `release` exists: the shell
/// it runs within its turn.
fn shell_calling(harness: TaskHarness, arguments: &Value, release: &str) -> (&'static str, String) {
    match harness {
        TaskHarness::Codex => (
            "codex-calls",
            format!(
                r#"item='"type":"mcpToolCall","id":"call-1","server":"concierge-agents","tool":"start_agent","arguments":{arguments}'
printf '{{"method":"item/started","params":{{"threadId":"%s","turnId":"%s","item":{{%s,"status":"inProgress"}}}}}}\n' "$thread" "$turn" "$item"
{release}
printf '{{"method":"item/completed","params":{{"threadId":"%s","turnId":"%s","item":{{%s,"status":"completed","result":{{"content":[{{"type":"text","text":"Started"}}]}}}}}}}}\n' "$thread" "$turn" "$item"
"#
            ),
        ),
        TaskHarness::Pi => (
            "pi-calls",
            format!(
                r#"tool='"toolCallId":"call-1","toolName":"mcp__concierge_agents__start_agent"'
printf '{{"type":"tool_execution_start",%s,"args":%s}}\n' "$tool" '{arguments}'
{release}
printf '{{"type":"tool_execution_end",%s,"result":{{"content":[{{"type":"text","text":"Started"}}],"details":{{}}}},"isError":false}}\n' "$tool"
"#
            ),
        ),
        TaskHarness::Muse => (
            "muse-calls",
            format!(
                r#"item=$(jq -cn --argjson args '{arguments}' '{{itemId:"call-1",kind:"toolCall",tool:"mcp__concierge-agents__start_agent",args:($args|tostring)}}')
notify item/started "$(printf '%s' "$ids" | jq -c --argjson item "$item" '. + {{item:$item}}')"
{release}
notify item/completed "$(printf '%s' "$ids" | jq -c --argjson item "$item" '. + {{item:($item + {{status:"completed",visibleOutput:"Started"}})}}')"
"#
            ),
        ),
        TaskHarness::ClaudeCode => panic!("its calls are in its scenario"),
    }
}

/// What the last Harness on `on` was given to reach the tools.
fn tools_of(harness: &Harness, on: TaskHarness) -> Tools {
    let given_url = |line: &Value| {
        line.pointer("/params/config/mcp_servers/concierge-agents/url")
            .cloned()
    };
    match on {
        TaskHarness::ClaudeCode => Tools::of_claude(harness),
        TaskHarness::Codex => {
            let url = harness
                .codex_stdin()
                .iter()
                .rev()
                .find_map(given_url)
                .unwrap();
            let token = harness.lines("codex-agents-tokens").pop().unwrap();
            Tools::at(&url, format!("Bearer {token}"))
        }
        TaskHarness::Pi => {
            let servers: Value =
                serde_json::from_str(&harness.pi_mcp_servers().pop().unwrap()).unwrap();
            let server = servers
                .pointer("/mcpServers/concierge-agents")
                .or_else(|| servers.get("concierge-agents"))
                .unwrap_or_else(|| panic!("no server of agents in {servers}"));
            let authorization = server["headers"]["Authorization"].as_str().unwrap();
            Tools::at(&server["url"], authorization.to_owned())
        }
        TaskHarness::Muse => {
            let url = harness
                .lines("muse-stdin")
                .iter()
                .rev()
                .filter_map(|line| serde_json::from_str::<Value>(line).ok())
                .find_map(|line| {
                    line.pointer("/params/config/mcpServers/concierge-agents/url")
                        .cloned()
                })
                .unwrap();
            Tools::at(&url, harness.lines("muse-agents").pop().unwrap())
        }
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_task_on_any_harness_can_start_an_agent_on_another() {
    for on in [TaskHarness::Codex, TaskHarness::Pi, TaskHarness::Muse] {
        let harness = every_harness(&quick());
        let asked = brief(TaskHarness::ClaudeCode, "Check the totals");
        let release = harness.directory.path().join("release-the-call");
        let (file, shell) = shell_calling(on, &asked, &wait_for_file(&release));
        fs::write(harness.directory.path().join(file), shell).unwrap();
        let client = harness.client().await;
        let task = client
            .create_task_on(
                Some(on),
                Some(AccessLevel::FullAccess),
                Some(ApprovalMode::Auto),
                None,
                Vec::new(),
                None,
            )
            .await
            .unwrap();
        let mut subscription = client.subscribe_task(task.id).await.unwrap();
        client
            .send_message(task.id, "Share the work", Vec::new())
            .await
            .unwrap();
        updates_until(&mut subscription, |update| {
            matches!(update, Update::Entry { entry } if format!("{:?}", entry.kind).contains("start_agent"))
        })
        .await;

        let said = tools_of(&harness, on).call("start_agent", &asked).await;

        assert!(said.is_ok(), "{on}: {said:?}");
        updates_until(&mut subscription, runs(&[])).await;
        fs::remove_file(harness.directory.path().join(file)).unwrap();
        fs::write(release, "").unwrap();
        updates_until(&mut subscription, idle).await;
        let entries = history(&client, task.id).await.unwrap();
        let row = row(&entries, "call-1").unwrap();
        assert_eq!(row.harness, TaskHarness::ClaudeCode, "{on}");
        assert_eq!(row.result, Some(("Hello".to_owned(), false)), "{on}");
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_follow_up_goes_on_from_where_the_agent_was_and_has_a_row_of_its_own() {
    let asked = brief(TaskHarness::Codex, "Check the totals");
    let more = json!({"agent": "agent-1", "message": "Check them again"});
    let mut at_work = AtWork::with(&[
        ("toolu_s", "start_agent", asked.clone()),
        ("toolu_m", "send_to_agent", more.clone()),
    ])
    .await;
    at_work.tools.call("start_agent", &asked).await.unwrap();
    let wait = json!({"agents": ["agent-1"]});
    let first = at_work.tools.call("wait_for_agents", &wait).await.unwrap();
    assert!(first.contains("agent-1") && first.contains("hi"), "{first}");

    at_work.tools.call("send_to_agent", &more).await.unwrap();

    let second = at_work.tools.call("wait_for_agents", &wait).await.unwrap();
    assert!(second.contains("hi"), "{second}");
    let threads = at_work.harness.codex_threads();
    assert_eq!(threads.len(), 1, "it began another conversation");
    let resumed =
        at_work.harness.codex_stdin().iter().any(|line| {
            line["method"] == "thread/resume" && line["params"]["threadId"] == threads[0]
        });
    assert!(resumed, "{:#?}", at_work.harness.codex_stdin());
    for call in ["toolu_s", "toolu_m"] {
        let row = at_work.row(call).await;
        assert_eq!(row.harness, TaskHarness::Codex);
        assert_eq!(row.description, "Check the totals");
        assert_eq!(row.result, Some(("hi".to_owned(), false)), "{call}");
    }
    // Both answers reached it in the turn, so no message hands them over.
    at_work.turn.open();
    updates_until(&mut at_work.subscription, idle).await;
    assert_eq!(at_work.told(1).await.len(), 1);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_follow_up_to_an_answer_nobody_read_brings_that_answer_along() {
    let asked = brief(TaskHarness::Codex, "Check the totals");
    let more = json!({"agent": "agent-1", "message": "Check them again"});
    let mut at_work = AtWork::with(&[
        ("toolu_s", "start_agent", asked.clone()),
        ("toolu_m", "send_to_agent", more.clone()),
    ])
    .await;
    at_work.tools.call("start_agent", &asked).await.unwrap();
    at_work.until_running(&[]).await;

    let said = at_work.tools.call("send_to_agent", &more).await.unwrap();

    assert!(said.starts_with("agent-1 works on Codex"), "{said}");
    assert!(
        said.contains("From before your last message to it: agent-1") && said.ends_with("hi"),
        "{said}"
    );
    // It is told once: the turn's end hands over the second answer alone.
    at_work.until_running(&[]).await;
    at_work.turn.open();
    let told = at_work.told(2).await;
    assert_eq!(told[1].matches("agent-1").count(), 1, "{told:?}");
}

/// Whether `line`, which a Harness read, hands it how agents ended.
fn hands_over(line: &Value) -> bool {
    line.to_string().contains("This message is from Concierge")
}

#[tokio::test(flavor = "multi_thread")]
async fn a_follow_up_never_runs_beside_what_is_left_of_the_agent() {
    let asked = brief(TaskHarness::ClaudeCode, "Read the receipts");
    let first = json!({"agent": "agent-1", "message": "Read them again"});
    let second = json!({"agent": "agent-1", "message": "Read them once more"});
    let mut at_work = AtWork::with(&[
        ("toolu_s", "start_agent", asked.clone()),
        ("toolu_1", "send_to_agent", first.clone()),
        ("toolu_2", "send_to_agent", second.clone()),
    ])
    .await;
    // It takes its work, never answers, and doesn't go when it is asked to.
    let stays = at_work.harness.directory.path().join("stays");
    at_work.harness.play(&format!(
        "{}ignore-term\nrun touch '{}'\nrun sleep 600\n",
        never_answers(),
        stays.display()
    ));
    at_work.tools.call("start_agent", &asked).await.unwrap();
    let agent = *at_work.harness.started().last().unwrap();
    eventually(|| stays.exists()).await;
    let stop = json!({"agent": "agent-1"});
    at_work.tools.call("stop_agent", &stop).await.unwrap();
    at_work.harness.play(&never_answers());
    let tools = at_work.tools.clone();
    let waits = tokio::spawn(async move { tools.call("send_to_agent", &first).await });
    at_work.until_running(&["toolu_1"]).await;
    at_work
        .client
        .stop_subagent(at_work.task.id, "toolu_1")
        .await
        .unwrap();
    let refused = waits.await.unwrap().unwrap_err();
    assert!(refused.contains("stopped before it started"), "{refused}");

    at_work.tools.call("send_to_agent", &second).await.unwrap();

    assert!(!alive(agent), "two processes had one session");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_subagent_of_the_harness_can_start_an_agent_after_the_turn() {
    let asked = brief(TaskHarness::Codex, "Check the totals");
    let gate = Gate::new();
    let nested = calls("toolu_n", "start_agent", &asked).replace(
        r#""parent_tool_use_id":null"#,
        r#""parent_tool_use_id":"toolu_a""#,
    );
    let scenario = [
        HANDSHAKE.to_owned(),
        turn_of(&[
            agent_call("toolu_a", "Ask around"),
            subagent_started("a1", "toolu_a"),
            launched("toolu_a", "a1"),
            nested,
        ]),
        gate.wait(),
        answered("toolu_n", "Started", false).replace(
            r#""parent_tool_use_id":null"#,
            r#""parent_tool_use_id":"toolu_a""#,
        ),
        HEARD.to_owned(),
    ]
    .concat();
    let harness = every_harness(&scenario);
    let (client, task, mut subscription) = sent(&harness, ApprovalMode::Auto, "Share it").await;
    updates_until(&mut subscription, |update| {
        matches!(update, Update::TurnFinished { .. })
    })
    .await;
    let tools = Tools::of_claude(&harness);

    let said = tools.call("start_agent", &asked).await.unwrap();

    assert!(said.starts_with("agent-1 works on Codex"), "{said}");
    updates_until(&mut subscription, runs(&["toolu_a"])).await;
    gate.open();
    eventually(|| harness.stdin().iter().any(hands_over)).await;
    let entries = history(&client, task.id).await.unwrap();
    assert_eq!(
        row(&entries, "toolu_n").unwrap().result,
        Some(("hi".to_owned(), false))
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn the_user_can_stop_one_agent_and_the_others_go_on() {
    let first = brief(TaskHarness::ClaudeCode, "Read the receipts");
    let second = brief(TaskHarness::ClaudeCode, "Read the invoices");
    let mut at_work = AtWork::with(&[
        ("toolu_a", "start_agent", first.clone()),
        ("toolu_b", "start_agent", second.clone()),
    ])
    .await;
    at_work.harness.play(&never_answers());
    at_work.tools.call("start_agent", &first).await.unwrap();
    at_work.tools.call("start_agent", &second).await.unwrap();
    at_work.turn.open();
    updates_until(&mut at_work.subscription, |update| {
        matches!(update, Update::TurnFinished { .. })
    })
    .await;
    let [main, a, b] = at_work.harness.started()[..] else {
        panic!("{:?}", at_work.harness.started());
    };

    at_work
        .client
        .stop_subagent(at_work.task.id, "toolu_a")
        .await
        .unwrap();

    at_work.until_running(&["toolu_b"]).await;
    eventually(|| !alive(a)).await;
    assert!(alive(b) && alive(main));
    assert_eq!(at_work.row("toolu_a").await.result, None);
    // Stopping it again changes nothing, and the last one's end is idle.
    for call in ["toolu_a", "toolu_b"] {
        at_work
            .client
            .stop_subagent(at_work.task.id, call)
            .await
            .unwrap();
    }
    updates_until(&mut at_work.subscription, idle).await;
    eventually(|| !alive(b)).await;
    assert!(alive(main), "stopping an agent stopped the Task's own");
    assert_eq!(at_work.told(1).await.len(), 1);
}

#[tokio::test(flavor = "multi_thread")]
async fn stop_ends_every_agent_and_hands_nothing_over() {
    let done = brief(TaskHarness::Codex, "Check the totals");
    let asked = brief(TaskHarness::ClaudeCode, "Read the receipts");
    let gate = Gate::new();
    let scenario = [
        HANDSHAKE.to_owned(),
        turn_of(&[
            calls("toolu_d", "start_agent", &done),
            calls("toolu_a", "start_agent", &asked),
            gate.wait(),
        ]),
    ]
    .concat();
    let harness = every_harness(&scenario);
    let (client, task, mut subscription) = sent(&harness, ApprovalMode::Auto, "Share it").await;
    updates_until(&mut subscription, is_call("toolu_a")).await;
    let tools = Tools::of_claude(&harness);
    harness.play(&never_answers());
    tools.call("start_agent", &done).await.unwrap();
    updates_until(&mut subscription, runs(&[])).await;
    tools.call("start_agent", &asked).await.unwrap();
    updates_until(&mut subscription, runs(&["toolu_a"])).await;
    let agent = *harness.started().last().unwrap();

    client.interrupt(task.id).await.unwrap();

    updates_until(&mut subscription, runs(&[])).await;
    eventually(|| !alive(agent)).await;
    gate.open();
    updates_until(&mut subscription, idle).await;
    let entries = history(&client, task.id).await.unwrap();
    assert_eq!(row(&entries, "toolu_a").unwrap().result, None);
    let told = harness.stdin().iter().any(hands_over);
    assert!(!told, "what the user stopped was handed over");
}

#[tokio::test(flavor = "multi_thread")]
async fn an_answer_isnt_handed_to_a_harness_that_is_being_stopped() {
    let asked = brief(TaskHarness::Codex, "Check the totals");
    let scenario = [
        HANDSHAKE.to_owned(),
        turn_of(&[
            calls("toolu_s", "start_agent", &asked),
            OBEYS_THE_INTERRUPT.to_owned(),
        ]),
        HEARD.to_owned(),
    ]
    .concat();
    let harness = every_harness(&scenario);
    let (client, task, mut subscription) = sent(&harness, ApprovalMode::Auto, "Share it").await;
    updates_until(&mut subscription, is_call("toolu_s")).await;
    let tools = Tools::of_claude(&harness);
    tools.call("start_agent", &asked).await.unwrap();
    updates_until(&mut subscription, runs(&[])).await;

    client.archive(task.id).await.unwrap();

    let told = harness.stdin().iter().any(hands_over);
    assert!(!told, "a Harness on its way out was handed an answer");
}

#[tokio::test(flavor = "multi_thread")]
async fn an_agent_that_fails_says_why_in_its_row_and_to_the_agent_that_started_it() {
    let asked = brief(TaskHarness::Codex, "Check the totals");
    let mut at_work = AtWork::with(&[("toolu_s", "start_agent", asked.clone())]).await;
    fs::write(at_work.harness.directory.path().join("codex-dies"), "").unwrap();

    at_work.tools.call("start_agent", &asked).await.unwrap();
    let told = at_work.tools.call("wait_for_agents", &json!({})).await;

    assert!(
        told.as_ref().is_ok_and(|told| told.contains("failed")),
        "{told:?}"
    );
    let (reason, failed) = at_work.row("toolu_s").await.result.unwrap();
    assert!(failed && reason.contains("Codex stopped"), "{reason}");
    // The Task goes on.
    at_work.turn.open();
    let updates = updates_until(&mut at_work.subscription, idle).await;
    assert!(updates.iter().any(|update| matches!(
        update,
        Update::TurnFinished {
            outcome: TurnOutcome::Completed
        }
    )));
}

#[tokio::test(flavor = "multi_thread")]
async fn a_harness_that_isnt_ready_is_refused_with_the_reason() {
    let signed_out = brief(TaskHarness::Codex, "Check the totals");
    let missing = brief(TaskHarness::Pi, "Check the totals");
    let gate = Gate::new();
    let harness = Harness::with(&Fake {
        scenario: &claude_making(&[
            calls("toolu_c", "start_agent", &signed_out),
            calls("toolu_p", "start_agent", &missing),
            gate.wait(),
            answered("toolu_c", "Codex isn't signed in", true),
        ]),
        codex: true,
        ..Fake::default()
    });
    fs::write(harness.directory.path().join("codex-logged-out"), "").unwrap();
    let (client, task, mut subscription) = sent(&harness, ApprovalMode::Auto, "Share it").await;
    updates_until(&mut subscription, is_call("toolu_p")).await;
    let tools = Tools::of_claude(&harness);

    let codex = tools.call("start_agent", &signed_out).await.unwrap_err();
    let pi = tools.call("start_agent", &missing).await.unwrap_err();
    let list = tools.call("list_harnesses", &json!({})).await.unwrap();

    assert!(codex.contains("codex login"), "{codex}");
    assert_eq!(
        pi,
        "Pi isn't installed on this computer. list_harnesses says what is."
    );
    assert!(
        list.contains("- claude-code: Claude Code, this Task's own"),
        "{list}"
    );
    assert!(list.contains("- pi: Pi isn't installed"), "{list}");
    gate.open();
    updates_until(&mut subscription, idle).await;
    // The call's own result says why in the history.
    let entries = history(&client, task.id).await.unwrap();
    let (reason, failed) = row(&entries, "toolu_c").unwrap().result.unwrap();
    assert!(failed && reason.contains("isn't signed in"), "{reason}");
}

/// The prompts that `updates` raised.
fn prompts(updates: &[Update]) -> Vec<&concierge_client::PermissionPrompt> {
    updates
        .iter()
        .filter_map(|update| match update {
            Update::PermissionRequested { prompt } => Some(prompt),
            _ => None,
        })
        .collect()
}

#[tokio::test(flavor = "multi_thread")]
async fn a_prompt_names_the_agent_that_asks_and_its_answer_reaches_no_other() {
    let first = brief(TaskHarness::Pi, "Tidy the receipts");
    let second = brief(TaskHarness::Pi, "Tidy the invoices");
    let mut at_work = AtWork::with(&[
        ("toolu_a", "start_agent", first.clone()),
        ("toolu_b", "start_agent", second.clone()),
    ])
    .await;
    // Both ask with the same id, as the fake numbers its requests.
    fs::write(at_work.harness.directory.path().join("pi-ask"), "").unwrap();
    at_work.tools.call("start_agent", &first).await.unwrap();
    let asked = updates_until(&mut at_work.subscription, |update| {
        matches!(update, Update::PermissionRequested { .. })
    })
    .await;
    at_work.tools.call("start_agent", &second).await.unwrap();
    let asked_too = updates_until(&mut at_work.subscription, |update| {
        matches!(update, Update::PermissionRequested { .. })
    })
    .await;
    let (one, two) = (prompts(&asked)[0], prompts(&asked_too)[0]);
    assert_ne!(one.request, two.request);
    for (prompt, call, description) in [
        (one, "toolu_a", "Tidy the receipts"),
        (two, "toolu_b", "Tidy the invoices"),
    ] {
        let agent = prompt.agent.as_ref().unwrap();
        assert_eq!(agent.call, call);
        assert_eq!(agent.description.as_deref(), Some(description));
        assert_eq!(agent.harness, TaskHarness::Pi);
    }
    // The end of the Task's own turn leaves both waiting.
    at_work.turn.open();
    updates_until(&mut at_work.subscription, |update| {
        matches!(update, Update::TurnFinished { .. })
    })
    .await;
    assert_eq!(at_work.harness.pi_decisions(), Vec::<String>::new());

    let task = at_work.task.id;
    let refuse = PermissionAnswer::Deny { message: None };
    at_work
        .client
        .answer_permission(task, two.request.clone(), refuse)
        .await
        .unwrap();
    at_work.until_running(&["toolu_a"]).await;
    assert_eq!(at_work.harness.pi_decisions(), ["deny"]);
    at_work
        .client
        .answer_permission(task, one.request.clone(), PermissionAnswer::Allow)
        .await
        .unwrap();

    updates_until(&mut at_work.subscription, idle).await;
    assert_eq!(at_work.harness.pi_decisions(), ["deny", "allow"]);
    let notice = at_work.harness.notices.notices().pop();
    assert!(
        notice.is_none_or(|notice| notice.harness == TaskHarness::Pi),
        "a notification named another Harness"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn at_most_four_agents_work_at_once() {
    let briefs: Vec<(String, Value)> = (0..5)
        .map(|index| {
            (
                format!("toolu_{index}"),
                brief(TaskHarness::ClaudeCode, &format!("Part {index}")),
            )
        })
        .collect();
    let made: Vec<(&str, &str, Value)> = briefs
        .iter()
        .map(|(call, asked)| (call.as_str(), "start_agent", asked.clone()))
        .collect();
    let mut at_work = AtWork::with(&made).await;
    at_work.harness.play(&never_answers());
    for (_, asked) in &briefs[..4] {
        at_work.tools.call("start_agent", asked).await.unwrap();
    }

    let fifth = at_work.tools.call("start_agent", &briefs[4].1).await;

    let refusal = fifth.unwrap_err();
    assert!(refusal.contains("wait_for_agents"), "{refusal}");
    at_work
        .tools
        .call("stop_agent", &json!({"agent": "agent-2"}))
        .await
        .unwrap();
    at_work
        .tools
        .call("start_agent", &briefs[4].1)
        .await
        .unwrap();
    at_work
        .until_running(&["toolu_0", "toolu_2", "toolu_3", "toolu_4"])
        .await;
}

/// Changes how the Tasks of `client`'s daemon start agents with `change`.
async fn set_agents(client: &Client, change: impl Fn(AgentSettings) -> AgentSettings) {
    let DefaultsWithModels { defaults, .. } = client.new_task_defaults().await.unwrap();
    client
        .set_new_task_defaults(NewTaskDefaults {
            agents: change(defaults.agents),
            ..defaults
        })
        .await
        .unwrap();
}

#[tokio::test(flavor = "multi_thread")]
async fn without_cross_harness_orchestration_agents_run_on_the_tasks_own_harness_only() {
    let other = brief(TaskHarness::Codex, "Check the totals");
    let own = brief(TaskHarness::ClaudeCode, "Check the totals");
    let gate = Gate::new();
    let scenario = [
        HANDSHAKE.to_owned(),
        turn_of(&[
            calls("toolu_1", "start_agent", &other),
            gate.wait(),
            answered("toolu_1", "Started", false),
        ]),
    ]
    .concat();
    let harness = every_harness(&scenario);
    let (client, task, mut subscription) = sent(&harness, ApprovalMode::Auto, "Share it").await;
    updates_until(&mut subscription, is_call("toolu_1")).await;
    let tools = Tools::of_claude(&harness);

    // A change reaches the next turn, not this one.
    set_agents(&client, |agents| AgentSettings {
        cross_harness: false,
        ..agents
    })
    .await;
    tools.call("start_agent", &other).await.unwrap();
    tools.call("wait_for_agents", &json!({})).await.unwrap();
    let steps = [
        calls("toolu_2", "start_agent", &other),
        calls("toolu_3", "start_agent", &own),
        "sleep 600\n".to_owned(),
    ];
    harness.play(&claude_making(&steps));
    gate.open();
    updates_until(&mut subscription, idle).await;
    client
        .send_message(task.id, "Again", Vec::new())
        .await
        .unwrap();
    updates_until(&mut subscription, is_call("toolu_3")).await;
    let tools = Tools::of_claude(&harness);

    let refused = tools.call("start_agent", &other).await.unwrap_err();
    let list = tools.call("list_harnesses", &json!({})).await.unwrap();
    harness.play(&quick());
    let started = tools.call("start_agent", &own).await;

    assert!(refused.contains("Cross-Harness orchestration"), "{refused}");
    assert!(!list.contains("- codex"), "{list}");
    assert!(started.is_ok(), "{started:?}");
    assert!(
        harness
            .system_prompt()
            .contains("You are an agent in this Task")
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn a_harness_keeps_its_own_subagents_only_while_they_are_switched_on() {
    let harness = every_harness(&quick());
    let (client, task, mut subscription) = sent(&harness, ApprovalMode::Auto, "Hello").await;
    updates_until(&mut subscription, idle).await;
    let withheld = |harness: &Harness| {
        let without = "--disallowed-tools=Agent,Task".to_owned();
        harness.arguments().contains(&without)
    };
    assert!(!withheld(&harness), "{:?}", harness.arguments());

    set_agents(&client, |agents| AgentSettings {
        native: agents.native.with(TaskHarness::ClaudeCode, false),
        ..agents
    })
    .await;
    client
        .send_message(task.id, "Again", Vec::new())
        .await
        .unwrap();
    updates_until(&mut subscription, idle).await;

    assert!(withheld(&harness), "{:?}", harness.arguments());
    assert_eq!(harness.started().len(), 2);
}

#[tokio::test(flavor = "multi_thread")]
async fn an_answer_goes_to_a_harness_that_runs_with_the_settings_of_now() {
    let asked = brief(TaskHarness::ClaudeCode, "Check the totals");
    let mut at_work = AtWork::with(&[("toolu_s", "start_agent", asked.clone())]).await;
    let answers = Gate::new();
    at_work
        .harness
        .play(&format!("{HANDSHAKE}{}", turn_of(&[answers.wait()])));
    at_work.tools.call("start_agent", &asked).await.unwrap();
    at_work.turn.open();
    updates_until(&mut at_work.subscription, |update| {
        matches!(update, Update::TurnFinished { .. })
    })
    .await;
    at_work.harness.play(&claude_making(&[]));
    set_agents(&at_work.client, |agents| AgentSettings {
        cross_harness: false,
        ..agents
    })
    .await;

    answers.open();

    let told = at_work.told(2).await;
    assert!(told[1].contains("agent-1"), "{told:?}");
    updates_until(&mut at_work.subscription, idle).await;
    assert_eq!(at_work.harness.started().len(), 3);
    let prompt = at_work.harness.system_prompt();
    assert!(
        prompt.contains("the user turned the other Harnesses off"),
        "{prompt}"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn a_restart_waits_for_agents_and_for_their_answers_to_be_handed_over() {
    let asked = brief(TaskHarness::ClaudeCode, "Check the totals");
    let mut at_work = AtWork::with(&[("toolu_s", "start_agent", asked.clone())]).await;
    let answers = Gate::new();
    at_work
        .harness
        .play(&format!("{HANDSHAKE}{}", turn_of(&[answers.wait()])));
    at_work.tools.call("start_agent", &asked).await.unwrap();
    at_work.turn.open();
    updates_until(&mut at_work.subscription, |update| {
        matches!(update, Update::TurnFinished { .. })
    })
    .await;

    let waiting = at_work.client.restart_daemon(false).await.unwrap();

    assert_eq!(waiting, 1);
    let listed = at_work.client.list_tasks(false).await.unwrap();
    assert_eq!(listed[0].status, TaskStatus::Working);
    answers.open();
    at_work.harness.daemon().restart_due().await;
    let told = at_work.told(2).await;
    assert!(told[1].contains("agent-1"), "{told:?}");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_launchs_token_reaches_its_own_task_and_ends_with_it() {
    let asked = brief(TaskHarness::Codex, "Check the totals");
    let mut at_work = AtWork::with(&[("toolu_s", "start_agent", asked)]).await;
    let list = json!({"jsonrpc": "2.0", "id": 1, "method": "tools/list"});
    assert_eq!(at_work.tools.post(&list).await.0, 200);

    at_work.turn.open();
    updates_until(&mut at_work.subscription, idle).await;
    at_work.client.archive(at_work.task.id).await.unwrap();

    let tools = at_work.tools.clone();
    crate::support::until("the token to end", || async {
        (tools.post(&list).await.0 == 401).then_some(())
    })
    .await;
}
