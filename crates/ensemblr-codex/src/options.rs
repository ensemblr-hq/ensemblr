//! What Codex offers and reports, as Claude Code's shapes: its models from
//! `model/list`, its skills from `skills/list`, which the composer offers
//! as slash commands, and its MCP servers from `mcpServerStatus/list`.

use std::path::{Path, PathBuf};

use ensemblr_base::ThinkingLevel;
use ensemblr_harness::{
    McpServerConfig, McpServerState, McpServerStatus, McpTool, ModelOption, SessionOptions,
    SlashCommand,
};
use serde_json::{Map, Value};

use crate::apps;

/// Where [`ModelOption::thinking_levels`] reads a model's levels.
const EFFORT_LEVELS_KEY: &str = "supportedEffortLevels";

/// The models in `model/list`'s answer that aren't hidden, and which of
/// them is Codex's default. Their efforts are the ones Concierge has a
/// [`ThinkingLevel`] for; `ultra`, `minimal` and `none` are left out.
/// Its commands come later, from [`skills`].
///
/// shortcut: only the first page is read; follow `nextCursor` if Codex
/// ever lists more models than fit one.
pub(crate) fn models(answer: &Value) -> (SessionOptions, Option<String>) {
    let listed = answer
        .get("data")
        .and_then(Value::as_array)
        .map(Vec::as_slice)
        .unwrap_or_default();
    let mut default = None;
    let mut models = Vec::new();
    for model in listed {
        let Some(id) = model.get("id").and_then(Value::as_str) else {
            continue;
        };
        if model.get("hidden").and_then(Value::as_bool) == Some(true) {
            continue;
        }
        if model.get("isDefault").and_then(Value::as_bool) == Some(true) {
            default = Some(id.to_owned());
        }
        let levels: Vec<Value> = model
            .get("supportedReasoningEfforts")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .filter_map(|effort| effort.get("reasoningEffort").and_then(Value::as_str))
            .filter(|word| ThinkingLevel::from_word(word).is_some())
            .map(Value::from)
            .collect();
        let mut extra = Map::new();
        extra.insert(EFFORT_LEVELS_KEY.to_owned(), Value::Array(levels));
        for field in ["defaultReasoningEffort", "isDefault"] {
            if let Some(value) = model.get(field) {
                extra.insert(field.to_owned(), value.clone());
            }
        }
        models.push(ModelOption {
            value: id.to_owned(),
            display_name: text(model, "displayName").unwrap_or_else(|| id.to_owned()),
            description: text(model, "description").unwrap_or_default(),
            extra,
        });
    }
    let options = SessionOptions {
        models,
        commands: Vec::new(),
    };
    (options, default)
}

/// A skill Codex can load into a turn: what `/<name>` runs.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Skill {
    pub(crate) name: String,
    /// Its `SKILL.md`, which a turn's `skill` input names.
    pub(crate) path: String,
    description: String,
    /// Whether it is Ensemblr's own copy of a bundled Factory command.
    pub(crate) staged: bool,
}

impl Skill {
    /// The skill as the composer lists it.
    pub(crate) fn command(&self) -> SlashCommand {
        SlashCommand {
            name: self.name.clone(),
            description: self.description.clone(),
            argument_hint: String::new(),
            terminal_only: false,
        }
    }
}

/// The enabled skills in `skills/list`'s answer, each name once: the first
/// Codex lists, which is the nearest scope's (a repository's before the
/// user's). Each says what it does in its shortest words.
///
/// A name in `factory` is a bundled command: only the skill at its staged
/// `SKILL.md` takes it, wherever Codex lists that one.
pub(crate) fn skills(answer: &Value, factory: &[(String, PathBuf)]) -> Vec<Skill> {
    let listed = answer
        .get("data")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|entry| entry.get("skills").and_then(Value::as_array))
        .flatten();
    let mut skills: Vec<Skill> = Vec::new();
    for skill in listed {
        let (Some(name), Some(path)) = (text(skill, "name"), text(skill, "path")) else {
            continue;
        };
        let enabled = skill.get("enabled").and_then(Value::as_bool) != Some(false);
        let expected = factory.iter().find(|(command, _)| *command == name);
        let staged = expected.is_some_and(|(_, file)| same_file(&path, file));
        if !enabled || expected.is_some() != staged || skills.iter().any(|known| known.name == name)
        {
            continue;
        }
        let said = |value: Option<&Value>, key| {
            value
                .and_then(|value| text(value, key))
                .filter(|said| !said.trim().is_empty())
        };
        let description = said(skill.get("interface"), "shortDescription")
            .or_else(|| said(Some(skill), "shortDescription"))
            .or_else(|| said(Some(skill), "description"))
            .unwrap_or_default();
        skills.push(Skill {
            name,
            path,
            description,
            staged,
        });
    }
    skills
}

