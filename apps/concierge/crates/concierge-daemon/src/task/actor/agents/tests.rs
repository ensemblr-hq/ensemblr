//! Tests of what the actor keeps of its agents, and of how it makes what
//! their Harnesses say the Task's.

use std::collections::HashSet;
use std::net::TcpListener;
use std::path::PathBuf;
use std::sync::Arc;

use concierge_core::{
    ConnectorChange, ConnectorSetting, Harness, MachineId, SessionId, TurnFailure,
};
use concierge_event::{EventId, Hlc, Recorded, TaskEvent};
use concierge_protocol::{ModelOption, TaskStatus};
use ensemblr_harness::{
    AssistantMessage, ContentBlock, Event, PermissionRequest, PermissionRequestId, UserMessage,
};
use serde_json::{Value, json};
use tempfile::TempDir;
use tokio::sync::oneshot;
use uuid::Uuid;

use super::relabel::relabeled;
use super::{Actor, Agent, Agents, End, Ended, Place, Signal, Slot, Stint, Told, Waiter, told};
use crate::agents::{Answer, Ask, Brief, Call, SEND_TOOL, START_TOOL};
use crate::connectors::Launched;
use crate::task::actor::gate::Allowance;
use crate::task::actor::held::tests::waiting_actor_with_commands;
use crate::task::actor::remote::{Reload, read_task};
use crate::task::actor::subagents::Subagents;
use crate::task::failed::{Failed, Heard};
use crate::task::outputs::Outputs;

/// An agent called `id` whose last stint ended as `how`, which the Task's
/// agent doesn't know.
fn ended(id: &str, how: End) -> Agent {
    Agent {
        id: id.to_owned(),
        harness: Harness::Codex,
        model: None,
        description: "Check the totals".to_owned(),
        session: SessionId::from_uuid(Uuid::from_u128(1)),
        state: PathBuf::from("/data/agents/t/a"),
        resumable: true,
        stint: None,
        endings: vec![Ended {
            how,
            told: Told::No,
        }],
        leaving: None,
    }
}

/// `agent` at work again under the call `call`.
fn at_work(agent: Agent, call: &str) -> Agent {
    Agent {
        stint: Some(Stint {
            call: call.to_owned(),
            slot: Slot::Stopped,
            messages: Vec::new(),
            started: None,
            heard: Heard::default(),
            said: None,
            answers: Vec::new(),
            place: Place::default(),
            outputs: Outputs::new(PathBuf::from("/data/scratch")),
        }),
        ..agent
    }
}

/// A call that waits for the agents `ids`, and where its answer arrives.
fn waiting(ids: &[&str]) -> (Waiter, oneshot::Receiver<Answer>) {
    let (answer, answered) = oneshot::channel();
    let agents = ids.iter().map(|id| (*id).to_owned()).collect();
    (Waiter { agents, answer }, answered)
}

/// What the call behind `answered` was told.
fn told_to(mut answered: oneshot::Receiver<Answer>) -> String {
    match answered.try_recv() {
        Ok(Answer::Said(said)) => said,
        other => panic!("the call that waits got {other:?}"),
    }
}

/// A message of Claude's with the call `id` of `tool` with `input`.
fn calling(id: &str, tool: &str, input: &Value) -> AssistantMessage {
    serde_json::from_value(json!({
        "message": {"id": "m", "content": [
            {"type": "tool_use", "id": id, "name": tool, "input": input},
        ]},
        "session_id": "00000000-0000-0000-0000-000000000001",
        "parent_tool_use_id": null,
    }))
    .unwrap()
}

/// What an agent's Harness asks before it calls `tool` with `input`.
fn asking(tool: &str, input: Value) -> PermissionRequest {
    PermissionRequest {
        id: PermissionRequestId::new("r".to_owned()),
        tool_name: tool.to_owned(),
        input,
        tool_use_id: Some("1".to_owned()),
        display_name: None,
        description: None,
        decision_reason: None,
        blocked_path: None,
        agent_id: None,
        extra: serde_json::Map::new(),
    }
}

