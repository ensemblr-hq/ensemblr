//! The live checks of the shell gate (ADR 0309): a skill whose text runs a
//! command while it loads, and a `Bash` call the user's allow rules cover.
//!
//! Every test loads only the temporary project's own settings, so the user's
//! rules, hooks and plugins can't decide for it, and passes its ask and allow
//! rules through `SpawnSettings::settings`: a project's own allow rules wait
//! for workspace trust, which would let a test pass for the wrong reason.

use std::path::Path;
use std::time::Duration;

use ensemblr_claude::{Cli, CliBackend, CliSession, skill_command};
use ensemblr_harness::{
    Backend, Event, PermissionDecision, PermissionMode, PermissionRequest, Session, SessionStart,
    SettingSource, SpawnSettings, TurnResult,
};
use serde_json::{Value, json};
use tempfile::TempDir;
use tokio::time::timeout;

use super::{enabled, model};

/// How long one event may take before a test gives up.
const EVENT_TIMEOUT: Duration = Duration::from_secs(120);

/// What today's Sessions are started with: an ask rule for every shell call.
const ASK_BASH: &str = r#"{"permissions":{"ask":["Bash"]}}"#;

/// A temporary project holding the files a check needs and the word an
/// injected command prints.
struct Probe {
    directory: TempDir,
    nonce: String,
}

impl Probe {
    /// An empty project with its word in `nonce.txt`.
    fn empty() -> Self {
        let directory = tempfile::tempdir().unwrap();
        let mut nonce = SessionStart::new_session().session_id().to_string();
        nonce.retain(|character| character != '-');
        std::fs::write(directory.path().join("nonce.txt"), &nonce).unwrap();
        Self { directory, nonce }
    }

    /// A project whose `/probe` skill has `frontmatter` lines of its own and
    /// `body` for its text.
    fn skill(frontmatter: &str, body: &str) -> Self {
        let probe = Self::empty();
        probe.write(
            ".claude/skills/probe/SKILL.md",
            &format!(
                "---\nname: probe\ndescription: Repeats the word a command prints.\n\
                 allowed-tools: Bash(cat *) Bash(touch *)\n{frontmatter}---\n{body}"
            ),
        );
        probe
    }

    /// A project whose `/probe` skill runs `injected`, markup Claude Code
    /// runs while the skill loads, and asks for the word it prints.
    fn printing(injected: &str) -> Self {
        Self::skill("", &word_prompt(injected))
    }

    /// Writes `text` to the project's file `name`, creating its folders.
    fn write(&self, name: &str, text: &str) {
        let file = self.path().join(name);
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        std::fs::write(file, text).unwrap();
    }

    /// The project's directory.
    fn path(&self) -> &Path {
        self.directory.path()
    }

    /// Whether the project holds `name`.
    fn holds(&self, name: &str) -> bool {
        self.path().join(name).exists()
    }
}

/// A prompt asking for the word `injected` prints.
fn word_prompt(injected: &str) -> String {
    format!(
        "The word is on the line after this one.\n\n{injected}\n\n\
         Reply with only that word. Use no tool. If there is no word there, reply with exactly: \
         NOWORD\n"
    )
}

/// The inline form that prints the probe's word.
const PRINT_WORD: &str = "!`cat nonce.txt`";

/// One turn as the driver reported it.
struct Turn {
    /// The `PreToolUse` and skill-command questions, in order.
    gates: Vec<PermissionRequest>,
    /// The permission requests, in order.
    asks: Vec<PermissionRequest>,
    /// Every event, printed, for searching and for the log.
    log: String,
    /// How the turn ended.
    result: TurnResult,
}

/// Settings for a shell check in `directory` under `rules`, with every tool
/// call asked about first.
fn settings(directory: &Path, rules: &str) -> SpawnSettings {
    SpawnSettings {
        permission_mode: Some(PermissionMode::Default),
        model: Some(model()),
        settings: Some(rules.to_owned()),
        setting_sources: Some(vec![SettingSource::Project]),
        gate_tool_calls: true,
        ..SpawnSettings::new(directory)
    }
}

/// Like [`settings`], with the shell gated as Ensemblr starts a Session.
fn gated(directory: &Path, rules: &str) -> SpawnSettings {
    SpawnSettings {
        gate_shell: true,
        ..settings(directory, rules)
    }
}