/// Whether `listed` is the file at `expected`, symlinks resolved, since Codex
/// may list the real path of a file Ensemblr staged under a linked one.
fn same_file(listed: &str, expected: &Path) -> bool {
    let resolved = |path: &Path| std::fs::canonicalize(path).unwrap_or_else(|_| path.to_owned());
    resolved(Path::new(listed)) == resolved(expected)
}

/// The servers in `mcpServerStatus/list`'s answer, in its order, with
/// Codex's `codex_apps` as one server per app of the user's account
/// ([`apps::split`]). Codex says how each is reached only as an HTTP
/// origin.
pub(crate) fn mcp_status(answer: &Value) -> Vec<McpServerStatus> {
    answer
        .get("data")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .flat_map(|server| {
            let Some(name) = text(server, "name") else {
                return Vec::new();
            };
            let status = McpServerStatus {
                name,
                state: state(server.get("runtimeStatus").and_then(Value::as_str)),
                error: text(server, "toolsError"),
                error_code: None,
                scope: None,
                source: None,
                config: match text(server, "httpOrigin") {
                    Some(url) => McpServerConfig::Http { url },
                    None => McpServerConfig::Other { kind: None },
                },
                tools: tools(server.get("tools")),
            };
            if status.name == apps::SERVER {
                apps::split(server, status)
            } else {
                vec![status]
            }
        })
        .collect()
}

fn state(status: Option<&str>) -> McpServerState {
    match status {
        Some("connected") => McpServerState::Connected,
        Some("failed" | "cancelled") => McpServerState::Failed,
        Some("authenticationRequired") => McpServerState::NeedsAuth,
        Some("starting" | "notStarted") | None => McpServerState::Pending,
        Some("disabled") => McpServerState::Disabled,
        Some(other) => McpServerState::Other(other.to_owned()),
    }
}

/// The tools of a server, which Codex keys by name.
fn tools(tools: Option<&Value>) -> Vec<McpTool> {
    tools
        .and_then(Value::as_object)
        .into_iter()
        .flatten()
        .map(|(key, value)| tool(key, value))
        .collect()
}

/// The tool Codex keys `key`.
pub(crate) fn tool(key: &str, tool: &Value) -> McpTool {
    let flag = |name: &str| {
        tool.pointer(&format!("/annotations/{name}"))
            .and_then(Value::as_bool)
            .unwrap_or(false)
    };
    McpTool {
        name: text(tool, "name").unwrap_or_else(|| key.to_owned()),
        description: text(tool, "description"),
        read_only: flag("readOnlyHint"),
        destructive: flag("destructiveHint"),
    }
}

