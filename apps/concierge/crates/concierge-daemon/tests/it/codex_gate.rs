//! Codex's `PreToolUse` hook (ADR 0299): the fake `codex` runs the hook the
//! daemon gave its thread, as Codex does, and for the same call asks as Codex
//! would.

#![expect(
    clippy::unwrap_used,
    reason = "the helpers outside #[test] functions fail the test on a broken fixture"
)]

use std::fs;

use concierge_client::{
    Client, PermissionAnswer, PermissionPrompt, TaskSubscription, TurnOutcome, Update,
};
use concierge_core::{AccessLevel, ApprovalMode, AskReason, Harness as TaskHarness, TaskId};
use serde_json::{Value, json};

use crate::approval::asked;
use crate::support::{Fake, HANDSHAKE, Harness, codex_task, turn, turn_finished, updates_until};

/// The user saying no.
const DENY: PermissionAnswer = PermissionAnswer::Deny { message: None };
/// Every Access level.
const LEVELS: [AccessLevel; 4] = [
    AccessLevel::Sandboxed,
    AccessLevel::FolderAccess,
    AccessLevel::HomeAccess,
    AccessLevel::FullAccess,
];

/// A Machine with a ready `codex`.
fn with_codex() -> Harness {
    Harness::with(&Fake {
        scenario: HANDSHAKE,
        codex: true,
        sandbox: true,
        ..Fake::default()
    })
}

/// A Codex Task at `level` in `mode` whose turn runs `calls`, sent its first
/// message.
async fn codex_chat(
    harness: &Harness,
    level: AccessLevel,
    mode: ApprovalMode,
    calls: &[String],
) -> (Client, TaskId, TaskSubscription) {
    fs::write(harness.directory.path().join("codex-calls"), calls.concat()).unwrap();
    let client = harness.client().await;
    let task = client
        .create_task_on(
            Some(TaskHarness::Codex),
            Some(level),
            Some(mode),
            None,
            Vec::new(),
            Some(Vec::new()),
        )
        .await
        .unwrap()
        .id;
    let subscription = client.subscribe_task(task).await.unwrap();
    client.send_message(task, "go", Vec::new()).await.unwrap();
    (client, task, subscription)
}

/// The hook's run for a call of `tool` with `input`, recorded as `label`.
fn hook(label: &str, tool: &str, input: &Value) -> String {
    format!("hook_call {label} {tool} call-{label} '{input}'\n")
}

/// Codex's `item/started` for `item`, in the turn that runs.
fn started(item: &Value) -> String {
    let item = item.to_string().replace('"', "\\\"");
    format!(
        "printf '%s\\n' \"{{\\\"method\\\":\\\"item/started\\\",\\\"params\\\":{{\\\"threadId\\\":\\\"$thread\\\",\\\"turnId\\\":\\\"$turn\\\",\\\"item\\\":{item}}}}}\"\n"
    )
}

/// Codex's server request `id` for `method` about the thread, with `params`
/// beside its id.
fn request(id: u32, method: &str, params: &Value) -> String {
    let params = params.to_string().replace('"', "\\\"");
    let fields = params.strip_prefix('{').unwrap_or(&params);
    format!("ask_call {id} {method} \"{{\\\"threadId\\\":\\\"$thread\\\",{fields}\"\n")
}

/// Codex asking, as request `id`, to run `script`, which holds no quote, for
/// the call `call-{label}`.
fn command_approval(id: u32, label: &str, script: &str) -> String {
    let params = json!({
        "itemId": format!("call-{label}"),
        "command": format!("/bin/zsh -lc '{script}'"),
    });
    request(id, "item/commandExecution/requestApproval", &params)
}

/// How the hook recorded as `label` ended: its exit status and what it said
/// on stderr.
fn hooked(harness: &Harness, label: &str) -> (i32, String) {
    (
        recorded(harness, label, "status").parse().unwrap(),
        recorded(harness, label, "err"),
    )
}

/// What the run of the hook `label` left in its file ending in `end`.
fn recorded(harness: &Harness, label: &str, end: &str) -> String {
    let file = harness.directory.path().join(format!("hook-{label}.{end}"));
    fs::read_to_string(file).unwrap().trim().to_owned()
}

/// What the server request `id` was answered.
fn answer(harness: &Harness, id: u32) -> Value {
    harness
        .codex_stdin()
        .into_iter()
        .find(|line| line["id"] == json!(id) && line.get("result").is_some())
        .unwrap()["result"]
        .clone()
}

