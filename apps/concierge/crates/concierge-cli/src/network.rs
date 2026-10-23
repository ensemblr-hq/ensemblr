//! `concierge network`: the hosts a Task's sandbox reaches below Home
//! access, and adding or removing the user's own (ADR 0017, ADR 0048).

use std::fmt::Write as _;
use std::path::Path;

use clap::{Args, Subcommand};
use concierge_client::{Client, NetworkSettings, ServerHosts};
use concierge_core::HostPattern;

use crate::{CliError, out};

/// What the list can't do, and when a change applies.
const LIMITS: &str = "Below Home access only ports 80 and 443 leave the sandbox, so a service on \
    another port needs Home access whatever the list says. A change applies the next time a Task \
    or Run starts Claude.";

/// What to do with the hosts. Without a command, show them.
#[derive(Debug, Subcommand)]
pub(crate) enum NetworkCommand {
    /// Let Folder access reach more hosts, or let an MCP server reach them
    /// at every level below Full access with `--server`.
    Add(Hosts),
    /// Stop letting Folder access, or an MCP server with `--server`, reach
    /// hosts.
    Remove(Hosts),
}

/// The hosts `network add` and `network remove` take.
#[derive(Debug, Args)]
pub(crate) struct Hosts {
    /// A host name (`mcp.linear.app`), a wildcard for its subdomains
    /// (`*.example.com`, which leaves out `example.com` itself) or an IP
    /// address.
    #[arg(required = true, value_name = "HOST")]
    hosts: Vec<String>,
    /// The MCP server whose exception gets or loses the hosts, as
    /// `sandbox.json` names it, instead of your own list.
    #[arg(long, value_name = "NAME")]
    server: Option<String>,
}

/// Which way a change goes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Change {
    Add,
    Remove,
}

/// Shows the hosts, or changes them and shows what the file now says.
pub(crate) async fn network(
    client: &Client,
    command: Option<NetworkCommand>,
) -> Result<(), CliError> {
    let (change, hosts) = match command {
        None => {
            out(&table(&client.network_settings().await?));
            return Ok(());
        }
        Some(NetworkCommand::Add(hosts)) => (Change::Add, hosts),
        Some(NetworkCommand::Remove(hosts)) => (Change::Remove, hosts),
    };
    let patterns = hosts
        .hosts
        .iter()
        .map(|text| text.parse::<HostPattern>())
        .collect::<Result<Vec<_>, _>>()
        .map_err(|error| CliError::Usage(error.to_string()))?;
    let current = client.network_settings().await?;
    if let Some(problem) = &current.problem {
        return Err(CliError::Usage(format!(
            "{problem}. Fix the file first: Concierge doesn't write over settings it can't read."
        )));
    }
    let (allow, servers) = changed(&current, change, &patterns, hosts.server.as_deref())?;
    let stored = client.set_network_settings(allow, servers).await?;
    let mut shown = table(&stored);
    if change == Change::Add {
        for pattern in &patterns {
            for advice in pattern.advice() {
                // Writing to a String can't fail.
                let _infallible = writeln!(shown, "\n{pattern}: {advice}");
            }
        }
    }
    out(&shown);
    Ok(())
}

/// The lists to send: `current` with `patterns` added to or removed from
/// the user's own hosts, or from `server`'s.
fn changed(
    current: &NetworkSettings,
    change: Change,
    patterns: &[HostPattern],
    server: Option<&str>,
) -> Result<(Vec<String>, Vec<ServerHosts>), CliError> {
    let Some(server) = server else {
        return Ok((apply(&current.allow, change, patterns), Vec::new()));
    };
    let Some(exception) = current.servers.iter().find(|known| known.name == server) else {
        return Err(CliError::Usage(format!(
            "sandbox.json has no exception for an MCP server called \"{server}\". Add one to the \
             file first, under \"mcpServers\"."
        )));
    };
    let hosts = apply(&exception.hosts, change, patterns);
    Ok((
        current.allow.clone(),
        vec![ServerHosts {
            name: server.to_owned(),
            hosts,
        }],
    ))
}

/// `hosts` with `patterns` added at the end, each once, or taken out.
fn apply(hosts: &[String], change: Change, patterns: &[HostPattern]) -> Vec<String> {
    let texts: Vec<String> = patterns.iter().map(ToString::to_string).collect();
    match change {
        Change::Add => {
            let mut hosts = hosts.to_vec();
            for text in texts {
                if !hosts.contains(&text) {
                    hosts.push(text);
                }
            }
            hosts
        }
        Change::Remove => hosts
            .iter()
            .filter(|host| !texts.contains(host))
            .cloned()
            .collect(),
    }
}

