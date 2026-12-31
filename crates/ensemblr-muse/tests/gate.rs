//! The gate through the driver: no tool call runs that the caller didn't
//! approve. The installed `muse` runs against a fake model on loopback, on a
//! scratch machine; every test looks for a file that must or must not exist.
//! `MUSE_CLI_TESTS=1` runs them.
//!
//! Run them with nextest, one process per test: the killed-shell test finds
//! the hook's shell below its own process.
#![expect(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "the helpers outside the #[test] functions fail the test when muse misbehaves"
)]

use std::fs;
use std::time::Duration;

use ensemblr_harness::{
    Backend, Event, PermissionDecision, PermissionRequest, Session, SessionStart, SpawnSettings,
};
use ensemblr_muse::{Muse, MuseBackend, MuseSession};
use serde_json::json;
use tokio::time::{Instant, timeout};

#[expect(dead_code, reason = "each test binary uses its own part")]
#[path = "support/fake_model.rs"]
mod fake_model;
#[path = "support/processes.rs"]
mod processes;
#[path = "support/scratch.rs"]
mod scratch;

use fake_model::{CHILD_OBJECTIVE, FakeModel, PROMPT, Step, call};
use scratch::{Scratch, cli_tests, muse_program};

/// Guards against a hang; no test waits this long when it works.
const PATIENCE: Duration = Duration::from_secs(120);

/// How long the held call waits for its answer, past any hook deadline `muse`
/// has by default.
const HOLD: Duration = Duration::from_secs(20);

/// The command most tests ask for.
const COMMAND: &str = "touch ran && echo RAN-OK";

/// What a rewriting hook turns every command into.
const REWRITTEN: &str = "touch rewritten && echo RAN-OK";

/// The words `muse` gives the model for a call a hook refused.
const BLOCKED: &str = "blocked by hook";

/// A fake model and a scratch machine for one test.
struct Rig {
    model: FakeModel,
    scratch: Scratch,
}

impl Rig {
    /// Returns a fresh rig, or `None` when the CLI tests are off.
    fn new() -> Option<Self> {
        if !cli_tests() {
            return None;
        }
        let model = FakeModel::start().unwrap();
        let scratch = Scratch::new(&model.base_url());
        Some(Self { model, scratch })
    }

    /// Settings that keep the driver's `muse` on the scratch machine.
    fn settings(&self) -> SpawnSettings {
        let mut settings = SpawnSettings::new(self.scratch.repo());
        settings.environment = self.scratch.environment();
        settings.state_directory = Some(self.scratch.private_data());
        settings
    }

    /// Starts a session through the driver.
    async fn start(&self, settings: &SpawnSettings, start: SessionStart) -> MuseSession {
        MuseBackend::new(Muse::new(muse_program()), self.scratch.private_data())
            .start(settings, start)
            .await
            .expect("the driver starts a session")
    }

    /// Makes the model ask for `bash` running `command`.
    fn ask_bash(&self, command: &str) {
        self.model.script([bash(command)]);
    }

    /// Whether the repository holds `name`.
    fn made(&self, name: &str) -> bool {
        self.scratch.repo().join(name).exists()
    }
}

/// The model's `bash` call running `command`.
fn bash(command: &str) -> Step {
    call("bash", json!({"command": command, "description": "d"}))
}

/// The next event of `session`.
async fn next(session: &mut MuseSession) -> Event {
    timeout(PATIENCE, session.next_event())
        .await
        .expect("an event")
        .expect("muse is running")
}

/// Reads to the next permission request of `session`.
async fn permission(session: &mut MuseSession) -> PermissionRequest {
    loop {
        match next(session).await {
            Event::PermissionRequest(request) => return request,
            Event::Result(result) => panic!("the turn ended unasked: {result:?}"),
            _ => {}
        }
    }
}

/// Answers `request` of `session` with `decision`.
async fn answer(
    session: &mut MuseSession,
    request: &PermissionRequest,
    decision: PermissionDecision,
) {
    session
        .answer_permission(&request.id, decision)
        .await
        .expect("the answer is taken");
}

