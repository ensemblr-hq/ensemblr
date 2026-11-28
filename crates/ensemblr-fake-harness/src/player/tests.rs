use std::collections::BTreeMap;
use std::num::NonZeroU32;
use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

use ensemblr_harness::{
    AssistantError, Background, BackgroundOutcome, ContentBlock, Delta, Event, PartialMessage,
    PermissionDecision, ResultSubtype, StreamEvent,
};
use serde_json::{Value, json};

use super::{Item, Player};
use crate::FakeConfig;
use crate::script::Script;
use crate::stamp::stamps;

fn config() -> FakeConfig {
    FakeConfig::new(BTreeMap::new())
}

fn player(script: &str) -> Player {
    player_with(script, &config())
}

fn player_with(script: &str, config: &FakeConfig) -> Player {
    let script = Script::parse(Path::new("t.jsonl"), script).unwrap();
    Player::new(
        "s".to_owned(),
        Arc::new(script),
        "/w".to_owned(),
        config,
        false,
    )
}

/// A player whose calls each ask the gate first, in `cwd`.
fn gated(script: &str, cwd: &str, config: &FakeConfig) -> Player {
    let script = Script::parse(Path::new("t.jsonl"), script).unwrap();
    Player::new(
        "s".to_owned(),
        Arc::new(script),
        cwd.to_owned(),
        config,
        true,
    )
}

/// Plays a turn on "go" until the player stops: the turn ends, or waits
/// for a permission answer.
fn turn(player: &mut Player) -> Vec<Item> {
    player.start_turn("go", 0, None);
    drain(player)
}

fn drain(player: &mut Player) -> Vec<Item> {
    std::iter::from_fn(|| player.next()).collect()
}

/// Returns the already materialized events among `items`.
fn events(items: &[Item]) -> impl Iterator<Item = &Event> {
    items.iter().filter_map(|item| match item {
        Item::Event(_, event) => Some(event),
        Item::Exit(..) | Item::RateWindow { .. } => None,
    })
}

/// What each item is, one line each, runs of the same line merged.
fn shape(items: &[Item]) -> Vec<String> {
    let mut lines: Vec<String> = items.iter().map(describe).collect();
    lines.dedup();
    lines
}

/// Describes the event or control represented by `item` for transcript assertions.
fn describe(item: &Item) -> String {
    let event = match item {
        Item::Exit(_, exit) => return format!("exit {:?}", exit.code),
        Item::RateWindow { status, window, .. } => return format!("rate window {window} {status}"),
        Item::Event(_, event) => event,
    };
    let under = |parent: Option<&str>| {
        parent
            .map(|parent| format!(" under {parent}"))
            .unwrap_or_default()
    };
    match event {
        Event::Init(init) => format!("init {:?}", init.tools),
        Event::User(user) => match user.message.content.first() {
            Some(ContentBlock::ToolResult {
                tool_use_id,
                is_error,
                ..
            }) => format!(
                "result {tool_use_id}{}{}",
                if *is_error { " error" } else { "" },
                under(user.parent_tool_use_id.as_deref())
            ),
            _ => "user".to_owned(),
        },
        Event::Partial(PartialMessage { event, .. }) => stream(event),
        Event::Assistant(assistant) => format!(
            "assistant {}{}",
            block(&assistant.message.content[0]),
            under(assistant.parent_tool_use_id.as_deref())
        ),
        Event::Result(result) => format!("end{}", if result.is_error { " error" } else { "" }),
        Event::PermissionRequest(request) => format!("ask {} {}", request.id, request.tool_name),
        Event::ToolGate(request) => format!("gate {} {}", request.id, request.tool_name),
        Event::Question(request) => format!("questions {}", request.id),
        Event::PermissionCancelled(id) => format!("withdrawn {id}"),
        Event::Background(Background::Started(started)) => {
            format!(
                "started {} {}",
                started.id,
                started.call.as_deref().unwrap_or_default()
            )
        }
        Event::Background(Background::Ended(ended)) => format!(
            "ended {} {}",
            ended.id,
            ended.call.as_deref().unwrap_or_default()
        ),
        other => format!("{other:?}"),
    }
}

