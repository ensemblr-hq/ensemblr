//! Putting a Task's `claude` in the sandbox of its Access level (ADR 0004,
//! ADR 0016).
//!
//! Below Full access, `claude` starts inside an OS sandbox that shows only
//! what the level reaches, with Claude Code settings that deny the rest,
//! and reaches the network through a proxy the daemon runs for it. The MCP
//! servers and hooks it starts share the sandbox. Claude Code's login state
//! is shown to `claude` where it lies; the daemon never opens it.
//!
//! At Full access a Task that only reads a Folder runs in a sandbox too,
//! with no proxy, that lets everything through but those Folders
//! (ADR 0093).

use std::env;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};

use concierge_core::{AccessLevel, Grants, Harness};
use ensemblr_harness::{SpawnSettings, Wrapper};
use ensemblr_sandbox::{
    ATTACHMENTS, Config, HostedPrograms, Places, Prepared, Reach, Sandbox, Unavailable,
    claude_projects_entry,
};
use serde_json::{Value, json};
use tokio::fs::{self, DirBuilder, OpenOptions};
use tokio::io::AsyncWriteExt;
use uuid::Uuid;

use crate::connectors::Plan;
use crate::registry::Shared;

/// What the daemon runs Tasks below Full access with.
#[derive(Debug)]
pub(crate) struct Sandboxing {
    /// The sandbox, or why there's none.
    pub(crate) sandbox: Result<Sandbox, Unavailable>,
    /// The user's sandbox settings, or `None` for the defaults.
    pub(crate) settings: Option<PathBuf>,
    /// The daemon socket's directory. No sandbox sees it, and each
    /// sandbox's session directory goes in it.
    pub(crate) socket_directory: PathBuf,
}

impl Sandboxing {
    /// Where the user's sandbox settings are, in words for a message.
    pub(crate) fn settings_file(&self) -> String {
        self.settings.as_ref().map_or_else(
            || "sandbox.json in Concierge's configuration directory".to_owned(),
            |path| path.display().to_string(),
        )
    }
}

/// A Task's `claude` in a sandbox: the sandbox it runs in, and the
/// Programs on this computer the daemon runs on the host for it. Both have
/// to live as long as that `claude`.
#[derive(Debug)]
pub(crate) struct Sandboxed {
    pub(crate) prepared: Prepared,
    #[expect(
        dead_code,
        reason = "held, never read: dropping it stops the programs with their claude"
    )]
    pub(crate) programs: Option<HostedPrograms>,
}