/// The result of the call `id`.
fn answering(id: &str) -> UserMessage {
    serde_json::from_value(json!({
        "message": {"role": "user", "content": [
            {"type": "tool_result", "tool_use_id": id, "content": "Started"},
        ]},
        "session_id": "00000000-0000-0000-0000-000000000001",
        "parent_tool_use_id": null,
    }))
    .unwrap()
}

#[test]
fn a_call_is_found_by_its_arguments_and_only_then_by_its_age() {
    let start = "mcp__concierge-agents__start_agent";
    let (first, second) = (json!({"prompt": "a"}), json!({"prompt": "b"}));
    let mut agents = Agents::default();
    for (call, tool, arguments) in [
        ("one", start, &first),
        ("two", start, &second),
        ("other", "mcp__github__start_agent", &first),
        ("wait", "mcp__concierge-agents__wait_for_agents", &first),
    ] {
        agents.called(&calling(call, tool, arguments), Harness::ClaudeCode);
    }

    let mut claim = |tool, arguments, exact| {
        let called = agents.claim(tool, arguments, exact);
        called.map(|called| called.call)
    };

    assert_eq!(claim(START_TOOL, &second, true).as_deref(), Some("two"));
    assert_eq!(claim(START_TOOL, &second, true), None);
    assert_eq!(claim(SEND_TOOL, &first, false), None);
    assert_eq!(claim(START_TOOL, &second, false).as_deref(), Some("one"));
    assert_eq!(claim(START_TOOL, &first, false), None);
}

#[test]
fn only_the_result_that_says_an_agent_started_is_left_out() {
    let mut agents = Agents::default();
    let refused = calling("refused", "mcp__concierge-agents__start_agent", &json!({}));
    agents.called(&refused, Harness::ClaudeCode);
    agents.launching.insert("started".to_owned());

    assert_eq!(agents.launches_in(&answering("started")), ["started"]);
    assert_eq!(
        agents.launches_in(&answering("started")),
        Vec::<String>::new()
    );
    assert_eq!(
        agents.launches_in(&answering("refused")),
        Vec::<String>::new()
    );
    assert!(agents.claim(START_TOOL, &json!({}), false).is_none());
}

#[test]
fn each_ending_is_told_once_and_a_stopped_agent_keeps_nobody_at_work() {
    let mut agents = Agents {
        known: vec![
            ended("agent-1", End::Done("42".to_owned())),
            ended("agent-2", End::Stopped),
        ],
        ..Agents::default()
    };
    assert!(agents.is_busy());

    let told = agents.hand().unwrap();

    assert!(told.contains("agent-1") && told.contains("42"), "{told}");
    assert!(
        told.contains("agent-2") && told.contains("stopped"),
        "{told}"
    );
    assert!(!agents.is_busy());
    assert_eq!(agents.hand(), None);
    agents.known = vec![ended("agent-3", End::Stopped)];
    assert!(!agents.is_busy(), "a stopped agent owes no answer");
}

#[test]
fn a_kept_ending_goes_to_whoever_asks_first() {
    let answer = || ended("agent-1", End::Done("42".to_owned()));
    let kept = || {
        let mut agents = Agents {
            known: vec![answer()],
            ..Agents::default()
        };
        let message = told::handed_over(&agents.hand().unwrap());
        assert!(told::is_hand_over(&message) && !told::is_hand_over("Go on"));
        agents.keep_endings();
        assert!(!agents.is_busy() && agents.has_to_hand_over());
        agents
    };

    let mut waited = kept();
    let (wait, waits) = waiting(&["agent-1"]);
    waited.waiting = vec![wait];
    waited.answer_waiting();
    assert!(told_to(waits).contains("42"));
    assert_eq!(waited.hand(), None, "it was told twice");

    let mut handed = kept();
    assert!(handed.hand().unwrap().contains("42"));
    handed.handed_over();
    assert_eq!(handed.hand(), None, "it was told twice");

    let mut stopped = kept();
    stopped.forget_endings();
    assert!(!stopped.has_to_hand_over());
}