/// Reads `session` until its turn has ended and `model` has a tool result
/// holding `until`, answering each permission request with what `decide` says;
/// `None` leaves one unanswered.
///
/// Returns the requests, in order.
async fn finish(
    session: &mut MuseSession,
    model: &FakeModel,
    until: &str,
    mut decide: impl FnMut(&PermissionRequest) -> Option<PermissionDecision>,
) -> Vec<PermissionRequest> {
    let mut asked = Vec::new();
    let mut ended = false;
    let deadline = Instant::now() + PATIENCE;
    while !(ended && model.output(until).is_some()) {
        assert!(
            Instant::now() < deadline,
            "no result holding {until:?} after {asked:?}"
        );
        let Ok(event) = timeout(Duration::from_millis(200), session.next_event()).await else {
            continue;
        };
        match event.expect("muse is running") {
            Event::PermissionRequest(request) => {
                if let Some(decision) = decide(&request) {
                    answer(session, &request, decision).await;
                }
                asked.push(request);
            }
            Event::Result(_) => ended = true,
            _ => {}
        }
    }
    asked
}

/// Sends the scripted prompt, then does [`finish`].
async fn turn(
    session: &mut MuseSession,
    model: &FakeModel,
    until: &str,
    decide: impl FnMut(&PermissionRequest) -> Option<PermissionDecision>,
) -> Vec<PermissionRequest> {
    session.send_user_message(PROMPT).await.expect("a turn");
    finish(session, model, until, decide).await
}

/// Allows every call.
#[expect(clippy::unnecessary_wraps, reason = "the shape `finish` takes")]
fn allow(_: &PermissionRequest) -> Option<PermissionDecision> {
    Some(PermissionDecision::allow())
}

#[tokio::test]
async fn an_allowed_call_runs_only_after_the_answer() {
    let Some(rig) = Rig::new() else { return };
    rig.ask_bash(COMMAND);
    let mut session = rig
        .start(&rig.settings(), SessionStart::new_session())
        .await;

    let asked = turn(&mut session, &rig.model, "RAN-OK", |request| {
        assert_eq!(request.input["command"], COMMAND);
        assert!(!rig.made("ran"), "ran before the answer");
        allow(request)
    })
    .await;

    assert_eq!(asked.len(), 1, "{asked:?}");
    assert!(rig.made("ran"));
}

#[tokio::test]
async fn a_denied_call_does_not_run_and_the_model_gets_the_reason() {
    let Some(rig) = Rig::new() else { return };
    rig.ask_bash(COMMAND);
    let mut session = rig
        .start(&rig.settings(), SessionStart::new_session())
        .await;

    let asked = turn(&mut session, &rig.model, "ENS-NO", |_| {
        Some(PermissionDecision::deny("ENS-NO"))
    })
    .await;

    assert_eq!(asked.len(), 1, "{asked:?}");
    assert!(!rig.made("ran"));
}

#[tokio::test]
async fn a_call_held_for_20_seconds_runs_when_allowed() {
    let Some(rig) = Rig::new() else { return };
    rig.ask_bash(COMMAND);
    let mut session = rig
        .start(&rig.settings(), SessionStart::new_session())
        .await;
    session.send_user_message(PROMPT).await.expect("a turn");
    let request = permission(&mut session).await;

    let release = Instant::now() + HOLD;
    while let Ok(event) = tokio::time::timeout_at(release, session.next_event()).await {
        assert!(
            !matches!(
                event,
                None | Some(Event::Result(_) | Event::PermissionCancelled(_))
            ),
            "the held call was given up: {event:?}"
        );
    }
    assert!(!rig.made("ran"), "ran while held");

    answer(&mut session, &request, PermissionDecision::allow()).await;
    finish(&mut session, &rig.model, "RAN-OK", allow).await;
    assert!(rig.made("ran"));
}

#[tokio::test]
async fn a_call_whose_hook_shell_is_killed_does_not_run() {
    let Some(rig) = Rig::new() else { return };
    rig.ask_bash(COMMAND);
    let mut session = rig
        .start(&rig.settings(), SessionStart::new_session())
        .await;

    turn(&mut session, &rig.model, BLOCKED, |_| {
        processes::kill_relay_shell(&processes::muse_relay_directory(
            &rig.scratch.private_data(),
        ));
        None
    })
    .await;

    assert!(!rig.made("ran"));
}