fn text(value: &Value, key: &str) -> Option<String> {
    value.get(key).and_then(Value::as_str).map(str::to_owned)
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use ensemblr_base::ThinkingLevel;
    use ensemblr_harness::{McpServerConfig, McpServerState};
    use serde_json::json;

    use super::{mcp_status, models, skills};

    #[test]
    fn skills_are_listed_once_each_in_their_shortest_words() {
        let answer = json!({"data": [{"cwd": "/repo", "errors": [], "skills": [
            {"name": "review", "path": "/repo/.agents/skills/review/SKILL.md", "enabled": true,
             "scope": "repo", "description": "Reviews the diff in detail",
             "interface": {"shortDescription": "Reviews the diff"}},
            {"name": "review", "path": "/home/.codex/skills/review/SKILL.md", "enabled": true,
             "scope": "user", "description": "Another review"},
            {"name": "off", "path": "/home/.codex/skills/off/SKILL.md", "enabled": false,
             "scope": "user", "description": "Turned off"},
            {"name": "plan", "path": "/home/.codex/skills/plan/SKILL.md", "enabled": true,
             "scope": "user", "shortDescription": "", "description": "Plans the work"},
        ]}]});

        let skills = skills(&answer, &[]);

        let names: Vec<&str> = skills.iter().map(|skill| skill.name.as_str()).collect();
        assert_eq!(names, ["review", "plan"]);
        assert_eq!(skills[0].path, "/repo/.agents/skills/review/SKILL.md");
        assert_eq!(skills[0].command().description, "Reviews the diff");
        assert_eq!(skills[1].command().description, "Plans the work");
        assert_eq!(super::skills(&json!({}), &[]), []);
    }

    #[test]
    fn a_bundled_command_is_only_its_staged_skill() {
        let skill = |name: &str, path: &str| {
            json!({"name": name, "path": path, "enabled": true, "description": "d"})
        };
        let answer = json!({"data": [{"skills": [
            skill("factory:maintain", "/theirs/maintain/SKILL.md"),
            skill("factory:maintain", "/staged/maintain/SKILL.md"),
            skill("factory:build", "/theirs/build/SKILL.md"),
            skill("build", "/home/.codex/skills/build/SKILL.md"),
        ]}]});
        let factory = ["maintain", "build"].map(|name| {
            (
                format!("factory:{name}"),
                PathBuf::from(format!("/staged/{name}/SKILL.md")),
            )
        });

        let listed: Vec<(String, String, bool)> = skills(&answer, &factory)
            .into_iter()
            .map(|skill| (skill.name, skill.path, skill.staged))
            .collect();

        assert_eq!(
            listed,
            [
                (
                    "factory:maintain".to_owned(),
                    "/staged/maintain/SKILL.md".to_owned(),
                    true
                ),
                (
                    "build".to_owned(),
                    "/home/.codex/skills/build/SKILL.md".to_owned(),
                    false
                ),
            ]
        );
    }

    #[test]
    fn models_offer_the_thinking_levels_concierge_knows() {
        let answer = json!({"data": [
            {"id": "gpt-6.1-sol", "displayName": "GPT-6.1-Sol", "description": "Workhorse.",
             "isDefault": true, "hidden": false, "defaultReasoningEffort": "low",
             "supportedReasoningEfforts": [{"reasoningEffort": "low"}, {"reasoningEffort": "max"},
                                           {"reasoningEffort": "ultra"}]},
            {"id": "secret", "hidden": true},
            {"id": "gpt-6-luna", "supportedReasoningEfforts": [{"reasoningEffort": "minimal"}]},
        ], "nextCursor": null});

        let (options, default) = models(&answer);

        assert_eq!(default.as_deref(), Some("gpt-6.1-sol"));
        let values: Vec<&str> = options.models.iter().map(|m| m.value.as_str()).collect();
        assert_eq!(values, ["gpt-6.1-sol", "gpt-6-luna"]);
        assert_eq!(options.models[0].display_name, "GPT-6.1-Sol");
        assert_eq!(
            options.models[0].thinking_levels(),
            Some(vec![ThinkingLevel::Low, ThinkingLevel::Max])
        );
        assert_eq!(options.models[1].thinking_levels(), Some(Vec::new()));
        assert_eq!(options.commands, []);
    }

    #[test]
    fn mcp_servers_report_their_state_and_tools() {
        let answer = json!({"data": [
            {"name": "echo", "runtimeStatus": "connected", "httpOrigin": null,
             "tools": {"echo": {"name": "echo", "description": "Echo text back",
                                "annotations": {"readOnlyHint": true}}}},
            {"name": "broken", "runtimeStatus": "failed", "toolsError": "exited"},
            {"name": "remote", "runtimeStatus": "authenticationRequired",
             "httpOrigin": "https://mcp.example.com"},
        ]});

        let servers = mcp_status(&answer);

        assert_eq!(servers.len(), 3);
        assert_eq!(servers[0].state, McpServerState::Connected);
        assert_eq!(servers[0].tools[0].name, "echo");
        assert!(servers[0].tools[0].read_only);
        assert_eq!(servers[1].state, McpServerState::Failed);
        assert_eq!(servers[1].error.as_deref(), Some("exited"));
        assert_eq!(servers[2].state, McpServerState::NeedsAuth);
        assert_eq!(
            servers[2].config,
            McpServerConfig::Http {
                url: "https://mcp.example.com".to_owned()
            }
        );
    }
}