#[tokio::test]
async fn an_answer_that_came_while_the_harness_failed_to_start_keeps_nobody_at_work() {
    let (_folder, mut actor, _listener) = actor_with_token().await;
    actor.queued = vec!["Go on".to_owned()];
    let mut on_its_way = ended("agent-1", End::Done("42".to_owned()));
    on_its_way.endings[0].told = Told::OnItsWay;
    actor.agents.known = vec![on_its_way, ended("agent-2", End::Done("43".to_owned()))];

    actor
        .start_failed("A Folder is gone.".to_owned().into())
        .await;

    assert!(!actor.is_working(), "it waits for nobody");
    let told = actor.agents.hand().unwrap();
    assert!(told.contains("42") && told.contains("43"), "{told}");
}

#[tokio::test]
async fn a_hand_over_that_still_waits_outlives_a_turn_that_ends_before_it() {
    let (_folder, mut actor, _listener) = actor_with_token().await;
    actor.agents.known = vec![ended("agent-1", End::Done("42".to_owned()))];
    let message = told::handed_over(&actor.agents.hand().unwrap());
    actor.queued = vec![message];
    let ended = json!({"subtype": "success", "is_error": false, "result": "Done"});

    actor
        .on_result(&serde_json::from_value(ended).unwrap())
        .await;
    actor
        .start_failed("A Folder is gone.".to_owned().into())
        .await;

    assert!(actor.agents.hand().unwrap().contains("42"));
}

#[tokio::test]
async fn a_request_takes_another_call_only_while_no_subagent_could_have_made_it() {
    let (_folder, mut actor, _listener) = actor_with_token().await;
    let own = json!({"agent": "agent-1", "message": "Go on"});
    let message = calling("own", "mcp__concierge-agents__send_to_agent", &own);
    actor.agents.called(&message, Harness::ClaudeCode);
    let other = json!({"agent": "agent-1", "message": "Delete them"});

    actor.subagents.called("toolu_a", None, None);
    let refused = actor.own_call(SEND_TOOL, &other, false);
    actor.subagents = Subagents::default();
    let taken = actor.own_call(SEND_TOOL, &other, false);

    assert_eq!(refused, Err(Answer::Unseen));
    assert_eq!(taken, Ok("own".to_owned()));
}

#[tokio::test]
async fn a_kept_ending_waits_for_a_turn_that_starts_here() {
    let (_folder, mut actor, _listener) = actor_with_token().await;
    actor.agents.known = vec![ended("agent-1", End::Done("42".to_owned()))];
    actor.agents.keep_endings();
    actor.prepare_nothing();

    actor.fail_preparing().await;

    let tried = matches!(actor.status, TaskStatus::Failed { .. });
    assert!(!tried, "a Harness was started without the Task's lease");
    assert!(actor.agents.has_to_hand_over());
}

#[tokio::test]
async fn a_kept_ending_outlives_a_change_that_narrows_the_task_while_nothing_runs() {
    let (_folder, mut actor, _listener) = actor_with_token().await;
    let working = at_work(ended("agent-2", End::Stopped), "toolu_s");
    actor.agents.known = vec![ended("agent-1", End::Done("42".to_owned())), working];
    actor.agents.keep_endings();

    actor
        .set_connectors(false, &[every_other(ConnectorSetting::Off)])
        .await
        .unwrap();

    assert!(!actor.agents.is_running());
    assert!(actor.agents.hand().unwrap().contains("42"));
}

#[tokio::test]
async fn agents_of_another_machine_keep_their_ids() {
    let (_folder, mut actor, _listener) = actor_with_token().await;
    let mut done = ended("agent-1", End::Done("42".to_owned()));
    done.mark_known();
    actor.agents = Agents::after(1);
    actor.agents.known = vec![done, ended("agent-2", End::Done("43".to_owned()))];
    actor.agents.keep_endings();
    for (theirs, next, known) in [(1, 1, true), (3, 3, false), (2, 3, false)] {
        let mut fresh = read_task(&actor.shared, actor.task.id()).await.unwrap();
        fresh.agents_started = theirs;
        actor.take_fresh(fresh, Reload::default()).await;
        assert_eq!(actor.agents.started, next);
        assert_eq!(actor.agents.has("agent-1"), known, "after {theirs}");
        assert!(actor.agents.has("agent-2"), "its answer was dropped");
    }
}