fn stream(event: &StreamEvent) -> String {
    match event {
        StreamEvent::MessageStart { message, .. } => format!("message {}", message.id),
        StreamEvent::ContentBlockStart {
            index,
            content_block,
            ..
        } => format!("block {index} {}", block(content_block)),
        StreamEvent::ContentBlockDelta { index, delta, .. } => {
            let kind = match delta {
                Delta::Text { .. } => "text",
                Delta::Thinking { .. } => "thinking",
                Delta::InputJson { .. } => "input",
                Delta::Signature { .. } => "signature",
                Delta::Other(_) => "other",
            };
            format!("delta {index} {kind}")
        }
        StreamEvent::ContentBlockStop { index, .. } => format!("stop {index}"),
        StreamEvent::MessageDelta { delta, .. } => {
            format!(
                "message_delta {}",
                delta.stop_reason.as_deref().unwrap_or("-")
            )
        }
        StreamEvent::MessageStop { .. } => "message_stop".to_owned(),
        StreamEvent::Other(_) => "other".to_owned(),
    }
}

fn block(block: &ContentBlock) -> String {
    match block {
        ContentBlock::Text { .. } => "text".to_owned(),
        ContentBlock::Thinking { .. } => "thinking".to_owned(),
        ContentBlock::ToolUse { id, name, .. } => format!("tool_use {id} {name}"),
        ContentBlock::ToolResult { .. } => "tool_result".to_owned(),
        ContentBlock::Other(_) => "other".to_owned(),
    }
}

/// The text of every text or thinking delta, in order.
fn deltas(items: &[Item]) -> Vec<&str> {
    events(items)
        .filter_map(|event| match event {
            Event::Partial(PartialMessage {
                event:
                    StreamEvent::ContentBlockDelta {
                        delta: Delta::Text { text, .. } | Delta::Thinking { thinking: text, .. },
                        ..
                    },
                ..
            }) => Some(text.as_str()),
            _ => None,
        })
        .collect()
}

/// The text of every complete text or thinking block, in order.
fn blocks(items: &[Item]) -> Vec<&str> {
    events(items)
        .filter_map(|event| match event {
            Event::Assistant(assistant) => match &assistant.message.content[0] {
                ContentBlock::Text { text, .. } | ContentBlock::Thinking { thinking: text, .. } => {
                    Some(text.as_str())
                }
                _ => None,
            },
            _ => None,
        })
        .collect()
}

/// How long after `earlier` `later` comes.
fn since(later: Duration, earlier: Duration) -> Duration {
    later.checked_sub(earlier).unwrap()
}

/// The first item `describe` names `line`.
fn find<'a>(items: &'a [Item], line: &str) -> &'a Item {
    items
        .iter()
        .find(|item| describe(item) == line)
        .unwrap_or_else(|| panic!("no {line:?} in {:#?}", shape(items)))
}

/// The result content of the user message `describe` names `line`.
fn result_text<'a>(items: &'a [Item], line: &str) -> &'a str {
    let Item::Event(_, Event::User(user)) = find(items, line) else {
        panic!("{line} isn't a result");
    };
    let ContentBlock::ToolResult { content, .. } = &user.message.content[0] else {
        panic!("{line} holds no tool result");
    };
    content.as_str().unwrap()
}

#[test]
fn thinking_and_text_stream_into_one_message() {
    let mut player = player(
        "{\"step\":\"thinking\",\"literal\":\"Let me look.\"}\n\
         {\"step\":\"text\",\"literal\":\"Here it is.\"}",
    );

    let items = turn(&mut player);

    assert_eq!(
        shape(&items),
        [
            "user",
            "init []",
            "message msg-1",
            "block 0 thinking",
            "delta 0 thinking",
            "delta 0 signature",
            "assistant thinking",
            "stop 0",
            "block 1 text",
            "delta 1 text",
            "assistant text",
            "stop 1",
            "message_delta end_turn",
            "message_stop",
            "end",
        ]
    );
    assert_eq!(
        deltas(&items),
        ["Let ", "me ", "look.", "Here ", "it ", "is."]
    );
    assert_eq!(blocks(&items), ["Let me look.", "Here it is."]);
    let Some(Event::User(replay)) = events(&items).next() else {
        panic!("a turn starts with its replay");
    };
    assert!(replay.is_replay());
    assert_eq!(replay.message.content, [ContentBlock::text("go")]);
    let Some(Event::Init(init)) = events(&items).nth(1) else {
        panic!("then Init");
    };
    assert_eq!(
        (
            init.session_id.as_str(),
            init.cwd.as_str(),
            init.model.as_str()
        ),
        ("s", "/w", "t")
    );
    assert_eq!(init.permission_mode, "default");
    let Some(Event::Result(result)) = events(&items).last() else {
        panic!("a turn ends in its result");
    };
    assert_eq!(result.subtype, ResultSubtype::Success);
    assert_eq!(result.result.as_deref(), Some("Here it is."));
    assert!(player.is_idle() && !player.plays());
}

