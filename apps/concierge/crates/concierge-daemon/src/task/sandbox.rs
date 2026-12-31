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
};
use serde_json::Value;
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
    make_transcripts(level, &places).await?;
    claim_places(&places)
        .await
        .map_err(|error| format!("Couldn't prepare this Task's files. ({error})"))?;
    let reach = Reach::new(level, &places, &config)
        .ok_or_else(|| format!("{level} has no sandbox for this Task."))?
        .with_grants(grants)
        .with_connectors(connectors.hosts.clone(), connectors.ports.clone());
    let session = sandboxing
        .socket_directory
        .join("sandbox")
        .join(Uuid::new_v4().simple().to_string());
    let extra = super::launch::layered_settings(connectors, places.memory.as_deref());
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

/// Makes what a sandbox binds read-only in the Task's Scratch and Project
/// directory, before it starts.
async fn claim_places(places: &Places) -> std::io::Result<()> {
    claim_attachments(&places.scratch.join(ATTACHMENTS)).await?;
    for directory in places.project.iter().chain([&places.scratch]) {
        claim_configuration(directory).await?;
    }
    Ok(())
}

/// Makes the directory a Claude Code Task's `claude` writes its transcript
/// in, in the home `CLAUDE_CONFIG_DIR` moved or else in `~/.claude`, readable
/// by the user alone. `claude` would make it on its first write; the sandbox
/// only shows it writable if it's already there. Below Full access, by
/// `level`, a link in its place is refused, and so is an entry that leads out
/// of that home; the sandbox of Full access has no rule for the directory, so
/// links are followed there. `places` names the Task's home and Harness. A
/// Task on another Harness gets none. The error is a message for the user.
async fn make_transcripts(level: AccessLevel, places: &Places) -> Result<(), String> {
    if places.harness != Harness::ClaudeCode {
        return Ok(());
    }
    let transcripts = if level == AccessLevel::FullAccess {
        places.transcripts()
    } else {
        crate::layout::refuse_link(&places.transcripts()).map_err(|error| {
            format!("Couldn't make Claude Code's directory for this conversation. ({error})")
        })?;
        places.checked_transcripts().map_err(|error| {
            format!(
                "Couldn't prepare this Task's files. ({}: {error})",
                places.transcripts().display()
            )
        })?
    };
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
        })
}

/// The directories at the top of a Scratch or a Project directory that
/// configure the next run of a Harness: Claude Code's, Codex's, Pi's and Muse Code's.
const CONFIGURATION_DIRECTORIES: [&str; 4] = [".claude", ".codex", ".pi", ".muse"];

/// Makes every Harness's configuration in `directory`, a Scratch or a Project
/// directory, before a sandbox shows it read-only: empty `.claude`, `.codex`,
/// `.pi` and `.muse` and an `.mcp.json` with no servers. A sandbox binds each over,
/// so the directory stays one and a new file in it lasts, and can't write
/// settings that would let a later Harness skip the Approval mode (ADR 0018).
/// What's already there stays as it is, and a link there is not followed.
async fn claim_configuration(directory: &Path) -> std::io::Result<()> {
    for name in CONFIGURATION_DIRECTORIES {
        make_directory(&directory.join(name)).await?;
    }
    let created = OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(directory.join(".mcp.json"))
        .await;
    match created {
        Ok(mut file) => file.write_all(b"{\"mcpServers\":{}}\n").await,
        Err(error) if error.kind() == ErrorKind::AlreadyExists => Ok(()),
        Err(error) => Err(error),
    }
}

/// Makes `directory`, readable by the user alone, unless something is there.
async fn make_directory(directory: &Path) -> std::io::Result<()> {
    match DirBuilder::new().mode(0o700).create(directory).await {
        Err(error) if error.kind() != ErrorKind::AlreadyExists => Err(error),
        _ => Ok(()),
    }
}

/// Makes `directory` for Attachments, which the sandbox shows read-only so it
/// can't swap it for a link the daemon would then write through (ADR 0026).
/// A link left in its place, by a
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
    make_directory(directory).await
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

#[cfg(test)]
mod tests {
    use std::os::unix::fs::PermissionsExt;
    use std::path::Path;

    use concierge_core::{AccessLevel, Harness};
    use ensemblr_sandbox::Places;

    use super::{claim_configuration, make_transcripts};

    /// A Task's places under `home` on `harness`, its Claude Code home moved
    /// to `moved` in it.
    fn places(home: &Path, harness: Harness) -> Places {
        Places {
            home: home.to_owned(),
            harness,
            claude_home: Some(home.join("moved")),
            codex_home: None,
            codex_state: None,
            pi_home: None,
            pi_session: None,
            pi_extension: None,
            muse_config: None,
            muse_data: None,
            muse_user_data: None,
            memory: None,
            skills: None,
            scratch: home.join("scratch"),
            project: None,
            folders: Vec::new(),
            read_only: Vec::new(),
            mandatory_read_only: Vec::new(),
            private: Vec::new(),
            programs: Vec::new(),
            harness_program: None,
            working_directory: home.join("scratch"),
            session: None,
            earlier: Vec::new(),
        }
    }