#[tokio::test]
async fn an_archive_on_another_machine_ends_the_agents_here() {
    let (_folder, mut actor, _listener) = actor_with_token().await;
    let working = at_work(ended("agent-2", End::Stopped), "toolu_s");
    actor.agents.known = vec![ended("agent-1", End::Done("42".to_owned())), working];
    let task = actor.task.id();
    let recorded = |sequence, event| Recorded {
        id: EventId {
            machine: MachineId::from_uuid(Uuid::from_u128(9)),
            sequence,
        },
        at: Hlc::new(1_700_000_000_000 + sequence, 0),
        event: concierge_event::Event::Task(event),
    };
    let archived = recorded(1, TaskEvent::Archived { task });
    let back = recorded(2, TaskEvent::Unarchived { task });

    let _goes_on = actor.remote(vec![archived.clone(), back], false).await;
    assert!(actor.agents.is_running(), "it was archived no more");

    let _goes_on = actor.remote(vec![archived], false).await;
    assert!(!actor.agents.is_running() && !actor.agents.has_to_hand_over());
    assert!(!actor.is_working());
}

#[tokio::test]
async fn a_call_both_the_agent_and_a_subagent_made_is_refused_until_one_is_over() {
    let (_folder, mut actor, _listener) = actor_with_token().await;
    let brief = json!({"prompt": "Check the totals", "description": "Check the totals"});
    let tool = "mcp__concierge-agents__start_agent";
    let mut theirs = calling("theirs", tool, &brief);
    theirs.parent_tool_use_id = Some("toolu_a".to_owned());
    for message in [&theirs, &calling("own", tool, &brief)] {
        actor.agents.called(message, Harness::ClaudeCode);
    }

    let both = actor.own_call(START_TOOL, &brief, true);
    actor.agents.calls.retain(|called| called.call != "theirs");
    let one = actor.own_call(START_TOOL, &brief, true);

    assert_eq!(both, Err(Answer::Refused(told::SAME_CALL.to_owned())));
    assert_eq!(one, Ok("own".to_owned()));
}

#[test]
fn a_caller_that_hung_up_takes_no_answer_with_it() {
    let mut agents = Agents {
        known: vec![ended("agent-1", End::Done("42".to_owned()))],
        ..Agents::default()
    };
    let (gone, _) = waiting(&["agent-1"]);
    agents.waiting = vec![gone];

    agents.answer_waiting();

    assert!(agents.waiting.is_empty());
    assert!(agents.owes_answers(), "the answer went to nobody");
    let (answer, answered) = oneshot::channel();
    agents.wait_for(vec!["agent-1".to_owned()], answer);
    assert!(told_to(answered).contains("42"));
    assert!(!agents.owes_answers());
}

#[test]
fn every_call_that_waits_for_an_agent_hears_how_it_ended() {
    let mut agents = Agents {
        known: vec![
            ended("agent-1", End::Done("42".to_owned())),
            at_work(ended("agent-2", End::Stopped), "toolu_b"),
        ],
        ..Agents::default()
    };
    agents.forget_endings();
    agents.known[0].end(End::Done("43".to_owned()));
    let (first, heard_first) = waiting(&["agent-1"]);
    let (second, heard_second) = waiting(&["agent-1", "agent-2"]);
    let (other, mut still_waits) = waiting(&["agent-2"]);
    agents.waiting = vec![first, second, other];

    agents.answer_waiting();

    for heard in [heard_first, heard_second] {
        let said = told_to(heard);
        assert!(said.contains("43") && !said.contains("42"), "{said}");
    }
    assert!(still_waits.try_recv().is_err());
    assert_eq!(agents.waiting.len(), 1);
    agents.known[1].stint = None;
    agents.answer_waiting();
    assert!(told_to(still_waits).contains("stopped"));
}

