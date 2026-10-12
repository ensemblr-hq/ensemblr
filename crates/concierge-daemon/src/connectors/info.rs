//! A catalog entry as clients see it: what it is in plain words, where it
//! is, and whether it works.

use concierge_computer_use::SERVER_NAME;
use concierge_core::{ConnectorChoices, ConnectorKind};
use concierge_protocol::{ConnectorInfo, ConnectorStatus, ConnectorTool};
use concierge_store::{CatalogEntry, CatalogStatus, CatalogTransport};

/// `entry` for a scope whose layers, the most specific first, are
/// `layers`, with `defaults` the last of them.
pub(crate) fn info(
    entry: &CatalogEntry,
    layers: &[&ConnectorChoices],
    defaults: &ConnectorChoices,
) -> ConnectorInfo {
    ConnectorInfo {
        name: entry.name.as_str().to_owned(),
        kind: kind(entry),
        status: status(entry.status),
        error: entry.error.clone(),
        location: location(&entry.transport),
        tools: entry
            .tools
            .iter()
            .map(|tool| ConnectorTool {
                name: tool.name.clone(),
                description: tool.description.clone(),
                read_only: tool.read_only,
                destructive: tool.destructive,
            })
            .collect(),
        default: ConnectorChoices::effective(&[defaults], &entry.name),
        inherited: ConnectorChoices::effective(layers.get(1..).unwrap_or_default(), &entry.name),
        effective: ConnectorChoices::effective(layers, &entry.name),
        seen: entry.seen,
    }
}

/// What `entry` is. A transport Concierge doesn't know is taken for an
/// Online service, except for Concierge's own Computer use server, a
/// program the daemon starts.
pub(crate) fn kind(entry: &CatalogEntry) -> ConnectorKind {
    match &entry.transport {
        CatalogTransport::Program { .. } => ConnectorKind::ProgramOnThisComputer,
        CatalogTransport::Http { url }
        | CatalogTransport::Sse { url }
        | CatalogTransport::WebSocket { url } => ConnectorKind::of_url(url),
        CatalogTransport::Unknown if entry.name.as_str() == SERVER_NAME => {
            ConnectorKind::ProgramOnThisComputer
        }
        CatalogTransport::ClaudeAi { .. } | CatalogTransport::Unknown => {
            ConnectorKind::OnlineService
        }
    }
}

/// Where a Connector is: its URL without what may sign in to it, or the
/// program and its arguments. `None` for a claude.ai connector, which
/// claude.ai reaches for the user, and for a transport Concierge doesn't
/// know.
fn location(transport: &CatalogTransport) -> Option<String> {
    match transport {
        CatalogTransport::Program { command, args, .. } => Some(
            std::iter::once(command.as_str())
                .chain(args.iter().map(String::as_str))
                .collect::<Vec<_>>()
                .join(" "),
        ),
        CatalogTransport::Http { url }
        | CatalogTransport::Sse { url }
        | CatalogTransport::WebSocket { url } => Some(without_secrets(url)),
        CatalogTransport::ClaudeAi { .. } | CatalogTransport::Unknown => None,
    }
}

/// `url` without its query, its fragment and any user and password, which
/// can hold an account's key.
fn without_secrets(url: &str) -> String {
    let url = url.split(['?', '#']).next().unwrap_or_default();
    let Some((scheme, rest)) = url.split_once("://") else {
        return url.to_owned();
    };
    let (authority, path) = rest.find('/').map_or((rest, ""), |at| rest.split_at(at));
    let authority = authority
        .rsplit_once('@')
        .map_or(authority, |(_, host)| host);
    format!("{scheme}://{authority}{path}")
}

const fn status(status: CatalogStatus) -> ConnectorStatus {
    match status {
        CatalogStatus::Connected => ConnectorStatus::Connected,
        CatalogStatus::NeedsSignIn => ConnectorStatus::NeedsSignIn,
        CatalogStatus::Failed => ConnectorStatus::Failed,
        CatalogStatus::Starting => ConnectorStatus::Starting,
        CatalogStatus::Disabled => ConnectorStatus::Disabled,
    }
}

#[cfg(test)]
mod tests {
    use concierge_core::{ConnectorChoices, ConnectorKind, ConnectorName, ConnectorSetting};
    use concierge_protocol::ConnectorStatus;
    use concierge_store::{CatalogEntry, CatalogStatus, CatalogTransport};

    use super::{info, without_secrets};

    fn entry(name: &str, transport: CatalogTransport) -> CatalogEntry {
        CatalogEntry {
            name: ConnectorName::new(name).unwrap(),
            transport,
            status: CatalogStatus::NeedsSignIn,
            error: None,
            tools: Vec::new(),
            scope: None,
            source: None,
            directory: None,
            seen: 5,
        }
    }

    #[test]
    fn a_url_is_shown_without_what_signs_in_to_it() {
        assert_eq!(
            without_secrets("https://me:pw@mcp.example.com/mcp?key=abc#x"),
            "https://mcp.example.com/mcp"
        );
        assert_eq!(
            without_secrets("http://127.0.0.1:2587"),
            "http://127.0.0.1:2587"
        );
    }

    #[test]
    fn each_transport_is_a_kind_in_plain_words_with_its_place() {
        let program = info(
            &entry(
                "rea",
                CatalogTransport::Program {
                    command: "rea".to_owned(),
                    args: vec!["mcp".to_owned(), "--stdio".to_owned()],
                    env: vec![("TOKEN".to_owned(), "secret".to_owned())],
                },
            ),
            &[],
            &ConnectorChoices::new(),
        );
        assert_eq!(program.kind, ConnectorKind::ProgramOnThisComputer);
        assert_eq!(program.location.as_deref(), Some("rea mcp --stdio"));
        assert_eq!(program.status, ConnectorStatus::NeedsSignIn);

        let app = info(
            &entry(
                "mail",
                CatalogTransport::Http {
                    url: "http://127.0.0.1:2587/mcp".to_owned(),
                },
            ),
            &[],
            &ConnectorChoices::new(),
        );
        assert_eq!(app.kind, ConnectorKind::AppOnThisComputer);

        let slack = info(
            &entry("claude.ai Slack", CatalogTransport::ClaudeAi { url: None }),
            &[],
            &ConnectorChoices::new(),
        );
        assert_eq!(slack.kind, ConnectorKind::OnlineService);
        assert_eq!(slack.location, None);

        let computer_use = info(
            &entry(
                concierge_computer_use::SERVER_NAME,
                CatalogTransport::Unknown,
            ),
            &[],
            &ConnectorChoices::new(),
        );
        assert_eq!(computer_use.kind, ConnectorKind::ProgramOnThisComputer);
    }

    #[test]
    fn the_default_and_the_effective_setting_come_from_the_layers() {
        let defaults = ConnectorChoices::only([]);
        let project = ConnectorChoices::only([ConnectorName::new("rea").unwrap()]);
        let shown = info(
            &entry("rea", CatalogTransport::Unknown),
            &[&project, &defaults],
            &defaults,
        );

        assert_eq!(shown.default, ConnectorSetting::Off);
        assert_eq!(shown.effective, ConnectorSetting::Allowed);
    }
}
