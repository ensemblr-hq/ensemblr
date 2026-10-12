//! Putting a Task's `claude` in the sandbox of its Access level (ADR 0004,
//! ADR 0016).
//!
//! Below Full access, `claude` starts inside an OS sandbox that shows only
//! what the level reaches, with Claude Code settings that deny the rest,
//! and reaches the network through a proxy the daemon runs for it. The MCP
//! servers and hooks it starts share the sandbox. Claude Code's login state
//! is shown to `claude` where it lies; the daemon never opens it.

use std::env;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};

use concierge_claude::{SpawnSettings, Wrapper};
use concierge_core::{AccessLevel, Grants};
use concierge_sandbox::{
    ATTACHMENTS, Config, Places, Prepared, Reach, Sandbox, Unavailable, claude_projects_entry,
};
use concierge_store::NoticeRemedy;
use tokio::fs::{self, DirBuilder, OpenOptions};
use tokio::io::AsyncWriteExt;
use uuid::Uuid;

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

/// Puts the `claude` that `settings` describe in the sandbox of `level`,
/// for a Task whose Scratch, Project directory and Folders `places` holds.
/// The sandbox lives as long as what this returns. The error is a message
/// for the user.
pub(crate) async fn enter(
    shared: &Shared,
    level: AccessLevel,
    grants: Grants,
    places: Places,
    settings: &mut SpawnSettings,
) -> Result<Prepared, String> {
    let sandboxing = &shared.sandboxing;
    let sandbox = sandboxing.sandbox.as_ref().map_err(ToString::to_string)?;
    let config = match &sandboxing.settings {
        Some(path) => Config::load(path, &places.home)
            .await
            .map_err(|error| format!("Couldn't read the sandbox settings: {error}."))?,
        None => Config::default(),
    };
    // Claude Code would make it on its first write; the sandbox only shows
    // it writable if it's already there.
    let transcripts = claude_projects_entry(&places.home, &places.working_directory);
    DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(&transcripts)
        .await
        .map_err(|error| {
            format!(
                "Couldn't make {} for Claude Code's transcripts: {error}.",
                transcripts.display()
            )
        })?;
    claim_scratch_configuration(&places.scratch)
        .await
        .map_err(|error| format!("Couldn't prepare the Task's Scratch: {error}."))?;
    let reach = Reach::new(level, &places, &config)
        .ok_or_else(|| format!("{level} has no sandbox."))?
        .with_grants(grants);
    let session = sandboxing
        .socket_directory
        .join("sandbox")
        .join(Uuid::new_v4().simple().to_string());
    let prepared = sandbox
        .prepare(&reach, session, &settings.working_directory)
        .await
        .map_err(|error| format!("Couldn't prepare the sandbox: {error}."))?;
    settings.settings = Some(prepared.settings().display().to_string());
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
/// of the `PATH` `claude` gets, and the one `claude` itself is in.
pub(crate) fn programs(shared: &Shared) -> Vec<PathBuf> {
    let Some(backend) = &shared.backend else {
        return Vec::new();
    };
    let cli = backend.cli();
    let path = cli.path().cloned().or_else(|| env::var_os("PATH"));
    let mut programs: Vec<PathBuf> = path.iter().flat_map(env::split_paths).collect();
    if let Some(directory) = std::fs::canonicalize(cli.program())
        .ok()
        .and_then(|program| program.parent().map(ToOwned::to_owned))
    {
        programs.push(directory);
    }
    programs
}

/// What a Task is told when MCP servers didn't start inside its sandbox,
/// and where it sends the user: Settings' Network section, below Home
/// access, with the hosts the sandbox refused by then (ADR 0048). `servers`
/// isn't empty.
pub(crate) fn servers_failed(
    shared: &Shared,
    servers: &[String],
    level: AccessLevel,
    refused: Vec<String>,
) -> (String, Option<NoticeRemedy>) {
    servers_failed_in(&shared.sandboxing.settings_file(), servers, level, refused)
}

/// [`servers_failed`], with the exceptions in `settings_file`. An HTTP
/// server an app runs on this machine's `127.0.0.1` needs its port
/// forwarded at every level, Home access included (ADR 0054).
fn servers_failed_in(
    settings_file: &str,
    servers: &[String],
    level: AccessLevel,
    refused: Vec<String>,
) -> (String, Option<NoticeRemedy>) {
    let names: Vec<String> = servers
        .iter()
        .map(|server| format!("\"{server}\""))
        .collect();
    let example = servers.first().map_or("name", String::as_str);
    let which = match names.as_slice() {
        [one] => format!("The MCP server {one} didn't start at {level}."),
        many => format!(
            "These MCP servers didn't start at {level}: {}.",
            many.join(", ")
        ),
    };
    let it = if servers.len() == 1 { "it" } else { "one" };
    let blocked = match refused.as_slice() {
        [] => String::new(),
        hosts => format!(" The sandbox refused {}.", hosts.join(", ")),
    };
    let hosts = match level {
        AccessLevel::Sandboxed => format!(
            " Sandboxed reaches only Claude's own hosts: if {it} needs another, give the Task \
             Folder access and add the host in Concierge's Settings, under Network."
        ),
        AccessLevel::FolderAccess => {
            format!(" If {it} needs a host, add it in Concierge's Settings, under Network.")
        }
        AccessLevel::HomeAccess | AccessLevel::FullAccess => String::new(),
    };
    let text = format!(
        "{which}{blocked}{hosts} A server that needs files outside the sandbox, or a host at \
         every level, gets an exception in {settings_file}, for example {{\"mcpServers\": \
         {{\"{example}\": {{\"read\": [\"~/its/files\"], \"write\": [], \"hosts\": \
         [\"api.example.com\"]}}}}}}. A server an app runs on this machine, at \
         http://127.0.0.1:<port>, needs that port under \"ports\", for example \
         {{\"mcpServers\": {{\"{example}\": {{\"ports\": [2587]}}}}}}. Concierge reads the file \
         each time it starts Claude for a Task."
    );
    let remedy =
        (level < AccessLevel::HomeAccess).then_some(NoticeRemedy::NetworkSettings { refused });
    (text, remedy)
}

#[cfg(test)]
mod tests {
    use concierge_core::AccessLevel;
    use concierge_store::NoticeRemedy;

    use super::servers_failed_in;

    #[test]
    fn the_notice_tells_how_to_forward_a_port_at_every_level() {
        let servers = ["plugin:hm:mailspring".to_owned()];
        for level in [
            AccessLevel::Sandboxed,
            AccessLevel::FolderAccess,
            AccessLevel::HomeAccess,
        ] {
            let (text, _) = servers_failed_in("/cfg/sandbox.json", &servers, level, Vec::new());

            assert!(
                text.starts_with(&format!(
                    "The MCP server \"plugin:hm:mailspring\" didn't start at {level}."
                )),
                "{text}"
            );
            assert!(text.contains("an exception in /cfg/sandbox.json"), "{text}");
            assert!(
                text.contains("{\"mcpServers\": {\"plugin:hm:mailspring\": {\"ports\": [2587]}}}"),
                "{text}"
            );
            assert!(text.contains("\"hosts\": [\"api.example.com\"]"), "{text}");
        }
    }

    #[test]
    fn only_a_level_below_home_access_is_sent_to_the_network_settings() {
        let servers = ["a".to_owned(), "b".to_owned()];
        let refused = vec!["mcp.linear.app".to_owned()];

        let (text, remedy) = servers_failed_in(
            "/cfg/sandbox.json",
            &servers,
            AccessLevel::FolderAccess,
            refused.clone(),
        );
        assert!(
            text.starts_with(
                "These MCP servers didn't start at Folder access: \"a\", \"b\". The sandbox \
                 refused mcp.linear.app."
            ),
            "{text}"
        );
        assert_eq!(remedy, Some(NoticeRemedy::NetworkSettings { refused }));

        let (_, remedy) = servers_failed_in(
            "/cfg/sandbox.json",
            &servers,
            AccessLevel::HomeAccess,
            Vec::new(),
        );
        assert_eq!(remedy, None);
    }
}
