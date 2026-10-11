//! Settings' Network section: the hosts a sandbox reaches below Home
//! access, read from `sandbox.json` and written back to it (ADR 0017,
//! ADR 0048).
//!
//! The daemon owns the file now as it owns the defaults: the UIs and
//! `concierge network` ask, and it writes. It reads the file afresh for
//! every answer, since the user may still edit it by hand, and every Task
//! reads it each time its `claude` starts.

use concierge_core::HostPattern;
use concierge_protocol::{Failure, FailureKind, NetworkSettings, ServerException, ServerHosts};
use concierge_sandbox::{
    CLAUDE_HOSTS, Config, EditError, FOLDER_ACCESS_HOSTS, HostsEdit, SettingsFile, replace_hosts,
};

use crate::registry::Shared;

/// What the settings say about the network now.
pub(crate) async fn read(shared: &Shared) -> NetworkSettings {
    let home = shared.layout.home();
    match &shared.sandboxing.settings {
        Some(path) => settings_of(SettingsFile::read(path, home).await),
        None => NetworkSettings {
            file: None,
            link: None,
            read_only: Some(
                "This daemon runs without a sandbox settings file, so Tasks get the built-in \
                 hosts only."
                    .to_owned(),
            ),
            problem: None,
            ..built_in(&Config::default())
        },
    }
}

/// Replaces the user's hosts for Folder access with `allow`, and the hosts
/// of each server `servers` names, then answers with what the file says.
///
/// # Errors
///
/// [`FailureKind::InvalidRequest`] for a host that isn't a host name, a
/// `*.` wildcard or an IP address, a server the file has no exception for,
/// or a file that is read-only or can't be read; [`FailureKind::Internal`]
/// when the new file can't be written.
pub(crate) async fn set(
    shared: &Shared,
    allow: Vec<String>,
    servers: Vec<ServerHosts>,
) -> Result<NetworkSettings, Failure> {
    let edit = HostsEdit {
        allow: patterns(&allow)?,
        servers: servers
            .into_iter()
            .map(|server| Ok((server.name, patterns(&server.hosts)?)))
            .collect::<Result<_, Failure>>()?,
    };
    let Some(path) = &shared.sandboxing.settings else {
        return Err(Failure::new(
            FailureKind::InvalidRequest,
            "This daemon runs without a sandbox settings file, so it has nowhere to keep hosts.",
        ));
    };
    let home = shared.layout.home();
    // Held from reading the file to replacing it, so two changes can't
    // each keep what the other removed.
    let _writing = shared.network_settings.lock().await;
    replace_hosts(path, home, &edit)
        .await
        .map_err(|error| refused(&error))?;
    tracing::info!(
        hosts = edit.allow.len(),
        servers = edit.servers.len(),
        "the sandbox's hosts changed"
    );
    Ok(settings_of(SettingsFile::read(path, home).await))
}

/// `texts` as host patterns, or a failure naming the first that isn't one.
fn patterns(texts: &[String]) -> Result<Vec<HostPattern>, Failure> {
    texts
        .iter()
        .map(|text| {
            text.parse::<HostPattern>()
                .map_err(|error| Failure::new(FailureKind::InvalidRequest, format!("{error}.")))
        })
        .collect()
}

/// What the client is told when the file couldn't be changed.
fn refused(error: &EditError) -> Failure {
    let kind = match error {
        EditError::Write { .. } => {
            tracing::error!(%error, "couldn't write the sandbox settings");
            FailureKind::Internal
        }
        EditError::ReadOnly { .. }
        | EditError::UnknownServer { .. }
        | EditError::Unreadable { .. } => FailureKind::InvalidRequest,
    };
    Failure::new(kind, error.to_string())
}

/// `file` as Settings shows it.
fn settings_of(file: SettingsFile) -> NetworkSettings {
    let SettingsFile {
        path,
        link,
        read_only,
        config,
    } = file;
    let (config, problem) = match config {
        Ok(config) => (config, None),
        Err(error) => (Config::default(), Some(error.to_string())),
    };
    NetworkSettings {
        file: Some(path),
        link,
        read_only,
        problem,
        ..built_in(&config)
    }
}

/// The hosts every Task gets and what `config` adds, with nothing about
/// the file.
fn built_in(config: &Config) -> NetworkSettings {
    let texts = |hosts: &[&str]| hosts.iter().map(|&host| host.to_owned()).collect();
    NetworkSettings {
        file: None,
        link: None,
        read_only: None,
        problem: None,
        claude_hosts: texts(&CLAUDE_HOSTS),
        folder_access_hosts: texts(&FOLDER_ACCESS_HOSTS),
        allow: config.allow.iter().map(ToString::to_string).collect(),
        servers: config
            .servers
            .iter()
            .map(|server| ServerException {
                name: server.name.clone(),
                read: server.read.clone(),
                write: server.write.clone(),
                hosts: server.hosts.iter().map(ToString::to_string).collect(),
            })
            .collect(),
    }
}

#[cfg(test)]
mod tests {
    use concierge_protocol::FailureKind;

    use super::patterns;

    #[test]
    fn hosts_are_read_as_patterns_and_the_first_bad_one_is_named() {
        let read = patterns(&["MCP.linear.app".to_owned(), "*.example.com".to_owned()]).unwrap();
        assert_eq!(read[0].to_string(), "mcp.linear.app");

        let refused =
            patterns(&["pypi.org".to_owned(), "a b".to_owned(), "c d".to_owned()]).unwrap_err();
        assert_eq!(refused.kind, FailureKind::InvalidRequest);
        assert_eq!(
            refused.message,
            "`a b` isn't a host name, a `*.` wildcard or an IP address."
        );
    }
}
