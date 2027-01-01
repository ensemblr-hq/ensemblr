//! What Codex asks and waits for, as Claude Code's permission requests and
//! Questions, and the answers going back.
//!
//! | Codex request | Event | Answer |
//! | --- | --- | --- |
//! | `item/commandExecution/requestApproval` | permission for `Bash` | `{decision}` |
//! | `item/fileChange/requestApproval` | one permission per file; before its item, one deleting `Bash` | `{decision}` once all are answered, or the first no |
//! | `mcpServer/elicitation/request` of kind `mcp_tool_call` | permission for the MCP tool | `{action}` |
//! | `item/tool/requestUserInput` | Questions | `{answers: {<id>: {answers}}}` |
//! | `item/permissions/requestApproval` | none: nothing more is granted | `{permissions: {}}` |
//! | anything else | none | a JSON-RPC error |
//!
//! `serverRequest/resolved` for a request still waiting withdraws its
//! permission requests, as Claude Code's `control_cancel_request` does.

use std::collections::{HashMap, HashSet};

use ensemblr_harness::{
    Event, PATCH_CALL, PermissionDecision, PermissionRequest, PermissionRequestId, QUESTION_TOOL,
    QuestionRequest, SUBAGENT_CALL, SessionError, mcp_tool_prefix,
};
use serde_json::{Map, Value, json};

use super::{Open, Output, Translator, shell, text};
use crate::wire;

/// The requests that wait for the user.
#[derive(Debug, Default)]
pub(super) struct Asks {
    /// By the request's id, as JSON.
    waiting: HashMap<String, Asked>,
    /// The request each permission request belongs to.
    by_permission: HashMap<PermissionRequestId, String>,
}

/// One request Codex waits on an answer to.
#[derive(Debug)]
struct Asked {
    /// The request's own id, for the answer.
    reply_to: Value,
    kind: Kind,
    /// Its permission requests not answered yet.
    open: Vec<PermissionRequestId>,
}

#[derive(Debug)]
enum Kind {
    /// A command. Codex 0.163 takes `decline` and goes on without it even
    /// when its `availableDecisions` leave `decline` out.
    Command,
    FileChange,
    McpTool,
    /// Questions: each one's text and Codex's id for it, and the call the
    /// answer is the result of.
    Question {
        questions: Vec<(String, String)>,
        call: String,
    },
}

impl Translator {
    /// Turns Codex's request `id` for `method`, with `params`, into what the
    /// daemon is asked, pushed to `out`.
    ///
    /// A file change asked about before Codex said what it changes could
    /// delete anything under its root, so it is asked as a delete, which the
    /// daemon never lets through unasked. Holding it for the item could wait
    /// forever: a request for a root may have no item.
    pub(super) fn server_request(
        &mut self,
        id: &Value,
        method: &str,
        params: &Value,
        out: &mut Vec<Output>,
    ) {
        let parent = self.parent_of(params).flatten();
        match method {
            "item/commandExecution/requestApproval" => {
                let call = text(params.get("itemId")).to_owned();
                let input = json!({"command": shell::script(text(params.get("command")))});
                self.call(&call, parent.as_deref(), "Bash", input.clone(), out);
                let reason = params.get("reason").and_then(Value::as_str);
                let asked = vec![permission("Bash", input, Some(call), reason)];
                self.ask(id, Kind::Command, asked, parent.as_deref(), out);
            }
            "item/fileChange/requestApproval" => {
                let item = text(params.get("itemId"));
                let reason = params.get("reason").and_then(Value::as_str);
                let asked: Vec<_> = self
                    .file_calls
                    .get(item)
                    .into_iter()
                    .flatten()
                    .map(|(call, tool, input)| {
                        let mut asked = permission(tool, input.clone(), Some(call.clone()), reason);
                        asked.extra.insert(PATCH_CALL.to_owned(), item.into());
                        asked
                    })
                    .collect();
                let asked = if asked.is_empty() {
                    let root = params
                        .get("grantRoot")
                        .and_then(Value::as_str)
                        .filter(|root| !root.is_empty())
                        .unwrap_or(".");
                    let input = json!({
                        "command": format!("rm -- {}", shell::quote(root)),
                        "description": "Codex asks to change files here without saying which; it may delete some.",
                    });
                    vec![permission("Bash", input, None, reason)]
                } else {
                    asked
                };
                self.ask(id, Kind::FileChange, asked, parent.as_deref(), out);
            }
            "mcpServer/elicitation/request" => self.elicitation(id, params, parent.as_deref(), out),
            "item/tool/requestUserInput" => self.questions(id, params, parent.as_deref(), out),
            "item/permissions/requestApproval" => {
                tracing::debug!("codex asked for more permissions; granting none");
                let answer = json!({"permissions": {}, "scope": "turn"});
                out.push(Output::Send(wire::reply(id, answer)));
            }
            _ => {
                tracing::warn!(method, "codex asked something Concierge doesn't support");
                let message = format!("Concierge doesn't support {method}");
                out.push(Output::Send(wire::error_reply(
                    id,
                    wire::METHOD_NOT_FOUND,
                    &message,
                )));
            }
        }
    }

