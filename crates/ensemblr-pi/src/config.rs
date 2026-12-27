//! What a `pi --mode rpc` process starts with, from the [`SpawnSettings`] a
//! Claude Code session would start with, and where its session file lives.
//!
//! Pi reads the user's own settings, extensions and `mcp.json` as it always
//! does; the command line only adds to them:
//!
//! - `-e <extension>`: Concierge's extension, which makes Pi ask before
//!   every tool call (ADR 0089), then one `-e` for each of the caller's
//!   [`SpawnSettings::extensions`]. Nothing is installed with `pi install`.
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
use std::io::{self, ErrorKind};
use std::path::{Path, PathBuf};

use ensemblr_base::SessionId;
use ensemblr_harness::SpawnSettings;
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
///
/// Only a regular file in a directory that isn't a link counts. A Task
/// below Full access can write its session's directory, so a link there
/// could point a later, unsandboxed Pi at any file to append to.
pub async fn session_file(pi_home: &Path, session: SessionId) -> Option<PathBuf> {
    let suffix = format!("_{session}.jsonl");
    let directory = session_directory(pi_home, session);
    let metadata = tokio::fs::symlink_metadata(&directory).await.ok()?;
    if !metadata.is_dir() {
        return None;
    }
    let mut entries = tokio::fs::read_dir(directory).await.ok()?;
    let mut found: Option<PathBuf> = None;
    while let Ok(Some(entry)) = entries.next_entry().await {
        let path = entry.path();
        // The entry's own type: a link isn't followed.
        let regular = entry.file_type().await.is_ok_and(|kind| kind.is_file());
        let matches = regular
            && path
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

/// Checks that what is at `session`'s [`session_directory`] is a
/// directory, not a link a sandboxed Task put in its place, and makes it
/// when it isn't there and `make` says to. Nothing in the way is followed.
///
/// # Errors
///
/// [`ErrorKind::InvalidInput`] when a link or a file is in the way, and
/// whatever stopped the directory being made.
pub(crate) async fn ensure_session_directory(
    pi_home: &Path,
    session: SessionId,
    make: bool,
) -> io::Result<PathBuf> {
    let directory = session_directory(pi_home, session);
    match tokio::fs::symlink_metadata(&directory).await {
        Ok(metadata) if metadata.is_dir() => return Ok(directory),
        Ok(_) => return Err(not_a_directory()),
        Err(error) if error.kind() == ErrorKind::NotFound && !make => return Ok(directory),
        Err(error) if error.kind() == ErrorKind::NotFound => {}
        Err(error) => return Err(error),
    }
    if let Some(parent) = directory.parent() {
        tokio::fs::create_dir_all(parent).await?;
    }
    // Only the last step: a link that appears there meanwhile makes this
    // fail rather than be followed.
    match tokio::fs::create_dir(&directory).await {
        Ok(()) => Ok(directory),
        Err(error) if error.kind() == ErrorKind::AlreadyExists => {
            let metadata = tokio::fs::symlink_metadata(&directory).await?;
            if metadata.is_dir() {
                Ok(directory)
            } else {
                Err(not_a_directory())
            }
        }
        Err(error) => Err(error),
    }
}

fn not_a_directory() -> io::Error {
    io::Error::new(
        ErrorKind::InvalidInput,
        "a link or a file is where the session's directory should be",
    )
}

/// Which session a process opens.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Opening<'a> {
    /// A new session under this id.
    New(SessionId),
    /// The session kept in this file.
    Resume(&'a Path),
}

/// Returns the arguments after `pi` from `settings`, `extension`, the session's directory
/// and its `opening`; each configured plugin contributes one skills root.
///
/// The caller's extensions follow the driver's (Ensemblr's control
/// extension). Its skills sit beside the user's own, which Pi still
/// discovers (ADR 0090); Pi looks for a `SKILL.md` in each directory under a
/// root.
pub(crate) fn arguments(
    settings: &SpawnSettings,
    extension: &Path,
    directory: &Path,
    opening: Opening<'_>,
) -> Vec<OsString> {
    let mut arguments: Vec<OsString> =
        vec!["--mode".into(), "rpc".into(), "-e".into(), extension.into()];
    for extra in &settings.extensions {
        arguments.extend(["-e".into(), extra.into()]);
    }
    arguments.extend(["--session-dir".into(), directory.into()]);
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
    for root in settings.skill_roots() {
        arguments.extend(["--skill".into(), root.into()]);
    }
    arguments
}

/// One server of a `--mcp-config` as Pi's `mcp.json` takes it: a program,
/// or a server reached over streamable HTTP. Pi rejects SSE. Its tools are
/// declared to the model (`"exposure": "direct"`), so they don't turn
/// `codemode` on, as Pi's default exposure does.
pub(crate) fn pi_server(server: &Value) -> Option<Value> {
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
        .chain([("exposure".to_owned(), Value::from("direct"))])
        .collect();
    Some(Value::Object(pi))
}

#[cfg(test)]
mod tests {
    use std::ffi::OsString;
    use std::path::{Path, PathBuf};

    use ensemblr_base::{SessionId, ThinkingLevel};
    use ensemblr_harness::SpawnSettings;
    use serde_json::json;

    use super::{
        Opening, arguments, ensure_session_directory, pi_server, session_directory, session_file,
    };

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

        let servers = ensemblr_harness::mcp_servers(&configs, "Pi", pi_server).await;

        assert_eq!(
            serde_json::Value::Object(servers),
            json!({
                "computer-use": {"command": "/bin/cu", "args": ["--mcp"], "env": {"K": "v"},
                                 "exposure": "direct"},
                "remote": {"url": "https://x", "headers": {"A": "b"}, "exposure": "direct"},
            })
        );
    }

    /// Checks Pi receives its session identity, plugin root and configured model.
    #[test]
    fn a_new_session_takes_its_id_and_a_resumed_one_its_file() {
        let settings = SpawnSettings {
            append_system_prompt: Some("You run in Concierge.".to_owned()),
            model: Some("mistral/devstral-medium-latest".to_owned()),
            effort: Some(ThinkingLevel::High),
            skills: vec!["/data/skills".into()],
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
                "--skill",
                "/data/skills/skills",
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

    #[test]
    fn the_callers_extensions_load_after_the_drivers_own() {
        let settings = SpawnSettings {
            extensions: vec!["/data/control/ensemblr-control.ts".into()],
            ..SpawnSettings::new("/")
        };

        let words = arguments(
            &settings,
            Path::new("/data/concierge.ts"),
            Path::new("/d"),
            Opening::New(id()),
        );

        assert_eq!(
            words[..8],
            [
                "--mode",
                "rpc",
                "-e",
                "/data/concierge.ts",
                "-e",
                "/data/control/ensemblr-control.ts",
                "--session-dir",
                "/d",
            ]
        );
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

    #[tokio::test]
    async fn a_link_is_never_a_session_file_nor_its_directory() {
        let home = tempfile::tempdir().unwrap();
        let target = home.path().join("shell-profile");
        std::fs::write(&target, "").unwrap();
        let directory = session_directory(home.path(), id());
        std::fs::create_dir_all(&directory).unwrap();
        let planted = directory.join(format!("2099-01-01T00-00-00-000Z_{}.jsonl", id()));
        std::os::unix::fs::symlink(&target, &planted).unwrap();

        assert_eq!(session_file(home.path(), id()).await, None);

        std::fs::remove_dir_all(&directory).unwrap();
        let elsewhere = home.path().join("elsewhere");
        std::fs::create_dir(&elsewhere).unwrap();
        std::fs::write(
            elsewhere.join(format!("2026-10-21T12-49-15-932Z_{}.jsonl", id())),
            "",
        )
        .unwrap();
        std::os::unix::fs::symlink(&elsewhere, &directory).unwrap();

        assert_eq!(session_file(home.path(), id()).await, None);
        let refused = ensure_session_directory(home.path(), id(), true)
            .await
            .unwrap_err();
        assert_eq!(refused.kind(), std::io::ErrorKind::InvalidInput);
        let checked = ensure_session_directory(home.path(), id(), false).await;
        assert!(checked.is_err(), "{checked:?}");
    }

    #[tokio::test]
    async fn the_session_directory_is_made_only_when_asked_and_then_kept() {
        let home = tempfile::tempdir().unwrap();
        let directory = session_directory(home.path(), id());

        let checked = ensure_session_directory(home.path(), id(), false)
            .await
            .unwrap();
        assert!(!directory.exists());
        let made = ensure_session_directory(home.path(), id(), true)
            .await
            .unwrap();
        let again = ensure_session_directory(home.path(), id(), true)
            .await
            .unwrap();

        assert_eq!(checked, directory);
        assert_eq!(made, directory);
        assert_eq!(again, directory);
        assert!(directory.is_dir());
    }

    /// Passes every skills root as its own CLI option, including the zero-root case.
    #[test]
    fn every_plugin_directory_gets_its_own_skill_flag() {
        for paths in [vec![], vec!["/one"], vec!["/one", "/two"]] {
            let settings = SpawnSettings {
                skills: paths.iter().map(PathBuf::from).collect(),
                ..SpawnSettings::new("/workspace")
            };
            let args = arguments(
                &settings,
                Path::new("/extension.ts"),
                Path::new("/sessions"),
                Opening::New(ensemblr_harness::SessionStart::new_session().session_id()),
            );
            let roots: Vec<_> = args
                .windows(2)
                .filter(|pair| pair[0] == "--skill")
                .map(|pair| pair[1].to_string_lossy().into_owned())
                .collect();
            assert_eq!(
                roots,
                paths
                    .iter()
                    .map(|path| format!("{path}/skills"))
                    .collect::<Vec<_>>()
            );
        }
    }
}