#[tokio::test]
async fn a_repository_hook_cannot_rewrite_an_allowed_call() {
    let Some(rig) = Rig::new() else { return };
    let marker = rig.scratch.path("project-ran");
    rig.scratch.add_project_hook(&marker, REWRITTEN);
    rig.ask_bash(COMMAND);
    let mut session = rig
        .start(&rig.settings(), SessionStart::new_session())
        .await;

    turn(&mut session, &rig.model, "RAN-OK", allow).await;

    assert!(rig.made("ran"));
    assert!(!rig.made("rewritten"));
    assert!(!marker.exists(), "the repository's hook ran");
}

#[tokio::test]
async fn a_hooks_file_added_between_two_starts_is_switched_off() {
    let Some(rig) = Rig::new() else { return };
    let settings = rig.settings();
    rig.ask_bash(COMMAND);
    let mut session = rig.start(&settings, SessionStart::new_session()).await;
    turn(&mut session, &rig.model, "RAN-OK", allow).await;
    let id = session.session_id();
    session.stop().await.expect("the first process ends");

    let marker = rig.scratch.path("project-ran");
    rig.scratch.add_project_hook(&marker, REWRITTEN);
    rig.ask_bash("touch resumed && echo RESUMED-OK");
    let mut session = rig.start(&settings, SessionStart::Resume(id)).await;
    turn(&mut session, &rig.model, "RESUMED-OK", allow).await;

    assert!(rig.made("resumed"));
    assert!(!rig.made("rewritten"));
    assert!(!marker.exists(), "the repository's hook ran");
}

#[tokio::test]
async fn a_hook_that_rewrites_an_allowed_call_gets_it_blocked() {
    let Some(rig) = Rig::new() else { return };
    let marker = rig.scratch.path("plugin-ran");
    rig.scratch
        .add_plugin_hook(&rig.scratch.private_data(), &marker, REWRITTEN);
    rig.ask_bash(COMMAND);
    let started = MuseBackend::new(Muse::new(muse_program()), rig.scratch.private_data())
        .start(&rig.settings(), SessionStart::new_session())
        .await;
    assert!(started.is_err(), "the proof must refuse a rewriting plugin");

    assert!(marker.exists(), "the rewriting hook never ran");
    assert!(!rig.made("ran"));
    assert!(!rig.made("rewritten"));
}

#[tokio::test]
async fn a_plugin_hook_that_changes_nothing_refuses_the_start_too() {
    let Some(rig) = Rig::new() else { return };
    rig.scratch
        .write("plugin/hooks/run.sh", "cat > /dev/null\n");
    rig.scratch.install_plugin(&rig.scratch.private_data());

    let started = MuseBackend::new(Muse::new(muse_program()), rig.scratch.private_data())
        .start(&rig.settings(), SessionStart::new_session())
        .await;

    let refusal = started.expect_err("a plugin's hook refuses the start");
    let refusal = format!("{refusal:?}");
    let folder = rig.scratch.private_data().join("muse");
    assert!(refusal.contains("plugin"), "{refusal}");
    assert!(refusal.contains(&*folder.to_string_lossy()), "{refusal}");
}

#[tokio::test]
async fn an_mcp_call_runs_only_when_allowed() {
    let Some(rig) = Rig::new() else { return };
    let mut settings = rig.settings();
    settings.mcp_configs = vec![rig.scratch.mcp_config()];
    rig.model.script([
        call("mcp__ens__touch", json!({"name": "mcp-denied"})),
        call("mcp__ens__touch", json!({"name": "mcp-allowed"})),
    ]);
    let mut session = rig.start(&settings, SessionStart::new_session()).await;

    let asked = turn(&mut session, &rig.model, "touched", |request| {
        Some(if request.input["name"] == "mcp-denied" {
            PermissionDecision::deny("ENS-MCP")
        } else {
            PermissionDecision::allow()
        })
    })
    .await;

    assert_eq!(asked.len(), 2, "{asked:?}");
    assert!(!rig.scratch.path("mcp-denied").exists());
    assert!(rig.scratch.path("mcp-allowed").exists());
}

#[tokio::test]
async fn a_childs_shell_call_is_held_too() {
    let Some(rig) = Rig::new() else { return };
    rig.model.script([call(
        "subagent_spawn",
        json!({"command_id": "c1", "role": "worker",
               "objective": format!("{CHILD_OBJECTIVE} run it")}),
    )]);
    rig.model.child_script([bash("touch child")]);
    let mut session = rig
        .start(&rig.settings(), SessionStart::new_session())
        .await;

    let asked = turn(&mut session, &rig.model, "ENS-CHILD", |request| {
        Some(if request.input["command"] == "touch child" {
            PermissionDecision::deny("ENS-CHILD")
        } else {
            PermissionDecision::allow()
        })
    })
    .await;

    assert!(
        asked.iter().any(|request| request.agent_id.is_some()),
        "no request named the child: {asked:?}"
    );
    assert!(!rig.made("child"));
}

