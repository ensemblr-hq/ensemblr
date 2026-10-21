//! What a `pi --mode rpc` process starts with, from the [`SpawnSettings`] a
//! Claude Code session would start with, and where its session file lives.
//!
//! Pi reads the user's own settings, extensions and `mcp.json` as it always
//! does; the command line only adds to them:
//!
//! - `-e <extension>`: Concierge's extension, which makes Pi ask before
//!   every tool call (ADR 0089). Nothing is installed with `pi install`.
//! - `--session-dir`: the session's own directory under Pi's home, so the
//!   file stays put when the Task's working directory moves, with
//!   `--session-id` for a new session or `--session <file>` to resume one.
//! - `--append-system-prompt`, `--model` and `--thinking` from the
//!   settings.
//! - `CONCIERGE_PI_MCP_SERVERS`: the servers of each `--mcp-config` the
//!   settings name, such as Computer use's (ADR 0022), as `mcp.json`
//!   entries the extension registers. It keeps a token in them off the
//!   command line.
//!
//! The settings only Claude Code reads are left out: its settings JSON, its
//! permission mode, `--add-dir`, `--chrome`, and the state directory.

use std::ffi::OsString;
use std::path::{Path, PathBuf};

use concierge_core::SessionId;
use concierge_harness::SpawnSettings;
use serde_json::{Map, Value};

/// The variable the extension reads the Task's own MCP servers from.
pub(crate) const MCP_SERVERS_VARIABLE: &str = "CONCIERGE_PI_MCP_SERVERS";

/// The directory a session's file lives in: `sessions/concierge-<id>`
/// under Pi's home `pi_home`. One directory per session, so a sandbox can
/// let a Task write its own session and no other (ADR 0089).
#[must_use]
pub fn session_directory(pi_home: &Path, session: SessionId) -> PathBuf {
    pi_home
        .join("sessions")
        .join(format!("concierge-{session}"))
}

/// The file Pi keeps `session` in, `<timestamp>_<id>.jsonl` in its
/// [`session_directory`], or `None` when there is none yet: Pi writes it
/// only once the session takes its first message. The newest wins if
/// there are several.
pub async fn session_file(pi_home: &Path, session: SessionId) -> Option<PathBuf> {
    let suffix = format!("_{session}.jsonl");
    let mut entries = tokio::fs::read_dir(session_directory(pi_home, session))
        .await
        .ok()?;
    let mut found: Option<PathBuf> = None;
    while let Ok(Some(entry)) = entries.next_entry().await {
        let path = entry.path();
        let matches = path
            .file_name()
            .and_then(|name| name.to_str())
            .is_some_and(|name| name.ends_with(&suffix));
        // The timestamp leads the name, so the newest sorts last.
        if matches && found.as_ref().is_none_or(|found| path > *found) {
            found = Some(path);
        }
    }
    found
}

/// Which session a process opens.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Opening<'a> {
    /// A new session under this id.
    New(SessionId),
    /// The session kept in this file.
    Resume(&'a Path),
}

/// The arguments after `pi`.
pub(crate) fn arguments(
    settings: &SpawnSettings,
    extension: &Path,
    directory: &Path,
    opening: Opening<'_>,
) -> Vec<OsString> {
    let mut arguments: Vec<OsString> = vec![
        "--mode".into(),
        "rpc".into(),
        "-e".into(),
        extension.into(),
        "--session-dir".into(),
        directory.into(),
    ];
    match opening {
        Opening::New(id) => arguments.extend(["--session-id".into(), id.to_string().into()]),
        Opening::Resume(file) => arguments.extend(["--session".into(), file.into()]),
    }
    if let Some(prompt) = &settings.append_system_prompt {
        arguments.extend(["--append-system-prompt".into(), prompt.into()]);
    }
    if let Some(model) = &settings.model {
        arguments.extend(["--model".into(), model.into()]);
    }
    if let Some(effort) = settings.effort {
        arguments.extend(["--thinking".into(), effort.word().into()]);
    }
    arguments
}

/// The MCP servers of `configs`, each Claude Code's `--mcp-config`: the
/// JSON `{"mcpServers": {...}}` itself, or the path of a file holding it.
/// Pi takes a program's `command`, `args`, `env` and `cwd`, and an HTTP
/// server's `url` and `headers`. One it can't take, or a file that can't
/// be read, is left out with a warning.
pub(crate) async fn mcp_servers(configs: &[String]) -> Map<String, Value> {
    let mut servers = Map::new();
    for config in configs {
        let text = if config.trim_start().starts_with('{') {
            config.clone()
        } else {
            match tokio::fs::read_to_string(config).await {
                Ok(text) => text,
                Err(error) => {
                    tracing::warn!(%error, path = config, "couldn't read an MCP configuration");
                    continue;
                }
            }
        };
        let Ok(parsed) = serde_json::from_str::<Value>(&text) else {
            tracing::warn!("an MCP configuration isn't JSON; leaving it out");
            continue;
        };
        let listed = parsed.get("mcpServers").and_then(Value::as_object);
        for (name, server) in listed.into_iter().flatten() {
            if let Some(server) = pi_server(server) {
                servers.insert(name.clone(), server);
            } else {
                tracing::warn!(name, "Pi can't reach this MCP server; leaving it out");
            }
        }
    }
    servers
}