/// The settings, one list per line.
fn table(settings: &NetworkSettings) -> String {
    let mut table = String::new();
    let mut line = |label: &str, value: &str| {
        // Writing to a String can't fail.
        let _infallible = writeln!(table, "{label:<24}{value}");
    };
    let file = settings
        .file
        .as_deref()
        .map_or_else(|| "none".to_owned(), |file| file.display().to_string());
    line("Settings file", &file);
    if let Some(link) = &settings.link {
        line("Links to", &link.display().to_string());
    }
    if let Some(read_only) = &settings.read_only {
        line("Read-only", read_only);
    }
    if let Some(problem) = &settings.problem {
        line("Problem", problem);
    }
    line("Every level", &listed(&settings.claude_hosts));
    line("Folder access adds", &listed(&settings.folder_access_hosts));
    line("Your hosts", &listed(&settings.allow));
    for server in &settings.servers {
        line(
            &format!("MCP server {}", server.name),
            &listed(&server.hosts),
        );
        if !server.read.is_empty() {
            line("  reads", &paths(&server.read));
        }
        if !server.write.is_empty() {
            line("  writes", &paths(&server.write));
        }
    }
    let _infallible = write!(table, "\n{LIMITS}\n");
    table
}

fn listed(hosts: &[String]) -> String {
    if hosts.is_empty() {
        "none".to_owned()
    } else {
        hosts.join(", ")
    }
}

fn paths(paths: &[impl AsRef<Path>]) -> String {
    paths
        .iter()
        .map(|path| path.as_ref().display().to_string())
        .collect::<Vec<_>>()
        .join(", ")
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use concierge_client::{NetworkSettings, ServerException, ServerHosts};
    use concierge_core::HostPattern;

    use super::{Change, changed, table};

    fn settings() -> NetworkSettings {
        NetworkSettings {
            file: Some(PathBuf::from("/home/ada/.config/concierge/sandbox.json")),
            link: None,
            read_only: None,
            problem: None,
            claude_hosts: vec!["anthropic.com".to_owned()],
            folder_access_hosts: vec!["github.com".to_owned()],
            allow: vec!["pypi.org".to_owned()],
            servers: vec![ServerException {
                name: "notes".to_owned(),
                read: vec![PathBuf::from("/home/ada/Notes")],
                write: Vec::new(),
                hosts: vec!["api.notes.app".to_owned()],
            }],
        }
    }

    fn patterns(texts: &[&str]) -> Vec<HostPattern> {
        texts.iter().map(|text| text.parse().unwrap()).collect()
    }

    #[test]
    fn adding_appends_each_host_once_and_removing_takes_it_out() {
        let added = changed(
            &settings(),
            Change::Add,
            &patterns(&["MCP.linear.app", "pypi.org"]),
            None,
        )
        .unwrap();
        assert_eq!(added.0, ["pypi.org", "mcp.linear.app"]);
        assert_eq!(added.1, Vec::<ServerHosts>::new());

        let removed = changed(&settings(), Change::Remove, &patterns(&["pypi.org"]), None).unwrap();
        assert_eq!(removed.0, Vec::<String>::new());
    }

    #[test]
    fn a_server_change_keeps_your_hosts_and_an_unknown_server_is_refused() {
        let (allow, servers) = changed(
            &settings(),
            Change::Add,
            &patterns(&["files.notes.app"]),
            Some("notes"),
        )
        .unwrap();

        assert_eq!(allow, ["pypi.org"]);
        assert_eq!(
            servers,
            [ServerHosts {
                name: "notes".to_owned(),
                hosts: vec!["api.notes.app".to_owned(), "files.notes.app".to_owned()],
            }]
        );
        assert!(changed(&settings(), Change::Add, &[], Some("ledger")).is_err());
    }

    #[test]
    fn the_table_lists_every_group_and_what_the_list_cant_do() {
        let shown = table(&settings());

        assert!(
            shown.contains("Folder access adds      github.com\n"),
            "{shown}"
        );
        assert!(
            shown.contains("Your hosts              pypi.org\n"),
            "{shown}"
        );
        assert!(
            shown.contains("MCP server notes        api.notes.app\n"),
            "{shown}"
        );
        assert!(
            shown.contains("  reads                 /home/ada/Notes\n"),
            "{shown}"
        );
        assert!(shown.contains("ports 80 and 443"), "{shown}");
    }
}