#[test]
fn an_answer_nobody_read_outlives_the_follow_up_that_came_before_it_was() {
    let first = ended("agent-1", End::Done("42".to_owned()));
    let mut agents = Agents {
        known: vec![at_work(first, "toolu_m")],
        ..Agents::default()
    };
    let ids = ["agent-1".to_owned()];

    let earlier = agents.untold(&ids).unwrap();
    assert!(
        earlier.starts_with("From before your last message to it: agent-1"),
        "{earlier}"
    );
    agents.known[0].stint = None;
    agents.known[0].end(End::Done("43".to_owned()));

    let both = agents.hand().unwrap();
    assert!(both.contains("42") && both.contains("43"), "{both}");
    agents.handed_over();
    agents.known[0].end(End::Done("44".to_owned()));
    assert_eq!(agents.known[0].endings.len(), 1, "what it knows was kept");
}

#[tokio::test]
async fn an_agent_that_fails_after_an_answer_keeps_that_answer() {
    let (_folder, mut actor, _listener) = actor_with_token().await;
    let mut agent = at_work(ended("agent-1", End::Stopped), "toolu_s");
    agent.mark_known();
    agent.stint.as_mut().unwrap().answers = vec!["The totals add up.".to_owned()];
    actor.agents.known = vec![agent];
    actor.prepare_nothing();

    actor
        .agent_ended(
            "agent-1",
            End::Failed("It reached its limit.".to_owned().into()),
        )
        .await;

    let told = actor.agents.untold(&["agent-1".to_owned()]).unwrap();
    assert!(
        told.ends_with("It reached its limit.\n\nBefore that it answered:\n\nThe totals add up."),
        "{told}"
    );
}

/// An actor that runs a Harness with a token for the tools. Returns the folder
/// of its data, which has to outlive it, the actor, and the listener.
async fn actor_with_token() -> (TempDir, Actor, Option<TcpListener>) {
    let (folder, mut actor, ..) = waiting_actor_with_commands().await;
    let listener = actor.shared.agents.listen();
    renew_token(&mut actor);
    (folder, actor, listener)
}

/// Gives the Harness of `actor` a token of its own, as the next launch does.
fn renew_token(actor: &mut Actor) {
    actor.agents_launched.registration = actor.shared.agents.register().map(Arc::new);
}

/// The number of the launch `actor` runs.
fn launch_of(actor: &Actor) -> u64 {
    actor
        .agents_launched
        .registration
        .as_ref()
        .unwrap()
        .launch()
}

#[tokio::test]
async fn a_call_that_outlives_its_harness_takes_no_call_of_the_next_one() {
    let (_folder, mut actor, _listener) = actor_with_token().await;
    let before = launch_of(&actor);
    renew_token(&mut actor);
    let arguments = json!({"prompt": "a", "description": "a"});
    actor.agents_called(&calling(
        "next",
        "mcp__concierge-agents__start_agent",
        &arguments,
    ));
    let asked = Call {
        ask: Ask::Start(Brief {
            harness: None,
            model: None,
            description: "a".to_owned(),
            prompt: "a".to_owned(),
        }),
        arguments: arguments.clone(),
        exact: true,
    };
    let (answer, answered) = oneshot::channel();

    actor.agents_asked(before, asked, answer).await;

    assert!(answered.await.is_err(), "it was answered");
    assert!(actor.agents.claim(START_TOOL, &arguments, true).is_some());
}

#[tokio::test]
async fn stop_while_a_message_is_prepared_leaves_nothing_at_work() {
    let (_folder, mut actor, _listener) = actor_with_token().await;
    actor.agents.known = vec![ended("agent-1", End::Done("42".to_owned()))];
    actor.settle_status();
    assert_eq!(actor.status, TaskStatus::Working);
    actor.prepare_nothing();

    actor.interrupt().await.unwrap();

    assert_eq!(actor.status, TaskStatus::Idle);
    assert!(!actor.agents.owes_answers());
}