    /// An MCP tool call waiting for approval, which Codex asks as an
    /// elicitation, for the Subagent that the call `parent` started or for
    /// itself. A server's own elicitation is declined: Concierge has no form
    /// to show it in.
    ///
    /// It is about the open call of the same thread, tool and arguments, as far
    /// as it says. With none, or with calls of several tools, it is named after
    /// the tool it names, which the daemon's Connector checks and its delete
    /// check read like any other.
    fn elicitation(
        &mut self,
        id: &Value,
        params: &Value,
        parent: Option<&str>,
        out: &mut Vec<Output>,
    ) {
        let approval = params
            .pointer("/_meta/codex_approval_kind")
            .and_then(Value::as_str);
        if approval != Some("mcp_tool_call") {
            tracing::debug!("declining an MCP server's elicitation");
            out.push(Output::Send(wire::reply(id, json!({"action": "decline"}))));
            return;
        }
        let prefix = mcp_tool_prefix(text(params.get("serverName")));
        let named = elicited_tool(params).map(|tool| format!("{prefix}{tool}"));
        let arguments = params.pointer("/_meta/tool_params");
        let matching: Vec<&Open> = self
            .open
            .iter()
            .filter(|open| {
                open.parent.as_deref() == parent
                    && open.tool.starts_with(&prefix)
                    && named.as_ref().is_none_or(|named| open.tool == *named)
                    && arguments.is_none_or(|arguments| open.input == *arguments)
            })
            .collect();
        let one_tool = matching
            .last()
            .filter(|newest| matching.iter().all(|open| open.tool == newest.tool));
        let asked = if let Some(open) = one_tool {
            permission(
                &open.tool,
                open.input.clone(),
                Some(open.call.clone()),
                None,
            )
        } else {
            let tool = named.unwrap_or_else(|| format!("{prefix}{UNKNOWN_TOOL}"));
            let input = arguments.cloned().unwrap_or(json!({}));
            permission(&tool, input, None, None)
        };
        self.ask(id, Kind::McpTool, vec![asked], parent, out);
    }

    fn questions(
        &mut self,
        id: &Value,
        params: &Value,
        parent: Option<&str>,
        out: &mut Vec<Output>,
    ) {
        let asked: Vec<&Value> = params
            .get("questions")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .collect();
        let questions: Vec<Value> = asked
            .iter()
            .map(|question| {
                let options: Vec<Value> = question
                    .get("options")
                    .and_then(Value::as_array)
                    .into_iter()
                    .flatten()
                    .map(|option| {
                        json!({
                            "label": text(option.get("label")),
                            "description": text(option.get("description")),
                        })
                    })
                    .collect();
                json!({
                    "question": text(question.get("question")),
                    "header": text(question.get("header")),
                    "multiSelect": false,
                    "options": options,
                })
            })
            .collect();
        let input = json!({"questions": questions});
        let call = text(params.get("itemId")).to_owned();
        let key = id.to_string();
        let permission_id = PermissionRequestId::new(format!("codex-{key}"));
        // Answers come back keyed by a Question's text, so two of the same
        // text can't be told apart: neither is asked.
        let distinct = asked
            .iter()
            .map(|question| text(question.get("question")))
            .collect::<HashSet<_>>()
            .len()
            == asked.len();
        let Some(request) =
            QuestionRequest::read(permission_id.clone(), &input, Some(call.clone()))
                .filter(|_| distinct)
        else {
            out.push(Output::Send(wire::reply(id, json!({"answers": {}}))));
            return;
        };
        self.call(&call, parent, QUESTION_TOOL, input, out);
        let questions = asked
            .iter()
            .map(|question| {
                (
                    text(question.get("question")).to_owned(),
                    text(question.get("id")).to_owned(),
                )
            })
            .collect();
        self.asks
            .by_permission
            .insert(permission_id.clone(), key.clone());
        self.asks.waiting.insert(
            key,
            Asked {
                reply_to: id.clone(),
                kind: Kind::Question { questions, call },
                open: vec![permission_id],
            },
        );
        out.push(Output::Event(Event::Question(request)));
    }

    /// Hands on `asked` as permission requests, each under its own id, and
    /// remembers they answer Codex's request `id`. Each names the Subagent that
    /// asks by `parent`, the call that started it, when one does.
    fn ask(
        &mut self,
        id: &Value,
        kind: Kind,
        asked: Vec<PermissionRequest>,
        parent: Option<&str>,
        out: &mut Vec<Output>,
    ) {
        let key = id.to_string();
        let many = asked.len() > 1;
        let mut open = Vec::with_capacity(asked.len());
        for (index, mut request) in asked.into_iter().enumerate() {
            request.id = PermissionRequestId::new(if many {
                format!("codex-{key}-{index}")
            } else {
                format!("codex-{key}")
            });
            request
                .extra
                .extend(parent.map(|call| (SUBAGENT_CALL.to_owned(), call.into())));
            self.asks
                .by_permission
                .insert(request.id.clone(), key.clone());
            open.push(request.id.clone());
            out.push(Output::Event(Event::PermissionRequest(request)));
        }
        self.asks.waiting.insert(
            key,
            Asked {
                reply_to: id.clone(),
                kind,
                open,
            },
        );
    }