    #[tokio::test]
    async fn a_missing_moved_claude_code_home_gets_the_transcript_directory_in_private() {
        let home = tempfile::tempdir().expect("a temporary directory");
        let places = places(home.path(), Harness::ClaudeCode);

        make_transcripts(AccessLevel::Sandboxed, &places)
            .await
            .expect("made");

        let transcripts = places.transcripts();
        assert!(transcripts.starts_with(home.path().join("moved/projects")));
        for directory in [&transcripts, &home.path().join("moved")] {
            let mode = std::fs::metadata(directory)
                .expect("there")
                .permissions()
                .mode();
            assert_eq!(mode & 0o777, 0o700, "{}", directory.display());
        }
        assert!(!home.path().join(".claude").exists());
    }

    #[tokio::test]
    async fn claiming_the_configuration_overwrites_nothing_and_follows_no_link() {
        let directory = tempfile::tempdir().unwrap();
        let elsewhere = tempfile::tempdir().unwrap();
        let entry = |name: &str| directory.path().join(name);
        std::fs::create_dir(entry(".claude")).unwrap();
        std::fs::write(entry(".claude/settings.json"), "mine").unwrap();
        std::os::unix::fs::symlink(elsewhere.path().join("codex"), entry(".codex")).unwrap();
        std::os::unix::fs::symlink(elsewhere.path().join("servers"), entry(".mcp.json")).unwrap();

        claim_configuration(directory.path())
            .await
            .expect("claimed");
        claim_configuration(directory.path())
            .await
            .expect("claimed again");

        assert!(entry(".pi").is_dir());
        let settings = std::fs::read_to_string(entry(".claude/settings.json")).unwrap();
        assert_eq!(settings, "mine");
        for name in [".codex", ".mcp.json"] {
            assert!(entry(name).is_symlink(), "{name}");
        }
        assert_eq!(std::fs::read_dir(elsewhere.path()).unwrap().count(), 0);
    }

    #[tokio::test]
    async fn a_codex_task_gets_no_claude_code_transcript_directory() {
        let home = tempfile::tempdir().expect("a temporary directory");

        make_transcripts(AccessLevel::Sandboxed, &places(home.path(), Harness::Codex))
            .await
            .expect("nothing to make");

        assert!(!home.path().join("moved").exists());
        assert!(!home.path().join(".claude").exists());
    }

    #[tokio::test]
    async fn transcript_preparation_refuses_linked_entries_and_names_them() {
        let home = tempfile::tempdir().unwrap();
        let places = places(home.path(), Harness::ClaudeCode);
        let entry = places.transcripts();
        std::fs::create_dir_all(entry.parent().unwrap()).unwrap();
        std::os::unix::fs::symlink(home.path(), &entry).unwrap();
        let error = make_transcripts(AccessLevel::Sandboxed, &places)
            .await
            .unwrap_err();
        assert!(error.contains(&entry.display().to_string()), "{error}");
    }

    #[tokio::test]
    async fn transcript_preparation_refuses_an_earlier_linked_entry() {
        let home = tempfile::tempdir().unwrap();
        let current = places(home.path(), Harness::ClaudeCode);
        let earlier = Places {
            working_directory: home.path().join("old"),
            ..current.clone()
        };
        let entry = earlier.transcripts();
        std::fs::create_dir_all(entry.parent().unwrap()).unwrap();
        std::os::unix::fs::symlink(home.path(), &entry).unwrap();
        let current = Places {
            earlier: vec![earlier.working_directory],
            session: Some("session".to_owned()),
            ..current
        };
        let error = make_transcripts(AccessLevel::Sandboxed, &current)
            .await
            .unwrap_err();
        assert!(error.contains(&entry.display().to_string()), "{error}");
        assert!(!current.transcripts().exists());
    }

    #[tokio::test]
    async fn transcript_preparation_refuses_a_directory_outside_the_claude_home() {
        let home = tempfile::tempdir().unwrap();
        let places = places(home.path(), Harness::ClaudeCode);
        let entry = places.transcripts();
        std::fs::create_dir_all(home.path().join("moved")).unwrap();
        std::os::unix::fs::symlink(home.path(), home.path().join("moved/projects")).unwrap();
        let error = make_transcripts(AccessLevel::Sandboxed, &places)
            .await
            .unwrap_err();
        assert!(error.contains(&entry.display().to_string()), "{error}");
        assert!(!entry.exists());
    }

    #[tokio::test]
    async fn transcript_preparation_at_full_access_follows_a_linked_entry() {
        let home = tempfile::tempdir().unwrap();
        let synced = tempfile::tempdir().unwrap();
        let places = places(home.path(), Harness::ClaudeCode);
        let entry = places.transcripts();
        std::fs::create_dir_all(entry.parent().unwrap()).unwrap();
        std::os::unix::fs::symlink(synced.path(), &entry).unwrap();

        make_transcripts(AccessLevel::FullAccess, &places)
            .await
            .expect("followed");

        assert!(entry.is_symlink());
    }
}
