//! The tools as a Harness lists them, and the calls it makes of them, read
//! into an [`Ask`].

use concierge_core::Harness;
use serde::Deserialize;
use serde::de::DeserializeOwned;
use serde_json::{Value, json};

use super::{Ask, Brief, SEND_TOOL, START_TOOL};

/// The tool that lists the Harnesses and models.
const LIST_TOOL: &str = "list_harnesses";

/// The tool that waits for agents' answers.
const WAIT_TOOL: &str = "wait_for_agents";

/// The tool that stops an agent.
const STOP_TOOL: &str = "stop_agent";

/// Every tool's name.
pub(super) const NAMES: [&str; 5] = [LIST_TOOL, START_TOOL, SEND_TOOL, WAIT_TOOL, STOP_TOOL];

/// The longest description an agent's row carries, in characters.
const DESCRIPTION_LENGTH: usize = 80;

/// What the server tells a Harness about its tools.
pub(super) const INSTRUCTIONS: &str = "Start agents on any Harness this computer has, in the \
    same Task. Each works on its own and answers you. An agent doesn't see your conversation, so \
    its prompt has to hold everything it needs.";

/// The arguments of [`START_TOOL`].
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Start {
    description: String,
    prompt: String,
    #[serde(default)]
    harness: Option<String>,
    #[serde(default)]
    model: Option<String>,
}

/// The arguments of [`SEND_TOOL`].
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Send {
    agent: String,
    message: String,
}

/// The arguments of [`WAIT_TOOL`].
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Wait {
    #[serde(default)]
    agents: Option<Vec<String>>,
}

/// The arguments of [`STOP_TOOL`].
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Stop {
    agent: String,
}

/// The arguments of a tool that takes none.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Nothing {}

/// Why a call can't be read.
#[derive(Debug, PartialEq, Eq)]
pub(super) enum Unreadable {
    /// The server has no tool of that name.
    Tool,
    /// The arguments don't fit, as the agent is told.
    Arguments(String),
}

/// Returns what a call of the tool `name` with `arguments` asks for.
///
/// # Errors
///
/// [`Unreadable`] when there is no such tool or the arguments don't fit it.
pub(super) fn parse(name: &str, arguments: &Value) -> Result<Ask, Unreadable> {
    match name {
        LIST_TOOL => read::<Nothing>(arguments).map(|Nothing {}| Ask::Harnesses),
        START_TOOL => {
            let start: Start = read(arguments)?;
            Ok(Ask::Start(Brief {
                harness: start.harness.as_deref().map(harness).transpose()?,
                model: start
                    .model
                    .map(|model| model.trim().to_owned())
                    .filter(|model| !model.is_empty()),
                description: shortened(&said(&start.description, "description")?),
                prompt: said(&start.prompt, "prompt")?,
            }))
        }
        SEND_TOOL => {
            let send: Send = read(arguments)?;
            Ok(Ask::Send {
                agent: said(&send.agent, "agent")?,
                message: said(&send.message, "message")?,
            })
        }
        WAIT_TOOL => read::<Wait>(arguments).map(|wait| Ask::Wait {
            agents: wait.agents.unwrap_or_default(),
        }),
        STOP_TOOL => {
            let stop: Stop = read(arguments)?;
            Ok(Ask::Stop {
                agent: said(&stop.agent, "agent")?,
            })
        }
        _ => Err(Unreadable::Tool),
    }
}

/// Reads `arguments` as a tool's; a call without any counts as an empty
/// object.
///
/// # Errors
///
/// [`Unreadable::Arguments`] saying what doesn't fit.
fn read<T: DeserializeOwned>(arguments: &Value) -> Result<T, Unreadable> {
    let arguments = if arguments.is_null() {
        json!({})
    } else {
        arguments.clone()
    };
    serde_json::from_value(arguments)
        .map_err(|error| Unreadable::Arguments(format!("Those arguments don't fit: {error}.")))
}

