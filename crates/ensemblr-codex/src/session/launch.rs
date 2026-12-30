//! How a `codex app-server` process is started for a session.

use std::io::{self, ErrorKind};
use std::path::Path;
use std::process::Stdio;
use std::sync::Arc;

use ensemblr_base::SessionId;
use ensemblr_harness::{
    GroupLedger, HarnessProcess, SessionError, SpawnSettings, StartError, apply_environment,
};
use serde_json::Value;

use super::CodexSession;
use crate::codex::Codex;
use crate::config;
use crate::gate::{FAILURE_POLICY_SINCE, Relay};
use crate::translate::Translator;

/// Starts `codex`'s app-server for a session under `id` with `settings`, in a
/// process group of its own, so stopping a session also stops the commands and
/// MCP servers Codex started, as for `claude`. The caller's environment stands
/// over everything else (phase 6, D1). A gate is opened before the process, so
/// one that can't open fails the start. Returns the attached session, with no
/// thread yet.
///
/// # Errors
///
/// Why native-memory detection, the gate or the process couldn't be set up.
pub(super) async fn spawn(
    codex: &Codex,
    ledger: Option<Arc<dyn GroupLedger>>,
    settings: &SpawnSettings,
    id: SessionId,
) -> Result<CodexSession, StartError> {
    let spawn_error = |source| StartError::Spawn {
        program: codex.program().to_owned(),
        source,
    };
    let memory_features = if settings.native_memory {
        Vec::new()
    } else {
        codex.memory_features().await.map_err(|reason| {
            StartError::Handshake(SessionError::Refused(format!(
                "Couldn't disable Codex native memory: {reason}"
            )))
        })?
    };
    let mut command = codex.command_through(settings.wrapper.as_ref());
    command.arg("app-server");
    if !settings.native_memory {
        for feature in &memory_features {
            command.args(["--disable", feature]);
        }
        command.args([
            "-c",
            "memories.generate_memories=false",
            "-c",
            "memories.use_memories=false",
        ]);
    }
    if let Some(directory) = &settings.state_directory {
        command.args(state_arguments(directory).map_err(spawn_error)?);
    }
    command
        .current_dir(&settings.working_directory)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .process_group(0)
        .kill_on_drop(true);
    apply_environment(&mut command, &settings.environment);
    let gate = if settings.gate_tool_calls {
        let blocks = settings.gate_fails_closed && blocks_on_failure(codex).await?;
        let parent = settings.state_directory.as_deref();
        Some(Relay::open(parent, blocks).map_err(spawn_error)?)
    } else {
        None
    };
    let child = command.spawn().map_err(spawn_error)?;
    let (process, stdout, _) = HarnessProcess::attach(child, "codex", ledger)
        .await
        .ok_or_else(|| spawn_error(io::Error::other("codex's pipes weren't set up")))?;
    let translator = Translator::new(settings.effort, config::sandbox_policy(settings));
    let mut session = CodexSession::attach(process, stdout, id, translator);
    session.gate = gate;
    session.memory_features = memory_features;
    Ok(session)
}

/// Whether `codex` takes `onFailure: block` for the hook of a session that
/// has to fail closed.
///
/// # Errors
///
/// A startup error when Codex doesn't say its version: assuming an older one
/// would run a call whose hook fails.
async fn blocks_on_failure(codex: &Codex) -> Result<bool, StartError> {
    match codex.version().await {
        Ok(version) => Ok(version >= FAILURE_POLICY_SINCE),
        Err(error) => Err(StartError::Handshake(SessionError::Refused(format!(
            "Codex didn't say its version, which a session that checks every command needs: \
             {error}"
        )))),
    }
}

/// The flags that keep Codex's databases and logs in `directory`, the
/// Task's own, rather than in `CODEX_HOME` (ADR 0087). Each value is a TOML
/// string, which a JSON string of a path is.
pub(super) fn state_arguments(directory: &Path) -> io::Result<[String; 4]> {
    let directory = directory.to_str().ok_or_else(|| {
        io::Error::new(
            ErrorKind::InvalidInput,
            "Codex's state directory isn't UTF-8",
        )
    })?;
    let toml = |path: &str| Value::from(path).to_string();
    Ok([
        "-c".to_owned(),
        format!("sqlite_home={}", toml(directory)),
        "-c".to_owned(),
        format!("log_dir={}", toml(&format!("{directory}/log"))),
    ])
}