/// One server of a `--mcp-config` as Pi's `mcp.json` takes it: a program,
/// or a server reached over streamable HTTP. Pi rejects SSE.
fn pi_server(server: &Value) -> Option<Value> {
    let kind = server.get("type").and_then(Value::as_str);
    let fields: &[&str] = match kind {
        None | Some("stdio") if server.get("command").is_some() => {
            &["command", "args", "env", "cwd"]
        }
        None | Some("http" | "streamable-http") if server.get("url").is_some() => {
            &["url", "headers"]
        }
        _ => return None,
    };
    let pi: Map<String, Value> = fields
        .iter()
        .filter_map(|field| {
            server
                .get(*field)
                .map(|value| ((*field).to_owned(), value.clone()))
        })
        .collect();
    Some(Value::Object(pi))
}

#[cfg(test)]
mod tests {
    use std::ffi::OsString;
    use std::path::Path;

    use concierge_core::{SessionId, ThinkingLevel};
    use concierge_harness::SpawnSettings;
    use serde_json::json;

    use super::{Opening, arguments, mcp_servers, session_directory, session_file};

    fn id() -> SessionId {
        "28a5b85d-1e6e-45f4-a642-61ac2d4563c8".parse().unwrap()
    }

    #[tokio::test]
    async fn mcp_configurations_become_pi_servers_from_json_or_a_file() {
        let directory = tempfile::tempdir().unwrap();
        let file = directory.path().join("mcp.json");
        std::fs::write(
            &file,
            r#"{"mcpServers":{"remote":{"type":"http","url":"https://x","headers":{"A":"b"}},
                "old":{"type":"sse","url":"https://y"}}}"#,
        )
        .unwrap();
        let configs = [
            r#"{"mcpServers":{"computer-use":{"command":"/bin/cu","args":["--mcp"],"env":{"K":"v"}}}}"#
                .to_owned(),
            file.to_string_lossy().into_owned(),
            "/nowhere/mcp.json".to_owned(),
        ];

        let servers = mcp_servers(&configs).await;

        assert_eq!(
            serde_json::Value::Object(servers),
            json!({
                "computer-use": {"command": "/bin/cu", "args": ["--mcp"], "env": {"K": "v"}},
                "remote": {"url": "https://x", "headers": {"A": "b"}},
            })
        );
    }

    #[test]
    fn a_new_session_takes_its_id_and_a_resumed_one_its_file() {
        let settings = SpawnSettings {
            append_system_prompt: Some("You run in Concierge.".to_owned()),
            model: Some("mistral/devstral-medium-latest".to_owned()),
            effort: Some(ThinkingLevel::High),
            ..SpawnSettings::new("/home/user")
        };
        let words = |opening| -> Vec<OsString> {
            arguments(
                &settings,
                Path::new("/data/concierge.ts"),
                Path::new("/pi/sessions/concierge-x"),
                opening,
            )
        };

        assert_eq!(
            words(Opening::New(id())),
            [
                "--mode",
                "rpc",
                "-e",
                "/data/concierge.ts",
                "--session-dir",
                "/pi/sessions/concierge-x",
                "--session-id",
                "28a5b85d-1e6e-45f4-a642-61ac2d4563c8",
                "--append-system-prompt",
                "You run in Concierge.",
                "--model",
                "mistral/devstral-medium-latest",
                "--thinking",
                "high",
            ]
        );
        let resumed = words(Opening::Resume(Path::new(
            "/pi/sessions/concierge-x/a_b.jsonl",
        )));
        assert_eq!(
            resumed[6..8],
            ["--session", "/pi/sessions/concierge-x/a_b.jsonl"]
        );
        let plain = arguments(
            &SpawnSettings::new("/"),
            Path::new("/e.ts"),
            Path::new("/d"),
            Opening::New(id()),
        );
        assert_eq!(plain.len(), 8, "{plain:?}");
    }

    #[tokio::test]
    async fn the_session_file_is_found_by_its_id_in_its_own_directory() {
        let home = tempfile::tempdir().unwrap();
        let directory = session_directory(home.path(), id());
        assert_eq!(
            directory,
            home.path()
                .join("sessions/concierge-28a5b85d-1e6e-45f4-a642-61ac2d4563c8")
        );
        assert_eq!(session_file(home.path(), id()).await, None);

        std::fs::create_dir_all(&directory).unwrap();
        assert_eq!(session_file(home.path(), id()).await, None);
        let older = directory.join(format!("2026-10-21T12-49-15-932Z_{}.jsonl", id()));
        let newer = directory.join(format!("2026-10-22T08-00-00-000Z_{}.jsonl", id()));
        std::fs::write(&older, "").unwrap();
        std::fs::write(&newer, "").unwrap();
        std::fs::write(directory.join("other.jsonl"), "").unwrap();

        assert_eq!(session_file(home.path(), id()).await, Some(newer));
    }
}