/// The next prompt, answered with `decision`.
async fn answers(
    client: &Client,
    task: TaskId,
    subscription: &mut TaskSubscription,
    decision: PermissionAnswer,
) -> PermissionPrompt {
    let updates = updates_until(subscription, |update| {
        matches!(
            update,
            Update::PermissionRequested { .. } | Update::TurnFinished { .. }
        )
    })
    .await;
    let Some(Update::PermissionRequested { prompt }) = updates.last().cloned() else {
        panic!("the turn ended without a prompt: {updates:?}");
    };
    client
        .answer_permission(task, &prompt.request, decision)
        .await
        .unwrap();
    prompt
}

/// Every further prompt of the turn, once it ended.
async fn later_prompts(subscription: &mut TaskSubscription) -> Vec<PermissionPrompt> {
    let updates = updates_until(subscription, turn_finished).await;
    asked(&updates).into_iter().cloned().collect()
}

/// What the tool of `prompt` was given.
fn input(prompt: &PermissionPrompt) -> Value {
    serde_json::from_str(&prompt.input).unwrap()
}

/// A command's input as the hook gets it.
fn bash(command: &str) -> Value {
    json!({"command": command})
}

#[tokio::test(flavor = "multi_thread")]
async fn in_ask_a_command_your_rules_allow_is_asked_about_at_the_hook() {
    for level in LEVELS {
        let harness = with_codex();
        let calls = [
            hook("1", "Bash", &bash("ls")),
            hook("2", "Bash", &bash("pwd")),
        ];
        let (client, task, mut subscription) =
            codex_chat(&harness, level, ApprovalMode::Ask, &calls).await;

        let first = answers(&client, task, &mut subscription, PermissionAnswer::Allow).await;
        let second = answers(&client, task, &mut subscription, DENY).await;

        assert_eq!(
            (first.tool.as_str(), second.tool.as_str()),
            ("Bash", "Bash")
        );
        assert_eq!(later_prompts(&mut subscription).await, [], "{level:?}");
        assert_eq!(hooked(&harness, "1").0, 0, "{level:?}");
        let (status, said) = hooked(&harness, "2");
        assert_eq!(status, 2, "{level:?}");
        assert_ne!(said, "");
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn never_ask_at_sandboxed_refuses_every_command_and_auto_asks_about_it() {
    let harness = with_codex();
    let calls = [hook("1", "Bash", &bash("ls"))];
    let (_client, _task, mut subscription) = codex_chat(
        &harness,
        AccessLevel::Sandboxed,
        ApprovalMode::NeverAsk,
        &calls,
    )
    .await;

    assert_eq!(later_prompts(&mut subscription).await, []);
    assert_eq!(hooked(&harness, "1").0, 2);

    let harness = with_codex();
    let (client, task, mut subscription) =
        codex_chat(&harness, AccessLevel::Sandboxed, ApprovalMode::Auto, &calls).await;
    answers(&client, task, &mut subscription, PermissionAnswer::Allow).await;
    assert_eq!(later_prompts(&mut subscription).await, []);
    assert_eq!(hooked(&harness, "1").0, 0);
}

#[tokio::test(flavor = "multi_thread")]
async fn inside_the_level_auto_asks_about_a_delete_alone_and_never_ask_about_nothing() {
    for level in &LEVELS[1..] {
        let calls = [
            hook("1", "Bash", &bash("ls")),
            hook("2", "Bash", &bash("rm -rf /etc/hosts.d")),
        ];
        let harness = with_codex();
        let (client, task, mut subscription) =
            codex_chat(&harness, *level, ApprovalMode::Auto, &calls).await;
        let prompt = answers(&client, task, &mut subscription, DENY).await;
        assert_eq!(input(&prompt), bash("rm -rf /etc/hosts.d"), "{level:?}");
        assert_eq!(later_prompts(&mut subscription).await, []);
        assert_eq!((hooked(&harness, "1").0, hooked(&harness, "2").0), (0, 2));

        let harness = with_codex();
        let (_client, _task, mut subscription) =
            codex_chat(&harness, *level, ApprovalMode::NeverAsk, &calls).await;
        assert_eq!(later_prompts(&mut subscription).await, []);
        assert_eq!((hooked(&harness, "1").0, hooked(&harness, "2").0), (0, 0));
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_command_judged_at_the_hook_is_not_asked_about_again_by_codexs_request() {
    let harness = with_codex();
    let calls = [
        hook(
            "1",
            "Bash",
            &json!({"command": "ls -la", "workdir": "/tmp"}),
        ),
        command_approval(101, "1", "ls -la"),
    ];
    let (client, task, mut subscription) =
        codex_chat(&harness, AccessLevel::FullAccess, ApprovalMode::Ask, &calls).await;

    answers(&client, task, &mut subscription, PermissionAnswer::Allow).await;

    assert_eq!(later_prompts(&mut subscription).await, []);
    assert_eq!(answer(&harness, 101), json!({"decision": "accept"}));
}

#[tokio::test(flavor = "multi_thread")]
async fn another_command_under_a_judged_calls_id_is_asked_about() {
    let harness = with_codex();
    let calls = [
        hook("1", "Bash", &bash("ls")),
        command_approval(101, "1", "curl example.com"),
    ];
    let (client, task, mut subscription) =
        codex_chat(&harness, AccessLevel::FullAccess, ApprovalMode::Ask, &calls).await;

    answers(&client, task, &mut subscription, PermissionAnswer::Allow).await;
    let second = answers(&client, task, &mut subscription, DENY).await;

    assert_eq!(input(&second), bash("curl example.com"));
    assert_eq!(answer(&harness, 101), json!({"decision": "decline"}));
}

#[tokio::test(flavor = "multi_thread")]
async fn a_patch_and_an_mcp_call_get_one_card_each() {
    let harness = with_codex();
    let change = json!({"path": "/tmp/a.md", "kind": {"type": "add"}, "diff": "a"});
    let calls = [
        started(
            &json!({"type": "fileChange", "id": "patch", "status": "inProgress", "changes": [change]}),
        ),
        request(
            101,
            "item/fileChange/requestApproval",
            &json!({"itemId": "patch"}),
        ),
        hook("2", "mcp__linear__search", &json!({"query": "a"})),
        started(
            &json!({"type": "mcpToolCall", "id": "call-2", "server": "linear", "tool": "search", "status": "inProgress", "arguments": {"query": "a"}}),
        ),
        request(
            102,
            "mcpServer/elicitation/request",
            &json!({"serverName": "linear", "message": "Allow?", "_meta": {"codex_approval_kind": "mcp_tool_call", "tool_name": "search", "tool_params": {"query": "a"}}}),
        ),
    ];
    let (client, task, mut subscription) =
        codex_chat(&harness, AccessLevel::FullAccess, ApprovalMode::Ask, &calls).await;

    let patch = answers(&client, task, &mut subscription, PermissionAnswer::Allow).await;
    let mcp = answers(&client, task, &mut subscription, PermissionAnswer::Allow).await;

    assert_eq!(
        (patch.tool.as_str(), mcp.tool.as_str()),
        ("Write", "mcp__linear__search")
    );
    assert_eq!(later_prompts(&mut subscription).await, []);
    assert_eq!(hooked(&harness, "2").0, 0);
}

/// A turn that runs the patch of `changes` from a shell command: the hook
/// judges the command as `call-1`, and Codex then asks, as request 101,
/// about the patch under the same call id.
fn patch_from_the_shell(changes: &[Value]) -> [String; 3] {
    [
        hook("1", "Bash", &bash("apply_patch p")),
        started(
            &json!({"type": "fileChange", "id": "call-1", "status": "inProgress", "changes": changes}),
        ),
        request(
            101,
            "item/fileChange/requestApproval",
            &json!({"itemId": "call-1"}),
        ),
    ]
}

#[tokio::test(flavor = "multi_thread")]
async fn a_patch_run_as_a_shell_command_is_asked_about_once() {
    let harness = with_codex();
    let changes = ["/tmp/a.md", "/tmp/b.md"]
        .map(|path| json!({"path": path, "kind": {"type": "add"}, "diff": "a"}));
    let calls = patch_from_the_shell(&changes);
    let (client, task, mut subscription) =
        codex_chat(&harness, AccessLevel::FullAccess, ApprovalMode::Ask, &calls).await;

    let command = answers(&client, task, &mut subscription, PermissionAnswer::Allow).await;

    assert_eq!(command.tool, "Bash");
    assert_eq!(later_prompts(&mut subscription).await, []);
    assert_eq!(answer(&harness, 101), json!({"decision": "accept"}));
}

#[tokio::test(flavor = "multi_thread")]
async fn a_patch_that_deletes_is_asked_about_when_its_command_went_ahead_unasked() {
    let harness = with_codex();
    let change = json!({"path": "/tmp/a.md", "kind": {"type": "delete"}, "diff": "a"});
    let calls = patch_from_the_shell(&[change]);
    let (client, task, mut subscription) = codex_chat(
        &harness,
        AccessLevel::FullAccess,
        ApprovalMode::Auto,
        &calls,
    )
    .await;

    let delete = answers(&client, task, &mut subscription, PermissionAnswer::Allow).await;

    assert_eq!(delete.why, AskReason::PermanentDelete);
    assert_eq!(later_prompts(&mut subscription).await, []);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_patch_that_deletes_is_asked_about_when_a_mode_switch_let_its_command_go() {
    let harness = with_codex();
    let change = json!({"path": "/tmp/a.md", "kind": {"type": "delete"}, "diff": "a"});
    let calls = patch_from_the_shell(&[change]);
    let (client, task, mut subscription) =
        codex_chat(&harness, AccessLevel::FullAccess, ApprovalMode::Ask, &calls).await;
    updates_until(&mut subscription, |update| {
        matches!(update, Update::PermissionRequested { .. })
    })
    .await;

    client
        .set_approval_mode(task, ApprovalMode::Auto)
        .await
        .unwrap();
    let delete = answers(&client, task, &mut subscription, PermissionAnswer::Allow).await;

    assert_eq!(delete.why, AskReason::PermanentDelete);
    assert_eq!(later_prompts(&mut subscription).await, []);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_hook_call_with_no_command_to_read_is_refused_unasked() {
    let harness = with_codex();
    let calls = [hook("1", "Bash", &json!({"cmd": "ls"}))];
    let (_client, _task, mut subscription) = codex_chat(
        &harness,
        AccessLevel::FullAccess,
        ApprovalMode::NeverAsk,
        &calls,
    )
    .await;

    assert_eq!(later_prompts(&mut subscription).await, []);
    assert_eq!(hooked(&harness, "1").0, 2);
}

/// Whether Codex was asked to start a turn.
fn turn_started(harness: &Harness) -> bool {
    harness
        .codex_stdin()
        .iter()
        .any(|line| line["method"] == "turn/start")
}

#[tokio::test(flavor = "multi_thread")]
async fn a_codex_too_old_fails_a_new_task_and_a_resumed_one_before_a_message_is_sent() {
    let too_old = "Codex 0.165.0 can’t verify the tool approval hook. Update Codex to 0.166.0 \
                   or later and send your message again.";
    let failed = TurnOutcome::Failed {
        message: too_old.to_owned(),
    };
    let harness = with_codex();
    let version = harness.directory.path().join("codex-version");
    fs::write(&version, "codex-cli 0.165.0").unwrap();
    let client = harness.client().await;
    let task = codex_task(&client).await;

    assert_eq!(turn(&client, task.id, "hello").await, failed);
    assert_eq!(harness.codex_threads(), Vec::<String>::new());
    assert!(!turn_started(&harness));

    let mut harness = with_codex();
    let client = harness.client().await;
    let task = codex_task(&client).await;
    assert_eq!(
        turn(&client, task.id, "hello").await,
        TurnOutcome::Completed
    );
    harness.stop().await;
    fs::write(
        harness.directory.path().join("codex-version"),
        "codex-cli 0.165.0",
    )
    .unwrap();
    fs::write(harness.directory.path().join("codex-stdin"), "").unwrap();
    harness.restart();
    let client = harness.client().await;

    assert_eq!(turn(&client, task.id, "again").await, failed);
    assert!(
        harness
            .codex_stdin()
            .iter()
            .all(|line| line["method"] != "thread/resume" && line["method"] != "turn/start")
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn a_codex_that_does_not_report_the_hook_fails_before_a_message_is_sent() {
    for listed in [
        r#"{"data":[]}"#,
        r#"{"data":[{"hooks":[{"key":"/<session-flags>/config.toml:pre_tool_use:0:0","matcher":"^(Bash|mcp__.*)$","enabled":true,"trustStatus":"untrusted"}]}]}"#,
    ] {
        let harness = with_codex();
        fs::write(harness.directory.path().join("codex-hooks"), listed).unwrap();
        let client = harness.client().await;
        let task = codex_task(&client).await;

        let outcome = turn(&client, task.id, "hello").await;

        let TurnOutcome::Failed { message } = outcome else {
            panic!("not a failure: {outcome:?}");
        };
        assert!(
            message.contains("0.166.0 or later is required"),
            "{message}"
        );
        assert!(!message.contains("Ensemblr"), "{message}");
        assert!(!turn_started(&harness));
    }
}