#[test]
fn offsets_only_move_forward_and_deltas_keep_the_pace() {
    let mut player = player("{\"step\":\"text\",\"tokens\":30}");

    let items = turn(&mut player);

    let offsets: Vec<Duration> = items.iter().map(Item::at).collect();
    assert!(offsets.is_sorted(), "{offsets:?}");
    let gaps: Vec<Duration> = offsets
        .windows(2)
        .map(|pair| since(pair[1], pair[0]))
        .filter(|gap| !gap.is_zero())
        .collect();
    assert_eq!(gaps.len(), 30, "one interval per delta");
    // One token at 60 a second, give or take half.
    let (least, most) = (Duration::from_nanos(8_333_333), Duration::from_millis(25));
    assert!(
        gaps.iter().all(|gap| (least..most).contains(gap)),
        "{gaps:?}"
    );
}

#[test]
fn text_streams_at_sixty_tokens_a_second() {
    for (tokens_per_delta, deltas_between) in [("[1,1]", 600..=600), ("[2,4]", 150..=300)] {
        let mut player = player(&format!(
            "{{\"step\":\"script\",\"name\":\"t\",\"version\":1,\"tokens_per_delta\":{tokens_per_delta}}}\n\
             {{\"step\":\"text\",\"tokens\":600}}"
        ));

        let items = turn(&mut player);

        let took = since(
            find(&items, "assistant text").at(),
            find(&items, "block 0 text").at(),
        );
        assert!(
            (Duration::from_secs(9)..Duration::from_secs(11)).contains(&took),
            "{tokens_per_delta}: {took:?}"
        );
        assert!(deltas_between.contains(&deltas(&items).len()));
        assert_eq!(blocks(&items)[0].split_whitespace().count(), 600);
    }
}

#[test]
fn a_tool_call_streams_its_input_then_its_result_comes_once_it_ran() {
    let mut player = player(
        "{\"step\":\"tool\",\"name\":\"Read\",\"input\":{\"file_path\":\"src/lib.rs\"},\
          \"result\":\"pub fn parse() {}\",\"took_ms\":20}\n\
         {\"step\":\"text\",\"literal\":\"Done.\"}",
    );

    let items = turn(&mut player);

    assert_eq!(
        shape(&items),
        [
            "user",
            "init [\"Read\"]",
            "message msg-1",
            "block 0 tool_use call-1 Read",
            "delta 0 input",
            "assistant tool_use call-1 Read",
            "stop 0",
            "message_delta tool_use",
            "message_stop",
            "result call-1",
            "message msg-2",
            "block 0 text",
            "delta 0 text",
            "assistant text",
            "stop 0",
            "message_delta end_turn",
            "message_stop",
            "end",
        ]
    );
    let input: Vec<&str> = events(&items)
        .filter_map(|event| match event {
            Event::Partial(PartialMessage {
                event:
                    StreamEvent::ContentBlockDelta {
                        delta: Delta::InputJson { partial_json, .. },
                        ..
                    },
                ..
            }) => Some(partial_json.as_str()),
            _ => None,
        })
        .collect();
    assert_eq!(input.concat(), "{\"file_path\":\"src/lib.rs\"}");
    assert!(input.iter().all(|chunk| chunk.len() <= 16), "{input:?}");
    let Item::Event(_, Event::Partial(start)) = find(&items, "block 0 tool_use call-1 Read") else {
        panic!("a tool call starts with its block");
    };
    let StreamEvent::ContentBlockStart {
        content_block: ContentBlock::ToolUse { input, .. },
        ..
    } = &start.event
    else {
        panic!("a tool_use block");
    };
    assert_eq!(*input, json!({}));
    let Item::Event(_, Event::Assistant(called)) = find(&items, "assistant tool_use call-1 Read")
    else {
        panic!("then the whole call");
    };
    assert!(matches!(
        &called.message.content[0],
        ContentBlock::ToolUse { input, .. } if *input == json!({"file_path": "src/lib.rs"})
    ));
    let ran = since(
        find(&items, "result call-1").at(),
        find(&items, "message_stop").at(),
    );
    assert_eq!(ran, Duration::from_millis(20));
    assert_eq!(result_text(&items, "result call-1"), "pub fn parse() {}");
    let Item::Event(_, Event::User(result)) = find(&items, "result call-1") else {
        panic!("a result");
    };
    assert_eq!(result.tool_use_result, Some(json!("pub fn parse() {}")));
}

