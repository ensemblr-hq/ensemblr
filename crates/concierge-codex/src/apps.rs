//! The apps of the user's Codex account as Connectors (ADR 0096).
//!
//! Codex reaches every app the user connected to their account, such as
//! GitHub, Linear or Gmail, through one MCP server of its own, `codex_apps`. Each
//! of its tools names its app in `_meta` and is called `<app>.<tool>`, so a
//! call arrives as `mcp__codex_apps__github.get_issue`. Concierge makes
//! each app a Connector of its own, `Codex GitHub`, as Claude Code makes
//! each claude.ai connector one: [`split`] reports `codex_apps` as one
//! server per app, and [`thread_config`] turns what each app's Connector
//! says into the `apps` table of a thread's config.

use std::collections::BTreeMap;

use concierge_core::{CODEX_APP_PREFIX, ConnectorSetting};
use concierge_harness::{McpServerConfig, McpServerState, McpServerStatus, mcp_tool_prefix};
use serde_json::{Map, Value, json};

use crate::options;

/// The name of Codex's own server for the apps of the user's account.
pub(crate) const SERVER: &str = "codex_apps";

/// What Codex's `default_tools_approval_mode` says to make it ask about
/// every call to an app's tools, so the daemon decides each.
const ASK_EVERY_CALL: &str = "prompt";

/// One app, as its tools describe it.
#[derive(Default)]
struct App {
    ids: Vec<String>,
    tool_prefixes: Vec<String>,
    status: Option<McpServerStatus>,
}

/// `status`, Codex's report of `codex_apps` as `server` holds it, as one
/// server per app, in name order: `Codex <app>`, with the tools of that
/// app named without the app, the ids Codex knows it by and the prefixes
/// of its calls. Apps of one name are one server.
///
/// Asked without a thread, Codex gives `codex_apps` no runtime status; the
/// tools it lists say it answered, so its apps are connected. When it
/// lists no app and didn't connect, it reports one server named
/// `codex_apps` with no ids: its apps are unknown, not gone.
pub(crate) fn split(server: &Value, status: McpServerStatus) -> Vec<McpServerStatus> {
    let answered = server.get("runtimeStatus").is_none_or(Value::is_null) && status.error.is_none();
    let state = if answered {
        McpServerState::Connected
    } else {
        status.state.clone()
    };
    let mut apps: BTreeMap<String, App> = BTreeMap::new();
    let tools = server.get("tools").and_then(Value::as_object);
    for (key, value) in tools.into_iter().flatten() {
        let (Some(app), Some(id)) = (meta(value, "connector_name"), meta(value, "connector_id"))
        else {
            continue;
        };
        let mut tool = options::tool(key, value);
        let app = apps.entry(app.to_owned()).or_default();
        push_new(&mut app.ids, id);
        // shortcut: a tool without `<app>.` is matched by its whole call
        // name, which a longer one could start with; every app Codex 0.163
        // lists names its tools `<app>.<tool>`.
        let prefix = match tool.name.find('.') {
            // `github.` leaves the tool's name and ends the prefix.
            Some(dot) => {
                let namespace: String = tool.name.drain(..=dot).collect();
                format!("{}{namespace}", mcp_tool_prefix(SERVER))
            }
            None => format!("{}{}", mcp_tool_prefix(SERVER), tool.name),
        };
        push_new(&mut app.tool_prefixes, &prefix);
        app.status
            .get_or_insert_with(|| McpServerStatus {
                tools: Vec::new(),
                ..status.clone()
            })
            .tools
            .push(tool);
    }
    if apps.is_empty() {
        let connected = answered || status.state == McpServerState::Connected;
        return if connected {
            Vec::new()
        } else {
            vec![McpServerStatus {
                config: McpServerConfig::CodexApp {
                    ids: Vec::new(),
                    tool_prefixes: Vec::new(),
                },
                ..status
            }]
        };
    }
    apps.into_iter()
        .filter_map(|(name, app)| {
            let mut ids = app.ids;
            ids.sort();
            Some(McpServerStatus {
                name: format!("{CODEX_APP_PREFIX}{name}"),
                state: state.clone(),
                source: Some("codex".to_owned()),
                config: McpServerConfig::CodexApp {
                    ids,
                    tool_prefixes: app.tool_prefixes,
                },
                ..app.status?
            })
        })
        .collect()
}

/// The `apps` table of a thread's config for apps whose Connectors say
/// `settings`, by the app's id. Codex asks about every call to an app's
/// tools, whatever the user's own config says, so the daemon decides each
/// by the Task's Approval mode and Connectors, as it does for Claude Code;
/// an app that is Off is turned off.
pub(crate) fn thread_config(settings: &[(String, ConnectorSetting)]) -> Value {
    let ask = || json!({"default_tools_approval_mode": ASK_EVERY_CALL});
    let mut table = Map::new();
    table.insert("_default".to_owned(), ask());
    for (id, setting) in settings {
        let app = match setting {
            ConnectorSetting::Off => json!({"enabled": false}),
            ConnectorSetting::AskFirst | ConnectorSetting::Allowed => ask(),
        };
        table.insert(id.clone(), app);
    }
    Value::Object(table)
}