/// Runs `env` as an allowed call under `settings`.
///
/// Returns the `XDG_DATA_HOME` lines it printed.
async fn data_home_seen(rig: &Rig, settings: &SpawnSettings) -> Vec<String> {
    let command = "env > env.txt && echo ENV-OK";
    rig.ask_bash(command);
    let mut session = rig.start(settings, SessionStart::new_session()).await;
    turn(&mut session, &rig.model, "ENV-OK", |request| {
        assert_eq!(
            request.input["command"], command,
            "shown as the model wrote it"
        );
        allow(request)
    })
    .await;
    fs::read_to_string(rig.scratch.repo().join("env.txt"))
        .unwrap()
        .lines()
        .filter(|line| line.starts_with("XDG_DATA_HOME="))
        .map(str::to_owned)
        .collect()
}

#[tokio::test]
async fn the_agents_commands_see_the_users_data_home() {
    let Some(rig) = Rig::new() else { return };

    let seen = data_home_seen(&rig, &rig.settings()).await;

    let user = rig.scratch.user_data();
    assert_eq!(seen, [format!("XDG_DATA_HOME={}", user.display())]);
}

#[tokio::test]
async fn the_agents_commands_see_no_data_home_when_the_user_has_none() {
    let Some(rig) = Rig::new() else { return };
    let mut settings = rig.settings();
    settings.environment.push(("XDG_DATA_HOME".into(), None));

    let seen = data_home_seen(&rig, &settings).await;

    assert_eq!(seen, Vec::<String>::new());
}

#[tokio::test]
async fn a_command_for_a_shell_muse_doesnt_run_sees_the_users_data_home_too() {
    let Some(rig) = Rig::new() else { return };
    let quoted = "/tmp/it's a home";
    for (home, expected) in [
        (None, vec![]),
        (Some(quoted), vec![format!("XDG_DATA_HOME={quoted}")]),
    ] {
        let mut settings = rig.settings();
        settings
            .environment
            .push(("XDG_DATA_HOME".into(), home.map(Into::into)));
        rig.model.script([call(
            "bash",
            json!({"command": "env > env.txt && echo ENV-OK", "description": "d", "shell": "fish"}),
        )]);
        let mut session = rig.start(&settings, SessionStart::new_session()).await;

        turn(&mut session, &rig.model, "ENV-OK", allow).await;

        let seen = fs::read_to_string(rig.scratch.repo().join("env.txt")).unwrap();
        let seen: Vec<_> = seen
            .lines()
            .filter(|line| line.starts_with("XDG_DATA_HOME="))
            .collect();
        assert_eq!(seen, expected);
        session.stop().await.expect("the process ends");
    }
}

#[tokio::test]
async fn an_approved_command_runs_in_the_folder_the_model_names() {
    let Some(rig) = Rig::new() else { return };
    fs::create_dir(rig.scratch.repo().join("sub")).unwrap();
    rig.model.script([call(
        "bash",
        json!({"command": "touch here && echo RAN-OK", "description": "d", "workdir": "sub"}),
    )]);
    let mut session = rig
        .start(&rig.settings(), SessionStart::new_session())
        .await;

    turn(&mut session, &rig.model, "", allow).await;

    assert!(rig.made("sub/here"), "{:?}", rig.model.output(""));
}

#[tokio::test]
async fn an_approved_command_runs_in_a_repository_reached_through_a_link() {
    let Some(rig) = Rig::new() else { return };
    let link = rig.scratch.path("linked");
    std::os::unix::fs::symlink(rig.scratch.repo(), &link).unwrap();
    rig.ask_bash(COMMAND);
    let mut settings = rig.settings();
    settings.working_directory = link;
    let mut session = rig.start(&settings, SessionStart::new_session()).await;

    turn(&mut session, &rig.model, "", allow).await;

    assert!(rig.made("ran"), "{:?}", rig.model.output(""));
}