#[test]
fn a_result_of_lines_is_made_up_test_output() {
    let mut player = player(
        "{\"step\":\"tool\",\"name\":\"Bash\",\"input\":{\"command\":\"cargo test\"},\
          \"result\":{\"lines\":4},\"is_error\":true}",
    );

    let items = turn(&mut player);

    let output = result_text(&items, "result call-1 error");
    assert_eq!(output.lines().count(), 4);
    assert!(output.lines().all(|line| line.starts_with("test ")));
    // A tool without `took_ms` runs 200 to 1500 ms.
    let ran = since(
        find(&items, "result call-1 error").at(),
        find(&items, "message_stop").at(),
    );
    assert!((Duration::from_millis(200)..=Duration::from_millis(1500)).contains(&ran));
}

#[test]
fn tasks_are_a_todo_write_call() {
    let mut player = player(
        "{\"step\":\"tasks\",\"todos\":[\
           {\"content\":\"Write the parser\",\"status\":\"in_progress\",\"active_form\":\"Writing the parser\"},\
           {\"content\":\"Run the tests\",\"status\":\"pending\",\"active_form\":\"Running the tests\"}]}",
    );

    let items = turn(&mut player);

    assert!(shape(&items).contains(&"init [\"TodoWrite\"]".to_owned()));
    let Item::Event(_, Event::Assistant(called)) =
        find(&items, "assistant tool_use call-1 TodoWrite")
    else {
        panic!("a TodoWrite call");
    };
    let ContentBlock::ToolUse { input, .. } = &called.message.content[0] else {
        panic!("a tool_use block");
    };
    assert_eq!(
        *input,
        json!({"todos": [
            {"content": "Write the parser", "status": "in_progress", "activeForm": "Writing the parser"},
            {"content": "Run the tests", "status": "pending", "activeForm": "Running the tests"},
        ]})
    );
    assert_eq!(
        result_text(&items, "result call-1"),
        "Todos have been modified successfully."
    );
}

#[test]
fn a_subagent_runs_in_the_background_under_its_call() {
    let mut player = player(
        "{\"step\":\"subagent\",\"description\":\"Find the callers\",\"steps\":[\
           {\"step\":\"thinking\",\"literal\":\"Look.\"},\
           {\"step\":\"tool\",\"name\":\"Grep\",\"input\":{\"pattern\":\"parse\"},\"result\":{\"lines\":2}},\
           {\"step\":\"text\",\"literal\":\"One caller.\"}],\"summary\":\"One caller, in cli.rs.\"}\n\
         {\"step\":\"text\",\"literal\":\"Done.\"}",
    );

    let items = turn(&mut player);

    assert_eq!(
        shape(&items),
        [
            "user",
            "init [\"Agent\", \"Grep\"]",
            "message msg-1",
            "block 0 tool_use call-1 Agent",
            "delta 0 input",
            "assistant tool_use call-1 Agent",
            "stop 0",
            "message_delta tool_use",
            "message_stop",
            "result call-1",
            "started a1 call-1",
            "assistant thinking under call-1",
            "assistant tool_use call-2 Grep under call-1",
            "result call-2 under call-1",
            "assistant text under call-1",
            "ended a1 call-1",
            "message msg-5",
            "block 0 text",
            "delta 0 text",
            "assistant text",
            "stop 0",
            "message_delta end_turn",
            "message_stop",
            "end",
        ]
    );
    let Item::Event(_, Event::Assistant(called)) = find(&items, "assistant tool_use call-1 Agent")
    else {
        panic!("an Agent call");
    };
    assert!(matches!(
        &called.message.content[0],
        ContentBlock::ToolUse { input, .. } if *input == json!({
            "description": "Find the callers",
            "prompt": "Find the callers",
            "subagent_type": "general-purpose",
        })
    ));
    let Item::Event(_, Event::User(launched)) = find(&items, "result call-1") else {
        panic!("its launch");
    };
    assert!(launched.launched_in_background());
    assert_eq!(
        launched.tool_use_result,
        Some(json!({
            "isAsync": true,
            "status": "async_launched",
            "agentId": "a1",
            "description": "Find the callers",
        }))
    );
    let Item::Event(_, Event::Background(Background::Started(started))) =
        find(&items, "started a1 call-1")
    else {
        panic!("it starts");
    };
    assert!(started.is_subagent());
    assert_eq!(started.description, "Find the callers");
    let Item::Event(_, Event::Background(Background::Ended(ended))) =
        find(&items, "ended a1 call-1")
    else {
        panic!("it ends");
    };
    assert_eq!(
        (&ended.outcome, ended.summary.as_str()),
        (&BackgroundOutcome::Completed, "One caller, in cli.rs.")
    );
    assert_eq!(
        result_text(&items, "result call-2 under call-1")
            .lines()
            .count(),
        2
    );
    assert_eq!(blocks(&items), ["Look.", "One caller.", "Done."]);
}