/// Puts the `claude` that `settings` describe in the sandbox of `level`,
/// for a Task whose Scratch, Project directory and Folders `places` holds,
/// with what its Connectors need as `connectors` plans it and `servers`,
/// the MCP servers that take the place of its hosted Programs (ADR 0056).
/// `servers` goes in a private file the sandbox reads, named by
/// `--mcp-config`. The sandbox lives as long as what this returns. The
/// error is a message for the user.
/// It makes Claude Code's directory for the conversation, which Claude
/// Code would make on its first write, as the sandbox shows it writable only
/// if it is already there.
pub(crate) async fn enter(
    shared: &Shared,
    level: AccessLevel,
    grants: Grants,
    places: Places,
    connectors: &Plan,
    servers: Option<&Value>,
    settings: &mut SpawnSettings,
) -> Result<Prepared, String> {
    let sandboxing = &shared.sandboxing;
    let sandbox = sandboxing.sandbox.as_ref().map_err(ToString::to_string)?;
    let config = match &sandboxing.settings {
        Some(path) => Config::load(path, &places.home).await.map_err(|error| {
            format!(
                "Couldn't prepare this Task's Access level. Check Settings > Network. ({error})"
            )
        })?,
        None => Config::default(),
    };
    let transcripts = claude_projects_entry(&places.home, &places.working_directory);
    if places.harness == Harness::ClaudeCode && level != AccessLevel::FullAccess {
        crate::layout::refuse_link(&transcripts).map_err(|error| {
            format!("Couldn't make Claude Code's directory for this conversation. ({error})")
        })?;
    }
    DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(&transcripts)
        .await
        .map_err(|error| {
            format!(
                "Couldn't prepare this Task's files. ({}: {error})",
                transcripts.display()
            )
        })?;
    claim_scratch_configuration(&places.scratch)
        .await
        .map_err(|error| format!("Couldn't prepare this Task's Scratch. ({error})"))?;
    let reach = Reach::new(level, &places, &config)
        .ok_or_else(|| format!("{level} has no sandbox for this Task."))?
        .with_grants(grants)
        .with_connectors(connectors.hosts.clone(), connectors.ports.clone());
    let session = sandboxing
        .socket_directory
        .join("sandbox")
        .join(Uuid::new_v4().simple().to_string());
    let extra = super::launch::layered_settings(connectors, places.memory.as_deref())
        .unwrap_or_else(|| json!({}));
    let prepared = sandbox
        .prepare_with(
            &reach,
            session,
            &settings.working_directory,
            &extra,
            servers,
        )
        .await
        .map_err(|error| {
            format!(
                "Couldn't prepare this Task's Access level. Check Settings > Network. ({error})"
            )
        })?;
    settings.settings = Some(prepared.settings().display().to_string());
    if let Some(file) = prepared.mcp_config() {
        settings.mcp_configs.push(file.display().to_string());
    }
    settings.wrapper = Some(Wrapper {
        program: prepared.program().to_owned(),
        arguments: prepared.arguments().to_vec(),
        environment: prepared.environment().to_vec(),
    });
    Ok(prepared)
}

/// Makes Claude Code's configuration in `scratch` before a sandbox shows it
/// read-only: an empty `.claude` and an `.mcp.json` with no servers. A
/// Chat below Home access runs in its Scratch, and settings a sandbox
/// wrote there would let a later `claude` skip the Approval mode
/// (ADR 0018). What's already there stays.
///
/// Makes the Attachments directory too, which the sandbox shows read-only
/// so it can't swap it for a link the daemon would then write through
/// (ADR 0026).
async fn claim_scratch_configuration(scratch: &Path) -> std::io::Result<()> {
    claim_attachments(&scratch.join(ATTACHMENTS)).await?;
    DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(scratch.join(".claude"))
        .await?;
    let created = OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(scratch.join(".mcp.json"))
        .await;
    match created {
        Ok(mut file) => file.write_all(b"{\"mcpServers\":{}}\n").await,
        Err(error) if error.kind() == ErrorKind::AlreadyExists => Ok(()),
        Err(error) => Err(error),
    }
}

/// Makes `directory` for Attachments. A link left in its place, by a
/// sandbox from before it was protected, is replaced: no sandbox of the
/// Task runs while this one is prepared. Anything else that isn't a
/// directory stays, and copying an Attachment refuses it.
async fn claim_attachments(directory: &Path) -> std::io::Result<()> {
    if fs::symlink_metadata(directory)
        .await
        .is_ok_and(|metadata| metadata.is_symlink())
    {
        tracing::warn!(directory = %directory.display(), "replacing a link left where the Attachments go");
        fs::remove_file(directory).await?;
    }
    match DirBuilder::new().mode(0o700).create(directory).await {
        Err(error) if error.kind() != ErrorKind::AlreadyExists => Err(error),
        _ => Ok(()),
    }
}

/// Where the user's programs are, for the sandbox to show: every directory
/// of the login shell's `PATH`, and the one each installed Harness is in.
pub(crate) fn programs(shared: &Shared) -> Vec<PathBuf> {
    let harnesses = shared.harness_programs();
    if harnesses.is_empty() {
        return Vec::new();
    }
    let path = shared.login_path().cloned().or_else(|| env::var_os("PATH"));
    let mut programs: Vec<PathBuf> = path.iter().flat_map(env::split_paths).collect();
    programs.extend(harnesses.into_iter().filter_map(|program| {
        std::fs::canonicalize(program)
            .ok()
            .and_then(|program| program.parent().map(ToOwned::to_owned))
    }));
    programs
}