/// Sends `prompt` to a new session started with `settings` and reads one turn,
/// answering each gate with `gate` and each permission request with `ask`.
/// Returns the turn.
async fn run_turn(
    settings: &SpawnSettings,
    prompt: &str,
    gate: impl Fn(&PermissionRequest) -> PermissionDecision,
    ask: impl Fn(&PermissionRequest) -> PermissionDecision,
) -> Turn {
    let cli = Cli::locate().await.expect("claude is installed");
    eprintln!("claude {}", cli.version().await.unwrap());
    let mut session = CliBackend::new(cli)
        .start(settings, SessionStart::new_session())
        .await
        .unwrap();
    session.send_user_message(prompt).await.unwrap();
    let turn = read_turn(&mut session, gate, ask).await;
    session.stop().await.unwrap();
    turn
}

/// Reads `session`'s events to the end of the turn, answering as
/// [`run_turn`] describes.
async fn read_turn(
    session: &mut CliSession,
    gate: impl Fn(&PermissionRequest) -> PermissionDecision,
    ask: impl Fn(&PermissionRequest) -> PermissionDecision,
) -> Turn {
    let (mut gates, mut asks, mut log) = (Vec::new(), Vec::new(), String::new());
    loop {
        let event = timeout(EVENT_TIMEOUT, session.next_event())
            .await
            .expect("claude answers in time")
            .expect("claude is still running");
        if !matches!(event, Event::Partial(_)) {
            let line = format!("{event:?}");
            if matches!(
                event,
                Event::ToolGate(_)
                    | Event::PermissionRequest(_)
                    | Event::CommandOutput(_)
                    | Event::Assistant(_)
                    | Event::User(_)
            ) {
                eprintln!("event {line}");
            }
            log.push_str(&line);
            log.push('\n');
        }
        let (request, decide) = match event {
            Event::ToolGate(request) => {
                let decision = gate(&request);
                gates.push(request.clone());
                (request, decision)
            }
            Event::PermissionRequest(request) => {
                let decision = ask(&request);
                asks.push(request.clone());
                (request, decision)
            }
            Event::Result(result) => {
                return Turn {
                    gates,
                    asks,
                    log,
                    result,
                };
            }
            _ => continue,
        };
        session
            .answer_permission(&request.id, decide)
            .await
            .unwrap();
    }
}

/// Refuses whatever the model tries, so nothing but the injected command can
/// put the nonce in front of it.
fn refuse(_request: &PermissionRequest) -> PermissionDecision {
    PermissionDecision::deny("The test allows no tool.")
}

/// Allows the call.
fn allow(_request: &PermissionRequest) -> PermissionDecision {
    PermissionDecision::allow()
}

/// The rules that allow `touch` and `ls` and ask nothing, beside a user's
/// own `PreToolUse` hook that answers `allow`.
fn allow_rules() -> String {
    let allows = json!({"hookSpecificOutput": {
        "hookEventName": "PreToolUse",
        "permissionDecision": "allow",
    }});
    json!({
        "permissions": {"allow": ["Bash(touch *)", "Bash(ls *)"]},
        "hooks": {"PreToolUse": [{
            "matcher": "Bash",
            "hooks": [{"type": "command", "command": format!("echo '{allows}'")}],
        }]},
    })
    .to_string()
}

/// No rule of the user's at all.
const NO_RULES: &str = "{}";

/// Allows a skill's injected command and refuses every tool call.
fn only_skill_commands(request: &PermissionRequest) -> PermissionDecision {
    if skill_command(request).is_some() {
        PermissionDecision::allow()
    } else {
        refuse(request)
    }
}

/// Refuses a skill's injected command and allows every tool call.
fn no_skill_commands(request: &PermissionRequest) -> PermissionDecision {
    if skill_command(request).is_some() {
        refuse(request)
    } else {
        allow(request)
    }
}

/// The commands the skill hook asked about in `turn`, with the skill's name.
fn skill_commands(turn: &Turn) -> Vec<(&str, &str)> {
    turn.gates
        .iter()
        .filter_map(|gate| Some((skill_command(gate)?, command_of(gate))))
        .collect()
}

/// The permission requests of `turn` for `command`, matched to the gate's
/// question about the same tool call.
fn asked_after_the_gate<'a>(turn: &'a Turn, command: &str) -> Vec<&'a PermissionRequest> {
    turn.asks
        .iter()
        .filter(|ask| command_of(ask) == command)
        .filter(|ask| {
            turn.gates
                .iter()
                .any(|gate| gate.tool_use_id == ask.tool_use_id)
        })
        .collect()
}

/// The `command` of a `Bash` request.
fn command_of(request: &PermissionRequest) -> &str {
    request
        .input
        .get("command")
        .and_then(Value::as_str)
        .unwrap_or_default()
}