/// Returns `text` trimmed.
///
/// # Errors
///
/// [`Unreadable::Arguments`] naming `field` when nothing is left.
fn said(text: &str, field: &str) -> Result<String, Unreadable> {
    let text = text.trim();
    if text.is_empty() {
        return Err(Unreadable::Arguments(format!("`{field}` can't be empty.")));
    }
    Ok(text.to_owned())
}

/// Returns `description` on one line, cut at [`DESCRIPTION_LENGTH`].
fn shortened(description: &str) -> String {
    let line = description.split_whitespace().collect::<Vec<_>>().join(" ");
    if line.chars().count() <= DESCRIPTION_LENGTH {
        return line;
    }
    let cut: String = line.chars().take(DESCRIPTION_LENGTH - 1).collect();
    format!("{}…", cut.trim_end())
}

/// Returns the Harness `word` names.
///
/// # Errors
///
/// [`Unreadable::Arguments`] listing the words there are.
fn harness(word: &str) -> Result<Harness, Unreadable> {
    Harness::from_word(word.trim()).ok_or_else(|| {
        Unreadable::Arguments(format!(
            "There's no Harness {word:?}. Use one of: {}.",
            words().join(", ")
        ))
    })
}

/// Returns the word of every Harness.
fn words() -> Vec<&'static str> {
    Harness::ALL.into_iter().map(Harness::word).collect()
}

/// Returns the tools for `tools/list`, each with its arguments' schema.
pub(super) fn definitions() -> Value {
    let agent = json!({"type": "string", "description": "The agent's id, such as agent-1."});
    json!([
        tool(
            LIST_TOOL,
            "List the Harnesses and the models you can start agents on.",
            &json!({}),
            &[],
            true,
        ),
        tool(
            START_TOOL,
            "Start an agent on a piece of work. It runs at this Task's Access level, in its \
             Folders and Scratch, and works while you go on. You get its id now, and its answer \
             from wait_for_agents or, once your turn has ended, in a message.",
            &json!({
                "description": {
                    "type": "string",
                    "description": "Three to eight words on the work. The user sees them.",
                },
                "prompt": {
                    "type": "string",
                    "description": "The work, with everything the agent needs to know: it \
                                    doesn't see this conversation.",
                },
                "harness": {
                    "type": "string",
                    "enum": words(),
                    "description": "The Harness to run it on. Left out, it is this Task's own.",
                },
                "model": {
                    "type": "string",
                    "description": "A model from list_harnesses. Left out, it is the Harness's \
                                    default.",
                },
            }),
            &["description", "prompt"],
            false,
        ),
        tool(
            SEND_TOOL,
            "Send a follow-up to an agent you started. One that is at work reads it once its \
             current turn is over. One that ended goes on from where it was.",
            &json!({
                "agent": agent,
                "message": {"type": "string", "description": "What to tell it."},
            }),
            &["agent", "message"],
            false,
        ),
        tool(
            WAIT_TOOL,
            "Wait until one of these agents ends, and read its answer. Use it when you can't go \
             on without the answer.",
            &json!({
                "agents": {
                    "type": "array",
                    "items": {"type": "string"},
                    "description": "The ids to wait for. Left out, every agent at work.",
                },
            }),
            &[],
            true,
        ),
        tool(
            STOP_TOOL,
            "Stop an agent you started.",
            &json!({"agent": agent}),
            &["agent"],
            false,
        ),
    ])
}

/// Returns the definition of the tool `name`, which does what `description`
/// says with `properties`, of which `required` have to be there.
/// `read_only` says that it changes nothing.
fn tool(
    name: &str,
    description: &str,
    properties: &Value,
    required: &[&str],
    read_only: bool,
) -> Value {
    json!({
        "name": name,
        "description": description,
        "inputSchema": {
            "type": "object",
            "properties": properties,
            "required": required,
            "additionalProperties": false,
        },
        "annotations": {
            "readOnlyHint": read_only,
            "destructiveHint": false,
            "openWorldHint": false,
        },
    })
}