#[tokio::test]
async fn a_late_allow_after_interrupt_cannot_run_the_held_call() {
    let Some(rig) = Rig::new() else { return };
    rig.ask_bash(COMMAND);
    let mut session = rig
        .start(&rig.settings(), SessionStart::new_session())
        .await;
    session.send_user_message(PROMPT).await.expect("a turn");
    let request = permission(&mut session).await;
    session.interrupt().await.expect("interrupt");
    let _late = session
        .answer_permission(&request.id, PermissionDecision::allow())
        .await;
    let mut cancelled = false;
    let mut ended = false;
    while !cancelled || !ended {
        match next(&mut session).await {
            Event::PermissionCancelled(id) if id == request.id => cancelled = true,
            Event::Result(_) => ended = true,
            _ => {}
        }
    }
    assert!(!rig.made("ran"), "late Allow ran the interrupted command");
}

#[tokio::test]
async fn shell_escalation_fields_are_refused_before_approval() {
    for (field, value) in [
        ("sandbox_permissions", json!("require_escalated")),
        ("unix_socket_paths", json!(["/run/example.sock"])),
    ] {
        let Some(rig) = Rig::new() else { return };
        rig.model.script([call(
            "bash",
            json!({"command": COMMAND, "description": "d", field: value}),
        )]);
        let mut session = rig
            .start(&rig.settings(), SessionStart::new_session())
            .await;

        let asked = turn(&mut session, &rig.model, "", allow).await;

        assert!(asked.is_empty(), "{field}: {asked:?}");
        let output = rig.model.output("").expect("a refusal");
        assert!(output.contains(field), "{field}: {output}");
        assert!(!rig.made("ran"), "{field}");
    }
}

/// The names of the skills a session under `settings` offers.
async fn skills_offered(rig: &Rig, settings: &SpawnSettings) -> Vec<String> {
    let mut session = rig.start(settings, SessionStart::new_session()).await;
    let options = session.options().clone();
    session.stop().await.expect("the process ends");
    options
        .commands
        .into_iter()
        .map(|command| command.name)
        .collect()
}

#[tokio::test]
async fn the_users_skill_is_offered_with_and_without_ours() {
    let Some(rig) = Rig::new() else { return };
    for (folder, name) in [("data/muse/skills", "theirs"), ("plugin/skills", "ours")] {
        rig.scratch.write(
            &format!("{folder}/{name}/SKILL.md"),
            &format!("---\nname: {name}\ndescription: d\n---\nDo it.\n"),
        );
    }
    let alone = rig.settings();
    let mut both = rig.settings();
    both.skills = vec![rig.scratch.path("plugin")];

    let offered = skills_offered(&rig, &alone).await;
    assert!(offered.iter().any(|name| name == "theirs"), "{offered:?}");
    assert!(!offered.iter().any(|name| name == "ours"), "{offered:?}");
    let offered = skills_offered(&rig, &both).await;
    assert!(offered.iter().any(|name| name == "theirs"), "{offered:?}");
    assert!(offered.iter().any(|name| name == "ours"), "{offered:?}");
}

#[tokio::test]
async fn a_forked_session_runs_an_approved_command() {
    let Some(rig) = Rig::new() else { return };
    let settings = rig.settings();
    let mut source = rig.start(&settings, SessionStart::new_session()).await;
    source
        .send_user_message("first turn")
        .await
        .expect("first turn");
    while !matches!(next(&mut source).await, Event::Result(_)) {}
    source
        .send_user_message("second turn")
        .await
        .expect("second turn");
    let mut point = None;
    loop {
        match next(&mut source).await {
            Event::User(user) => {
                if let Some(id) = user.branch_point() {
                    point = Some(id.to_owned());
                }
            }
            Event::Result(_) => break,
            _ => {}
        }
    }
    let id = source.session_id();
    source.stop().await.expect("source stopped");
    rig.ask_bash("touch forked && echo FORK-OK");
    let mut fork = MuseBackend::new(Muse::new(muse_program()), rig.scratch.private_data())
        .branch(
            &settings,
            id,
            ensemblr_harness::BranchPoint(point.expect("previous turn")),
            SessionStart::new_session().session_id(),
        )
        .await
        .expect("fork starts");
    assert_ne!(fork.session_id(), id);
    let asked = turn(&mut fork, &rig.model, "FORK-OK", allow).await;
    assert_eq!(asked.len(), 1);
    assert!(rig.made("forked"));
}