    pub(super) fn answer_ask(
        &mut self,
        id: &PermissionRequestId,
        decision: &PermissionDecision,
        out: &mut Vec<Output>,
    ) -> Result<(), SessionError> {
        let unknown = || SessionError::UnknownPermissionRequest(id.clone());
        let key = self.asks.by_permission.remove(id).ok_or_else(unknown)?;
        let asked = self.asks.waiting.get_mut(&key).ok_or_else(unknown)?;
        asked.open.retain(|open| open != id);
        let allowed = matches!(decision, PermissionDecision::Allow { .. });
        if allowed && !asked.open.is_empty() && !matches!(asked.kind, Kind::Question { .. }) {
            // The other files of the change still wait for theirs.
            return Ok(());
        }
        let Some(asked) = self.asks.waiting.remove(&key) else {
            return Err(unknown());
        };
        for withdrawn in &asked.open {
            self.asks.by_permission.remove(withdrawn);
            out.push(Output::Event(Event::PermissionCancelled(withdrawn.clone())));
        }
        let answer = match (&asked.kind, decision) {
            (Kind::Question { questions, call }, decision) => {
                let (answer, result, refused) = answered(questions, decision);
                self.finish(call, result.into(), refused, out);
                answer
            }
            (Kind::McpTool, PermissionDecision::Allow { .. }) => {
                json!({"action": "accept", "content": {}})
            }
            (Kind::McpTool, PermissionDecision::Deny { interrupt, .. }) => {
                json!({"action": if *interrupt { "cancel" } else { "decline" }})
            }
            (_, PermissionDecision::Allow { .. }) => json!({"decision": "accept"}),
            (_, PermissionDecision::Deny { interrupt, .. }) => {
                json!({"decision": if *interrupt { "cancel" } else { "decline" }})
            }
        };
        out.push(Output::Send(wire::reply(&asked.reply_to, answer)));
        Ok(())
    }

    /// Codex no longer waits on its request: it was answered, or the turn
    /// ended. One still waiting here is withdrawn.
    pub(super) fn resolved(&mut self, params: &Value, out: &mut Vec<Output>) {
        let Some(id) = params.get("requestId") else {
            return;
        };
        let Some(asked) = self.asks.waiting.remove(&id.to_string()) else {
            return;
        };
        for withdrawn in asked.open {
            self.asks.by_permission.remove(&withdrawn);
            out.push(Output::Event(Event::PermissionCancelled(withdrawn)));
        }
    }
}

/// A permission request to use `tool` with `input`; its id comes later.
fn permission(
    tool: &str,
    input: Value,
    call: Option<String>,
    reason: Option<&str>,
) -> PermissionRequest {
    PermissionRequest {
        id: PermissionRequestId::new(String::new()),
        tool_name: tool.to_owned(),
        input,
        tool_use_id: call,
        display_name: None,
        description: None,
        decision_reason: reason.map(str::to_owned),
        blocked_path: None,
        agent_id: None,
        extra: Map::new(),
    }
}

/// The tool an MCP approval is named after when it names none.
const UNKNOWN_TOOL: &str = "unknown_tool";

/// The tool an MCP approval asks about: its `_meta.tool_name`, or the one
/// its message names, which Codex 0.163 words `… to run tool "<tool>"?`.
fn elicited_tool(params: &Value) -> Option<String> {
    if let Some(tool) = params
        .pointer("/_meta/tool_name")
        .and_then(Value::as_str)
        .filter(|tool| !tool.is_empty())
    {
        return Some(tool.to_owned());
    }
    let (_, rest) = text(params.get("message")).split_once("to run tool \"")?;
    let (tool, _) = rest.split_once('"')?;
    (!tool.is_empty()).then(|| tool.to_owned())
}

/// Codex's answer to Questions, the call's result, and whether the user
/// declined. An allow carries the answers [`QuestionRequest::answer`]
/// wrote into the input, keyed by each Question's text.
fn answered(
    questions: &[(String, String)],
    decision: &PermissionDecision,
) -> (Value, String, bool) {
    let given = match decision {
        PermissionDecision::Allow {
            updated_input: Some(input),
        } => input.get("answers").and_then(Value::as_object),
        PermissionDecision::Allow {
            updated_input: None,
        }
        | PermissionDecision::Deny { .. } => None,
    };
    let Some(given) = given else {
        return (
            json!({"answers": {}}),
            "The user declined to answer.".to_owned(),
            true,
        );
    };
    let mut answers = Map::new();
    let mut lines = Vec::new();
    for (question, id) in questions {
        if let Some(answer) = given.get(question).and_then(Value::as_str) {
            answers.insert(id.clone(), json!({"answers": [answer]}));
            lines.push(format!("“{question}” = “{answer}”"));
        }
    }
    let result = format!("The user answered: {}", lines.join(", "));
    (json!({"answers": answers}), result, false)
}