#[cfg(test)]
mod tests {
    use concierge_core::Harness;
    use serde_json::{Value, json};

    use super::{DESCRIPTION_LENGTH, Unreadable, definitions, parse};
    use crate::agents::{Ask, Brief};

    /// What the agent is told when the tool `name` turns `arguments` down.
    fn refusal(name: &str, arguments: &Value) -> String {
        match parse(name, arguments) {
            Err(Unreadable::Arguments(message)) => message,
            other => panic!("expected a refusal, got {other:?}"),
        }
    }

    #[test]
    fn a_brief_names_its_harness_by_its_word_and_keeps_its_model() {
        let asked = json!({
            "description": "  Check\nthe totals ",
            "prompt": "Add up the receipts.",
            "harness": "codex",
            "model": "gpt-6.3-astra",
        });

        assert_eq!(
            parse("start_agent", &asked),
            Ok(Ask::Start(Brief {
                harness: Some(Harness::Codex),
                model: Some("gpt-6.3-astra".to_owned()),
                description: "Check the totals".to_owned(),
                prompt: "Add up the receipts.".to_owned(),
            }))
        );
    }

    #[test]
    fn a_brief_without_a_harness_or_a_model_leaves_both_to_the_task() {
        for asked in [
            json!({"description": "Check", "prompt": "Go"}),
            json!({"description": "Check", "prompt": "Go", "harness": null, "model": " "}),
        ] {
            let Ok(Ask::Start(brief)) = parse("start_agent", &asked) else {
                panic!("{asked}");
            };
            assert_eq!((brief.harness, brief.model), (None, None), "{asked}");
        }
    }

    #[test]
    fn what_doesnt_fit_is_told_to_the_agent() {
        let empty = json!({"description": "Check", "prompt": " "});
        assert_eq!(refusal("start_agent", &empty), "`prompt` can't be empty.");
        let unknown = json!({"description": "Check", "prompt": "Go", "harness": "gemini"});
        assert_eq!(
            refusal("start_agent", &unknown),
            "There's no Harness \"gemini\". Use one of: claude-code, codex, pi, muse."
        );
        assert!(refusal("send_to_agent", &json!({"agent": "agent-1"})).contains("message"));
        assert!(refusal("stop_agent", &json!({"agent": "a", "now": true})).contains("now"));
        assert_eq!(parse("delete_agent", &json!({})), Err(Unreadable::Tool));
    }

    #[test]
    fn waiting_for_nobody_in_particular_waits_for_all() {
        for asked in [Value::Null, json!({}), json!({"agents": []})] {
            assert_eq!(
                parse("wait_for_agents", &asked),
                Ok(Ask::Wait { agents: Vec::new() }),
                "{asked}"
            );
        }
    }

    #[test]
    fn a_long_description_is_cut_to_fit_its_row() {
        let asked = json!({"description": "word ".repeat(40), "prompt": "Go"});

        let Ok(Ask::Start(brief)) = parse("start_agent", &asked) else {
            panic!("the brief wasn't read");
        };

        assert!(brief.description.chars().count() <= DESCRIPTION_LENGTH);
        assert!(brief.description.ends_with('…'));
    }

    #[test]
    fn every_listed_tool_can_be_called_and_requires_only_what_it_describes() {
        for tool in definitions().as_array().unwrap() {
            let name = tool["name"].as_str().unwrap();
            assert_ne!(
                parse(name, &json!({"unknown": 1})),
                Err(Unreadable::Tool),
                "{name}"
            );
            for required in tool["inputSchema"]["required"].as_array().unwrap() {
                let field = required.as_str().unwrap();
                assert!(
                    tool["inputSchema"]["properties"][field].is_object(),
                    "{name}.{field}"
                );
            }
        }
    }
}