/// The text `tool`'s `_meta` holds under `key`, trimmed, when there is some.
fn meta<'a>(tool: &'a Value, key: &str) -> Option<&'a str> {
    let text = tool.get("_meta")?.get(key)?.as_str()?.trim();
    (!text.is_empty()).then_some(text)
}

fn push_new(list: &mut Vec<String>, item: &str) {
    if !list.iter().any(|known| known == item) {
        list.push(item.to_owned());
    }
}

#[cfg(test)]
mod tests {
    use concierge_core::ConnectorSetting;
    use concierge_harness::{McpServerConfig, McpServerState};
    use serde_json::{Value, json};

    use super::thread_config;
    use crate::options::mcp_status;

    fn app_tool(app: &str, id: &str, name: &str) -> Value {
        json!({"name": name, "description": format!("{name} does it"),
               "annotations": {"readOnlyHint": true},
               "_meta": {"connector_id": id, "connector_name": app}})
    }

    #[test]
    fn codex_apps_is_one_connector_per_app_named_after_it() {
        let answer = json!({"data": [{
            "name": "codex_apps", "runtimeStatus": null, "httpOrigin": "https://chatgpt.com",
            "tools": {
                "github.get_issue": app_tool("GitHub", "connector_76", "github.get_issue"),
                "linear.list_issues": app_tool(" Linear ", "asdk_app_69", "linear.list_issues"),
                "github.create_issue": app_tool("GitHub", "connector_76", "github.create_issue"),
                "unclaimed": {"name": "unclaimed"},
            },
        }, {"name": "echo", "runtimeStatus": "connected", "tools": {}}]});

        let servers = mcp_status(&answer);

        let names: Vec<&str> = servers.iter().map(|server| server.name.as_str()).collect();
        assert_eq!(names, ["Codex GitHub", "Codex Linear", "echo"]);
        let github = &servers[0];
        assert_eq!(github.state, McpServerState::Connected);
        assert_eq!(github.source.as_deref(), Some("codex"));
        assert_eq!(
            github.config,
            McpServerConfig::CodexApp {
                ids: vec!["connector_76".to_owned()],
                tool_prefixes: vec!["mcp__codex_apps__github.".to_owned()],
            }
        );
        let mut tools: Vec<&str> = github.tools.iter().map(|tool| tool.name.as_str()).collect();
        tools.sort_unstable();
        assert_eq!(tools, ["create_issue", "get_issue"]);
        assert!(github.tools.iter().all(|tool| tool.read_only));
    }

    #[test]
    fn a_thread_reports_its_apps_as_codex_apps_stands() {
        let answer = json!({"data": [{
            "name": "codex_apps", "runtimeStatus": "starting",
            "tools": {"gmail.search": app_tool("Gmail", "connector_21", "gmail.search")},
        }]});

        let servers = mcp_status(&answer);

        assert_eq!(servers.len(), 1);
        assert_eq!(servers[0].name, "Codex Gmail");
        assert_eq!(servers[0].state, McpServerState::Pending);
    }

    #[test]
    fn apps_codex_couldnt_list_are_unknown_but_no_apps_are_none() {
        let failed = json!({"data": [{"name": "codex_apps", "runtimeStatus": "failed",
                                      "toolsError": "502", "tools": {}}]});
        let none = json!({"data": [{"name": "codex_apps", "runtimeStatus": "connected",
                                    "tools": {}}]});

        let unknown = mcp_status(&failed);

        assert_eq!(unknown.len(), 1);
        assert_eq!(unknown[0].name, "codex_apps");
        assert_eq!(unknown[0].error.as_deref(), Some("502"));
        assert_eq!(
            unknown[0].config,
            McpServerConfig::CodexApp {
                ids: Vec::new(),
                tool_prefixes: Vec::new()
            }
        );
        assert_eq!(mcp_status(&none), []);
    }

    #[test]
    fn every_app_call_asks_the_daemon_and_an_off_app_is_off() {
        let config = thread_config(&[
            ("connector_76".to_owned(), ConnectorSetting::Off),
            ("asdk_app_69".to_owned(), ConnectorSetting::AskFirst),
            ("connector_21".to_owned(), ConnectorSetting::Allowed),
        ]);

        assert_eq!(
            config,
            json!({
                "_default": {"default_tools_approval_mode": "prompt"},
                "connector_76": {"enabled": false},
                "asdk_app_69": {"default_tools_approval_mode": "prompt"},
                "connector_21": {"default_tools_approval_mode": "prompt"},
            })
        );
    }
}