#[test]
fn ids_count_from_one_per_session_across_tools() {
    let mut player = player(
        "{\"step\":\"tool\",\"name\":\"Read\",\"input\":{},\"result\":\"\",\"took_ms\":1}\n\
         {\"step\":\"tasks\",\"todos\":[]}\n\
         {\"step\":\"subagent\",\"description\":\"d\",\"steps\":[],\"summary\":\"s\"}",
    );

    let first = shape(&turn(&mut player));
    let second = shape(&turn(&mut player));

    for line in [
        "block 0 tool_use call-1 Read",
        "block 0 tool_use call-2 TodoWrite",
        "block 0 tool_use call-3 Agent",
        "started a1 call-3",
    ] {
        assert!(first.contains(&line.to_owned()), "{line}: {first:#?}");
    }
    assert!(second.contains(&"block 0 tool_use call-4 Read".to_owned()));
    assert!(second.contains(&"started a2 call-6".to_owned()));
}

const ASKS: &str = "{\"step\":\"tool\",\"name\":\"Bash\",\"input\":{\"command\":\"cargo clean\"},\
                    \"result\":\"cleaned\",\"took_ms\":10,\
                    \"permission\":{\"wait_ms\":3000,\"on_timeout\":\"ON_TIMEOUT\"}}\n\
                    {\"step\":\"text\",\"literal\":\"Done.\"}";

/// A player waiting for an answer, and the offset it asked at.
fn asked(on_timeout: &str) -> (Player, Duration) {
    let mut player = player(&ASKS.replace("ON_TIMEOUT", on_timeout));
    let items = turn(&mut player);
    let at = items.last().unwrap().at();
    assert_eq!(describe(items.last().unwrap()), "ask perm-1 Bash");
    (player, at)
}

#[test]
fn a_permission_request_waits_for_its_answer() {
    let mut player = player(&ASKS.replace("ON_TIMEOUT", "allow"));

    let items = turn(&mut player);

    let Some(Item::Event(at, Event::PermissionRequest(request))) = items.last() else {
        panic!("the turn waits on its request");
    };
    assert_eq!(request.tool_use_id.as_deref(), Some("call-1"));
    assert_eq!(request.input, json!({"command": "cargo clean"}));
    assert_eq!(request.agent_id, None);
    assert_eq!(player.permission(), Some(&request.id));
    assert_eq!(player.asking_until(), Some(*at + Duration::from_secs(3)));
    assert!(player.next().is_none() && player.plays() && !player.is_idle());
}

#[test]
fn an_unanswered_request_is_withdrawn_then_runs_or_is_refused() {
    for (on_timeout, result) in [("allow", "result call-1"), ("deny", "result call-1 error")] {
        let (mut player, at) = asked(on_timeout);

        player.time_out();
        let items = drain(&mut player);

        assert_eq!(shape(&items)[..2], ["withdrawn perm-1", result]);
        assert_eq!(items[0].at(), at + Duration::from_secs(3));
        assert!(player.permission().is_none());
        assert_eq!(describe(items.last().unwrap()), "end");
    }
}

#[test]
fn an_answer_runs_or_refuses_the_call_at_once() {
    let (mut player, at) = asked("allow");
    player.answer(&PermissionDecision::allow(), at + Duration::from_secs(1));
    let allowed = drain(&mut player);
    assert_eq!(shape(&allowed)[0], "result call-1");
    assert_eq!(
        allowed[0].at(),
        at + Duration::from_secs(1) + Duration::from_millis(10)
    );
    assert_eq!(result_text(&allowed, "result call-1"), "cleaned");

    let (mut player, at) = asked("allow");
    player.answer(&PermissionDecision::deny("no"), at);
    let denied = drain(&mut player);
    assert_eq!(shape(&denied)[0], "result call-1 error");
    assert_eq!(denied[0].at(), at);
    let Item::Event(_, Event::User(refused)) = &denied[0] else {
        panic!("a refusal");
    };
    assert_eq!(refused.message.content[0].refused_tool(), Some("Bash"));
    assert_eq!(
        result_text(&denied, "result call-1 error"),
        "Permission to use Bash has been denied."
    );
}