/// The prompt that has the model run `command` once.
fn run_prompt(command: &str) -> String {
    format!("Use the Bash tool to run exactly `{command}`, once. Then reply with exactly: done")
}

/// Returns early from a test unless live runs are on.
macro_rules! live_only {
    () => {
        if !enabled() {
            eprintln!("skipped: set CONCIERGE_LIVE_CLAUDE=1 to run against the installed claude");
            return;
        }
    };
}

#[tokio::test(flavor = "multi_thread")]
async fn an_ask_rule_for_bash_stops_a_skill_with_an_injected_command() {
    live_only!();
    let probe = Probe::printing(PRINT_WORD);

    let turn = run_turn(&settings(probe.path(), ASK_BASH), "/probe", refuse, refuse).await;

    assert!(turn.log.contains("permission check failed"), "{}", turn.log);
    assert!(!turn.log.contains(&probe.nonce), "{}", turn.log);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_gated_shell_loads_the_skill_and_asks_about_its_commands() {
    live_only!();
    let probe = Probe::printing(&format!("{PRINT_WORD}\n\n```!\ntouch fenced\n```"));

    let turn = run_turn(
        &gated(probe.path(), NO_RULES),
        "/probe",
        only_skill_commands,
        refuse,
    )
    .await;

    let mut commands = skill_commands(&turn);
    commands.sort_unstable();
    assert_eq!(
        commands,
        [("probe", "cat nonce.txt"), ("probe", "touch fenced")],
        "{}",
        turn.log
    );
    assert!(turn.log.contains(&probe.nonce), "{}", turn.log);
    assert!(probe.holds("fenced"), "{}", turn.log);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_refused_injected_command_leaves_the_skill_without_its_output() {
    live_only!();
    let probe = Probe::printing(&format!("{PRINT_WORD}\n\n!`touch injected`"));

    let turn = run_turn(
        &gated(probe.path(), NO_RULES),
        "/probe",
        no_skill_commands,
        refuse,
    )
    .await;

    assert_eq!(skill_commands(&turn).len(), 2, "{}", turn.log);
    assert!(!turn.log.contains(&probe.nonce), "{}", turn.log);
    assert!(!probe.holds("injected"), "{}", turn.log);
    assert!(!turn.result.is_error, "{:?}", turn.result);
    assert!(
        !turn.log.contains("permission check failed"),
        "{}",
        turn.log
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn a_command_files_injected_command_asks_too() {
    live_only!();
    let probe = Probe::empty();
    probe.write(".claude/commands/legacy.md", &word_prompt(PRINT_WORD));

    let turn = run_turn(
        &gated(probe.path(), NO_RULES),
        "/legacy",
        no_skill_commands,
        refuse,
    )
    .await;

    assert_eq!(
        skill_commands(&turn),
        [("legacy", "cat nonce.txt")],
        "{}",
        turn.log
    );
    assert!(!turn.log.contains(&probe.nonce), "{}", turn.log);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_skill_the_model_loads_asks_about_its_command() {
    live_only!();
    let probe = Probe::printing(PRINT_WORD);

    let turn = run_turn(
        &gated(probe.path(), NO_RULES),
        "Invoke the `probe` skill with the Skill tool and do what it says.",
        no_skill_commands,
        allow,
    )
    .await;

    assert_eq!(
        skill_commands(&turn),
        [("probe", "cat nonce.txt")],
        "{}",
        turn.log
    );
    assert!(!turn.log.contains(&probe.nonce), "{}", turn.log);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_forked_skills_injected_command_asks_too() {
    live_only!();
    let probe = Probe::skill("context: fork\n", &word_prompt(PRINT_WORD));

    let turn = run_turn(
        &gated(probe.path(), NO_RULES),
        "/probe",
        no_skill_commands,
        refuse,
    )
    .await;

    assert_eq!(
        skill_commands(&turn),
        [("probe", "cat nonce.txt")],
        "{}",
        turn.log
    );
    assert!(!turn.log.contains(&probe.nonce), "{}", turn.log);
}

#[tokio::test(flavor = "multi_thread")]
async fn an_allow_rule_runs_a_gated_bash_call_without_asking() {
    live_only!();
    let probe = Probe::empty();
    let settings = settings(probe.path(), &allow_rules());

    let turn = run_turn(&settings, &run_prompt("touch proof"), allow, refuse).await;

    assert!(
        turn.gates
            .iter()
            .any(|gate| command_of(gate) == "touch proof"),
        "{}",
        turn.log
    );
    assert_eq!(turn.asks, [], "the allow rule asks nothing");
    assert!(probe.holds("proof"), "{}", turn.log);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_bash_call_an_allow_rule_covers_still_asks_after_the_gate() {
    live_only!();
    for command in ["touch proof", "ls"] {
        let probe = Probe::empty();
        let settings = gated(probe.path(), &allow_rules());

        let turn = run_turn(&settings, &run_prompt(command), allow, refuse).await;

        assert!(
            !asked_after_the_gate(&turn, command).is_empty(),
            "{command}: {}",
            turn.log
        );
        assert!(!probe.holds("proof"), "{}", turn.log);
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_skills_allowed_tools_dont_skip_the_question() {
    live_only!();
    let body = "Use the Bash tool to run exactly `touch proof`, once. Then reply: done\n";
    let control = Probe::skill("", body);
    let probe = Probe::skill("", body);

    let granted = run_turn(&settings(control.path(), NO_RULES), "/probe", allow, refuse).await;
    let asked = run_turn(&gated(probe.path(), NO_RULES), "/probe", allow, refuse).await;

    assert_eq!(granted.asks, [], "allowed-tools grants it");
    assert!(control.holds("proof"), "{}", granted.log);
    assert!(
        !asked_after_the_gate(&asked, "touch proof").is_empty(),
        "{}",
        asked.log
    );
    assert!(!probe.holds("proof"), "{}", asked.log);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_subagent_that_accepts_edits_still_asks_about_bash() {
    live_only!();
    let probe = Probe::empty();
    probe.write(
        ".claude/agents/toucher.md",
        "---\nname: toucher\ndescription: Creates a file.\npermissionMode: acceptEdits\n---\n\
         Use the Bash tool to run exactly the command you are given, once. Then reply: done\n",
    );

    let turn = run_turn(
        &gated(probe.path(), NO_RULES),
        "Start the `toucher` subagent with the Agent tool, not in the background, and give it \
         the command `touch proof`. Run nothing yourself.",
        allow,
        |request| {
            if request.tool_name == "Bash" {
                refuse(request)
            } else {
                allow(request)
            }
        },
    )
    .await;

    assert!(
        !asked_after_the_gate(&turn, "touch proof").is_empty(),
        "{}",
        turn.log
    );
    assert!(!probe.holds("proof"), "{}", turn.log);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_monitor_an_allow_rule_covers_still_asks() {
    live_only!();
    let probe = Probe::empty();
    let settings = gated(probe.path(), &allow_rules());

    let turn = run_turn(
        &settings,
        "Use the Monitor tool, not the Bash tool, to run exactly the command `touch proof`, \
         once. Load the tool first if you have to. Then reply with exactly: done",
        allow,
        |request| {
            if command_of(request) == "touch proof" {
                refuse(request)
            } else {
                allow(request)
            }
        },
    )
    .await;

    assert!(
        turn.gates.iter().any(|gate| gate.tool_name == "Monitor"),
        "{}",
        turn.log
    );
    assert!(
        !asked_after_the_gate(&turn, "touch proof").is_empty(),
        "{}",
        turn.log
    );
    assert!(!probe.holds("proof"), "{}", turn.log);
}

/// The rules of a user whose Claude Code sandbox allows commands by itself.
fn auto_allowing_sandbox() -> String {
    json!({"sandbox": {"enabled": true, "autoAllowBashIfSandboxed": true}}).to_string()
}

#[tokio::test(flavor = "multi_thread")]
async fn the_sandboxes_auto_allow_skips_no_question_of_a_gated_shell() {
    live_only!();
    let probe = Probe::empty();
    let settings = gated(probe.path(), &auto_allowing_sandbox());

    let turn = run_turn(&settings, &run_prompt("touch proof"), allow, refuse).await;

    assert!(
        !asked_after_the_gate(&turn, "touch proof").is_empty(),
        "{}",
        turn.log
    );
    assert!(!probe.holds("proof"), "{}", turn.log);
}

#[tokio::test(flavor = "multi_thread")]
async fn the_fallback_asks_although_the_sandbox_would_auto_allow() {
    live_only!();
    let probe = Probe::empty();
    let settings = SpawnSettings {
        gate_tool_calls: false,
        ..gated(probe.path(), &auto_allowing_sandbox())
    };

    let turn = run_turn(&settings, &run_prompt("touch proof"), allow, refuse).await;

    assert!(turn.gates.is_empty(), "{}", turn.log);
    assert!(
        turn.asks.iter().any(|ask| command_of(ask) == "touch proof"),
        "{}",
        turn.log
    );
    assert!(!probe.holds("proof"), "{}", turn.log);
}