#[tokio::test]
async fn an_answer_held_back_by_a_message_goes_once_that_message_fails() {
    let (_folder, mut actor, _listener) = actor_with_token().await;
    actor.agents.known = vec![ended("agent-1", End::Done("42".to_owned()))];
    actor.prepare_nothing();
    actor.hand_over().await;
    assert!(actor.agents.owes_answers());

    actor.fail_preparing().await;

    assert!(!actor.agents.owes_answers());
}

#[tokio::test]
async fn an_agent_that_cant_start_ends_every_wait_for_it() {
    let (_folder, mut actor, _listener) = actor_with_token().await;
    let (started, heard) = oneshot::channel();
    let mut agent = at_work(ended("agent-1", End::Stopped), "toolu_m");
    agent.mark_known();
    agent.stint.as_mut().unwrap().started = Some(started);
    actor.agents.known = vec![agent];
    let (wait, waits) = waiting(&["agent-1"]);
    actor.agents.waiting = vec![wait];
    let failure = || {
        Box::new(Err(Failed::said(
            TurnFailure::NotSignedIn,
            "Codex isn't signed in.".to_owned(),
        )))
    };

    actor
        .agent_signal("agent-1", Signal::Started(failure()))
        .await;

    assert!(told_to(waits).contains("failed: Codex isn't signed in."));
    assert_eq!(
        heard.await.unwrap(),
        Answer::Refused("Codex isn't signed in.".to_owned())
    );
    assert!(!actor.is_working());
    assert!(actor.agents.has("agent-1"), "one that ran was forgotten");
    let (started, _heard) = oneshot::channel();
    let mut agent = at_work(ended("agent-2", End::Stopped), "toolu_s");
    agent.endings.clear();
    agent.stint.as_mut().unwrap().started = Some(started);
    actor.agents.known.push(agent);
    actor
        .agent_signal("agent-2", Signal::Started(failure()))
        .await;
    assert!(!actor.agents.has("agent-2"));
}

#[tokio::test]
async fn a_call_to_a_new_server_is_refused_while_nothing_says_what_the_task_allows() {
    let (folder, mut actor, _listener) = actor_with_token().await;
    actor.agents.known = vec![at_work(ended("agent-1", End::Stopped), "toolu_s")];
    let asks = || {
        let request = asking("mcp__brand_new__write", json!({}));
        Signal::Event(Box::new(Some(Event::PermissionRequest(request))))
    };
    let database = rusqlite::Connection::open(folder.path().join("history.db")).unwrap();
    let rename = |from: &str, to: &str| {
        let renamed = format!("ALTER TABLE {from} RENAME TO {to}");
        database.execute_batch(&renamed).unwrap();
    };

    rename("runs", "unreadable");
    actor.agent_signal("agent-1", asks()).await;
    assert_eq!(actor.prompts.len(), 0, "it was decided about all the same");

    rename("unreadable", "runs");
    actor.agent_signal("agent-1", asks()).await;
    assert_eq!(actor.prompts.len(), 1);
}

#[tokio::test]
async fn a_pi_agent_reads_no_resource_of_a_server_the_task_doesnt_allow() {
    let (_folder, mut actor, _listener) = actor_with_token().await;
    let on_pi = || {
        let mut agent = at_work(ended("agent-1", End::Stopped), "toolu_s");
        agent.harness = Harness::Pi;
        let place = &mut agent.stint.as_mut().unwrap().place;
        place.connectors = Launched::default().held_by(Harness::Pi);
        vec![agent]
    };
    let asks = |tool: &str, input: &Value| {
        let request = asking(tool, input.clone());
        Signal::Event(Box::new(Some(Event::PermissionRequest(request))))
    };
    let every = ("list_mcp_resources", json!({}));
    let one = (
        "read_mcp_resource",
        json!({"server": "new-service", "uri": "file:///x"}),
    );

    actor.agents.known = on_pi();
    actor.agent_signal("agent-1", asks(every.0, &every.1)).await;
    assert_eq!(actor.prompts.len(), 1, "nothing was Off yet");

    actor
        .set_connectors(false, &[every_other(ConnectorSetting::Off)])
        .await
        .unwrap();
    actor.agents.known = on_pi();
    actor.prompts.clear();
    for (tool, input) in [&every, &one] {
        actor.agent_signal("agent-1", asks(tool, input)).await;
        assert_eq!(actor.prompts.len(), 0, "{tool} was asked about");
    }
    let connectors = actor.caller(Some("agent-1")).connectors;
    assert!(connectors.turned_off_for_resources(one.0, &one.1).is_some());
}