#[test]
fn a_rate_limit_ends_the_turn_with_a_failed_result() {
    let mut player = player(
        "{\"step\":\"text\",\"tokens\":3}\n{\"step\":\"rate_limit\",\"resets_in_s\":3600}\n\
         {\"step\":\"text\",\"tokens\":3}",
    );

    let items = turn(&mut player);

    assert_eq!(
        shape(&items)[7..],
        [
            "message_delta end_turn",
            "message_stop",
            "assistant text",
            "end error"
        ]
    );
    let Item::Event(_, Event::Assistant(limited)) = &items[items.len() - 2] else {
        panic!("the limit's message");
    };
    assert_eq!(limited.message.model, "<synthetic>");
    assert_eq!(limited.error, Some(AssistantError::RateLimit));
    assert!(blocks(&items)[1].starts_with("API Error: Rate limit reached"));
    let Some(Event::Result(result)) = events(&items).last() else {
        panic!("a result");
    };
    assert!(result.is_error);
    assert_eq!(result.subtype, ResultSubtype::Success);
    assert!(player.is_idle());
}

#[test]
fn a_crash_ends_the_turn_with_the_harness() {
    let mut player = player(
        "{\"step\":\"text\",\"tokens\":2}\n\
         {\"step\":\"crash\",\"code\":101,\"stderr\":\"thread 'main' panicked\"}\n\
         {\"step\":\"text\",\"tokens\":2}",
    );

    let items = turn(&mut player);

    let Some(Item::Exit(_, exit)) = items.last() else {
        panic!("the Harness exits: {:#?}", shape(&items));
    };
    assert_eq!(
        (exit.code, exit.stderr.as_str()),
        (Some(101), "thread 'main' panicked")
    );
    assert!(!shape(&items).iter().any(|line| line.starts_with("end")));
    assert!(player.is_idle() && player.next().is_none());
}

#[test]
fn an_interrupt_drops_what_is_left_and_ends_the_turn() {
    let mut player = player("{\"step\":\"text\",\"tokens\":50}");
    player.start_turn("go", 0, None);
    let started: Vec<Item> = (0..6).filter_map(|_| player.next()).collect();
    assert_eq!(started.len(), 6);

    player.interrupt(Duration::from_millis(40));
    let rest = drain(&mut player);

    assert_eq!(shape(&rest), ["end error"]);
    assert_eq!(rest[0].at(), Duration::from_millis(40));
    let Item::Event(_, Event::Result(result)) = &rest[0] else {
        panic!("a result");
    };
    assert_eq!(result.subtype, ResultSubtype::ErrorDuringExecution);
    player.interrupt(Duration::from_millis(50));
    assert!(player.next().is_none() && player.is_idle());

    let (mut asking, at) = asked("allow");
    asking.interrupt(at);
    assert_eq!(
        shape(&drain(&mut asking)),
        ["withdrawn perm-1", "end error"]
    );
    assert!(asking.permission().is_none());
}

#[test]
fn the_turns_loop() {
    let mut player = player(
        "{\"step\":\"text\",\"literal\":\"One.\"}\n{\"step\":\"end\"}\n\
         {\"step\":\"text\",\"literal\":\"Two.\"}",
    );

    let said: Vec<String> = (0..3)
        .map(|_| blocks(&turn(&mut player)).concat())
        .collect();

    assert_eq!(said, ["One.", "Two.", "One."]);
}

const MIX: &str = "{\"step\":\"thinking\",\"tokens\":20}\n\
                   {\"step\":\"text\",\"tokens\":40}\n\
                   {\"step\":\"tool\",\"name\":\"Bash\",\"input\":{\"command\":\"cargo test\"},\"result\":{\"lines\":3}}\n\
                   {\"step\":\"pause\",\"ms\":250}\n\
                   {\"step\":\"text\",\"tokens\":10}";

#[test]
fn one_seed_replays_and_another_says_something_else() {
    let seeded = |seed| {
        let mut config = config();
        config.seed = seed;
        turn(&mut player_with(MIX, &config))
    };

    let (first, again, other) = (seeded(1), seeded(1), seeded(2));

    assert_eq!(first, again);
    assert_eq!(shape(&first), shape(&other));
    assert_ne!(blocks(&first), blocks(&other));
    assert_ne!(
        first.iter().map(Item::at).collect::<Vec<_>>(),
        other.iter().map(Item::at).collect::<Vec<_>>()
    );
}

#[test]
fn rate_two_halves_every_offset() {
    let mut fast = config();
    fast.rate = 2.0;

    let (slow, fast) = (turn(&mut player(MIX)), turn(&mut player_with(MIX, &fast)));

    assert_eq!(shape(&slow), shape(&fast));
    for (slow, fast) in slow.iter().zip(&fast) {
        assert_eq!(fast.at(), slow.at() / 2);
    }
    assert!(fast.last().unwrap().at() > Duration::from_millis(500));
}

/// Confirms sampled stream deltas retain their scheduled timestamps.
#[test]
fn stamps_mark_every_nth_delta_with_the_time_it_was_due() {
    let mut config = config();
    config.stamp_every = NonZeroU32::new(3);
    let mut player = player_with(
        "{\"step\":\"thinking\",\"tokens\":10}\n\
         {\"step\":\"tool\",\"name\":\"Read\",\"input\":{\"file_path\":\"a/long/path/to/src/lib.rs\"},\"result\":\"\"}\n\
         {\"step\":\"text\",\"tokens\":20}",
        &config,
    );
    let start_ns = 5_000_000_000;

    player.start_turn("go", start_ns, None);
    let items = drain(&mut player);

    let stamped: Vec<(u64, u64)> = items
        .iter()
        .filter_map(|item| match item {
            Item::Event(at, event) => {
                let text = match event {
                    Event::Partial(PartialMessage {
                        event: StreamEvent::ContentBlockDelta { delta, .. },
                        ..
                    }) => match delta {
                        Delta::Text { text, .. } | Delta::Thinking { thinking: text, .. } => text,
                        Delta::InputJson { partial_json, .. } => {
                            assert!(!partial_json.contains("[["), "{partial_json}");
                            return None;
                        }
                        _ => return None,
                    },
                    _ => return None,
                };
                let at = u64::try_from(at.as_nanos()).unwrap();
                stamps(text).next().map(|stamp| (stamp, at))
            }
            Item::Exit(..) | Item::RateWindow { .. } => None,
        })
        .collect();
    assert_eq!(stamped.len(), 10, "every third of 30 deltas");
    assert!(stamped.iter().all(|(stamp, at)| *stamp == start_ns + at));
    assert!(stamped.windows(2).all(|pair| pair[0].0 < pair[1].0));
    let all = deltas(&items);
    assert_eq!(all.concat(), blocks(&items).concat());
    assert!(all[2].contains(" [[t:") && !all[1].contains("[["));
    let thinking: Vec<u64> = stamps(blocks(&items)[0]).collect();
    assert_eq!(thinking, [stamped[0].0, stamped[1].0, stamped[2].0]);
}

#[test]
fn every_tool_the_script_calls_is_in_init() {
    let player = player(
        "{\"step\":\"tool\",\"name\":\"Read\",\"input\":{},\"result\":\"\"}\n\
         {\"step\":\"end\"}\n\
         {\"step\":\"subagent\",\"description\":\"d\",\"steps\":[\
           {\"step\":\"tool\",\"name\":\"Grep\",\"input\":{},\"result\":\"\"},\
           {\"step\":\"tool\",\"name\":\"Read\",\"input\":{},\"result\":\"\"}],\"summary\":\"s\"}\n\
         {\"step\":\"tasks\",\"todos\":[]}",
    );

    assert_eq!(player.tools, ["Read", "Agent", "Grep", "TodoWrite"]);
}

#[test]
fn input_chunks_never_split_a_character() {
    let json = Value::String("é".repeat(20)).to_string();

    let chunks: Vec<&str> = super::tools::chunks(&json).collect();

    assert_eq!(chunks.concat(), json);
    assert!(chunks.iter().all(|chunk| (1..=16).contains(&chunk.len())));
}