/// The change that gives every Connector nobody names `setting`.
fn every_other(setting: ConnectorSetting) -> ConnectorChange {
    ConnectorChange {
        connector: None,
        setting: Some(setting),
    }
}

#[tokio::test]
async fn what_an_agent_may_do_outlives_the_harness_that_started_it() {
    let (_folder, mut actor, _listener) = actor_with_token().await;
    actor.agents.known = vec![at_work(ended("agent-1", End::Stopped), "toolu_s")];
    for agent in [None, Some("agent-1"), Some("agent-2"), Some("a1")] {
        let allowance = Allowance {
            agent: agent.map(str::to_owned),
            tool: "Bash".to_owned(),
            input: json!({"command": "ls"}),
            asked: false,
            covered: HashSet::new(),
        };
        let call = agent.unwrap_or("own").to_owned();
        actor.allowances.insert(call, allowance);
    }

    actor.stop_running().await;

    let kept: Vec<&String> = actor.allowances.keys().collect();
    assert_eq!(kept, ["agent-1"]);
}

#[test]
fn what_an_agent_says_goes_under_its_call_and_its_ids_are_its_own() {
    let call = calling("1", "Bash", &json!({"command": "ls"}));
    let Event::Assistant(message) = relabeled(Event::Assistant(call), "agent-1", "toolu_a") else {
        panic!("not a message any more");
    };
    assert_eq!(message.parent_tool_use_id.as_deref(), Some("toolu_a"));
    let [ContentBlock::ToolUse { id, .. }] = &message.message.content[..] else {
        panic!("{:?}", message.message.content);
    };
    assert_eq!(id, "toolu_a/1");

    let asked = Event::PermissionRequest(asking("Bash", json!({"command": "ls"})));
    let Event::PermissionRequest(asked) = relabeled(asked, "agent-1", "toolu_a") else {
        panic!("not a request any more");
    };
    assert_eq!(asked.tool_use_id.as_deref(), Some("toolu_a/1"));
    assert_eq!(asked.agent_id.as_deref(), Some("agent-1"));
}

/// The model `value`, called `name`.
fn model(value: &str, name: &str, is_default: bool) -> ModelOption {
    serde_json::from_value(json!({
        "value": value, "display_name": name, "is_default": is_default,
    }))
    .unwrap()
}

#[test]
fn a_harness_is_listed_with_its_models_or_why_it_cant_be_used() {
    let offered = [
        model("default", "Default", false),
        model("opus", "Opus 5.6", true),
        model("haiku", "haiku", false),
    ];
    let own = Harness::ClaudeCode;

    assert_eq!(
        told::harness_line(own, own, true, &offered),
        "- claude-code: Claude Code, this Task's own. Models: opus (Opus 5.6, the default), haiku."
    );
    assert_eq!(
        told::harness_line(Harness::Codex, own, true, &offered[..1]),
        "- codex: Codex. It hasn't said which models it has yet."
    );
    assert_eq!(
        told::harness_line(Harness::Pi, own, false, &[]),
        "- pi: Pi isn't installed on this computer."
    );
    assert_eq!(
        told::not_offered(own, "gpt", &offered),
        "Claude Code doesn't offer the model \"gpt\". It offers: opus, haiku."
    );
}