/// Phase 11: a session started with `gate_tool_calls` asks the gate about
/// each call before it runs, as Claude Code's `PreToolUse` hook does.
#[test]
fn a_gated_call_waits_for_its_gate_then_its_permission() {
    let mut player = gated(ASKS.replace("ON_TIMEOUT", "deny").as_str(), "/w", &config());

    let items = turn(&mut player);
    assert_eq!(describe(items.last().unwrap()), "gate gate-1 Bash");
    assert_eq!(
        player
            .asking_until()
            .map(|at| at > Duration::from_secs(3600)),
        Some(true)
    );

    player.answer(&PermissionDecision::allow(), items.last().unwrap().at());
    let asked = drain(&mut player);
    assert_eq!(shape(&asked), ["ask perm-1 Bash"]);
    player.answer(&PermissionDecision::allow(), asked[0].at());
    assert_eq!(shape(&drain(&mut player))[0], "result call-1");
}

#[test]
fn a_gates_refusal_is_the_calls_result_and_one_that_interrupts_ends_the_turn() {
    let script = "{\"step\":\"tool\",\"name\":\"Write\",\"input\":{\"file_path\":\"a\"},\"result\":\"ok\"}\n\
                  {\"step\":\"text\",\"literal\":\"After.\"}";
    for interrupt in [false, true] {
        let mut player = gated(script, "/w", &config());
        let at = turn(&mut player).last().unwrap().at();

        let refusal = PermissionDecision::Deny {
            message: "Plan Mode is on.".to_owned(),
            interrupt,
        };
        player.answer(&refusal, at);
        let items = drain(&mut player);

        let shape = shape(&items);
        assert_eq!(shape[0], "result call-1 error");
        assert_eq!(shape[1] == "end", interrupt, "{shape:?}");
        assert_eq!(
            result_text(&items, "result call-1 error"),
            "Plan Mode is on."
        );
    }
}

#[test]
fn a_question_tools_request_is_questions() {
    let script = r#"{"step":"tool","name":"AskUserQuestion","input":{"questions":[{"question":"Which?","header":"Pick","multiSelect":false,"options":[{"label":"A","description":""},{"label":"B","description":""}]}]},"result":"ok","permission":{"wait_ms":1000,"on_timeout":"deny"}}"#;
    let mut player = player(script);

    let items = turn(&mut player);

    assert_eq!(describe(items.last().unwrap()), "questions perm-1");
}

#[test]
fn exec_bash_runs_an_allowed_command_where_the_session_works() {
    let directory = tempfile::tempdir().unwrap();
    let config = FakeConfig {
        exec_bash: true,
        ..config()
    };
    let script = r#"{"step":"tool","name":"Bash","input":{"command":"echo hi > made && cat made"},"result":"scripted"}"#;
    let mut player = gated(script, directory.path().to_str().unwrap(), &config);
    let at = turn(&mut player).last().unwrap().at();

    player.answer(&PermissionDecision::allow(), at);
    let items = drain(&mut player);

    assert_eq!(result_text(&items, "result call-1"), "hi\n");
    assert!(directory.path().join("made").exists());
}

#[test]
fn a_control_tools_call_waits_for_the_servers_answer_as_its_result() {
    let config = FakeConfig {
        control_calls: true,
        ..config()
    };
    let script = r#"{"step":"tool","name":"mcp__ensemblr__ensemblr_get_workspace_status","input":{},"result":"scripted"}
{"step":"text","literal":"Done."}"#;
    let environment = vec![
        (
            "ENSEMBLR_CONTROL_URL".into(),
            Some("http://127.0.0.1:4100".into()),
        ),
        ("ENSEMBLR_CONTROL_TOKEN".into(), Some("ab".into())),
    ];
    let mut player = player_with(script, &config).with_environment(environment);
    let at = turn(&mut player).last().unwrap().at();

    let (_, request) = player.control_request().unwrap();
    assert_eq!(request.op, "getWorkspaceStatus");
    assert_eq!(request.args, json!({}));
    player.control_answered(r#"{"status":"done"}"#.to_owned(), false, at);
    let items = drain(&mut player);

    assert_eq!(result_text(&items, "result call-1"), r#"{"status":"done"}"#);
    assert!(player.control_request().is_none());
}

#[test]
fn without_a_server_a_control_tool_plays_its_scripted_result() {
    let config = FakeConfig {
        control_calls: true,
        ..config()
    };
    let script = r#"{"step":"tool","name":"mcp__ensemblr__ensemblr_list_models","input":{},"result":"scripted"}"#;
    let mut player = player_with(script, &config);
    let items = turn(&mut player);

    assert!(player.control_request().is_none());
    assert_eq!(result_text(&items, "result call-1"), "scripted");
}
