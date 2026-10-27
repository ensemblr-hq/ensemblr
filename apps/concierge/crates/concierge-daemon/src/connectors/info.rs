//! A catalog entry as clients see it: what it is in plain words, where it
//! is, and whether it works.

use concierge_computer_use::SERVER_NAME;
use concierge_core::{ConnectorChoices, ConnectorKind, ConnectorName, ENSEMBLR_CONNECTOR};
use concierge_protocol::{ConnectorInfo, ConnectorStatus, ConnectorTool};
use concierge_store::{CatalogEntry, CatalogStatus, CatalogTransport};

use crate::ensemblr::Bridge;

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

/// The Ensemblr Connector, which Concierge defines and the catalog never
/// holds (ADR 0124), for a scope whose layers are `layers`: listed once the
/// daemon has a control file to read, Connected while Ensemblr runs and
/// Failed with the reason otherwise.
pub(crate) fn ensemblr(
    bridge: &Bridge,
    layers: &[&ConnectorChoices],
    defaults: &ConnectorChoices,
) -> Option<(ConnectorName, ConnectorInfo)> {
    if !bridge.is_configured() {
        return None;
    }
    let name = ConnectorName::new(ENSEMBLR_CONNECTOR).ok()?;
    let error = bridge.problem();
    let info = ConnectorInfo {
        name: ENSEMBLR_CONNECTOR.to_owned(),
        kind: ConnectorKind::AppOnThisComputer,
        status: if error.is_none() {
            ConnectorStatus::Connected
        } else {
            ConnectorStatus::Failed
        },
        error,
        location: bridge.mcp_url(),
        tools: bridge.tools(),
        default: ConnectorChoices::effective(&[defaults], &name),
        inherited: ConnectorChoices::effective(layers.get(1..).unwrap_or_default(), &name),
        effective: ConnectorChoices::effective(layers, &name),
        seen: 0,
    };
    Some((name, info))
}

/// What `entry` is. A Codex app is an Online service, and so is a
/// transport Concierge doesn't know, except for Concierge's own Computer
/// use server, a program the daemon starts.
pub(crate) fn kind(entry: &CatalogEntry) -> ConnectorKind {
    match &entry.transport {
        CatalogTransport::Program { .. } => ConnectorKind::ProgramOnThisComputer,
        CatalogTransport::Http { url }
        | CatalogTransport::Sse { url }
        | CatalogTransport::WebSocket { url } => ConnectorKind::of_url(url),
        CatalogTransport::Unknown if entry.name.as_str() == SERVER_NAME => {
            ConnectorKind::ProgramOnThisComputer
        }
        CatalogTransport::ClaudeAi { .. }
        | CatalogTransport::CodexApp { .. }
        | CatalogTransport::Unknown => ConnectorKind::OnlineService,
    }
}

/// Where a Connector is: its URL without what may sign in to it, or the
/// program and its arguments with what looks like a credential left out.
/// `None` for a claude.ai connector or a Codex app, which their service
/// reaches for the user, and for a transport Concierge doesn't know.
fn location(transport: &CatalogTransport) -> Option<String> {
    match transport {
        CatalogTransport::Program { command, args, .. } => Some(
            std::iter::once(command.clone())
                .chain(redacted(args))
                .collect::<Vec<_>>()
                .join(" "),
        ),
        CatalogTransport::Http { url }
        | CatalogTransport::Sse { url }
        | CatalogTransport::WebSocket { url } => Some(without_secrets(url)),
        CatalogTransport::ClaudeAi { .. }
        | CatalogTransport::CodexApp { .. }
        | CatalogTransport::Unknown => None,
    }
}

/// What a hidden value shows instead.
const HIDDEN: &str = "…";

/// Words in the name of an option or a variable whose value is a
/// credential.
const SECRET_WORDS: [&str; 7] = [
    "key",
    "token",
    "secret",
    "password",
    "passwd",
    "auth",
    "credential",
];

/// The shortest argument that is taken for a key by its looks alone.
const KEY_LIKE: usize = 24;

/// The options whose value is a request header, which can carry a token
/// whatever its name: `mcp-remote`'s and `curl`'s.
const HEADER_OPTIONS: [&str; 2] = ["--header", "-H"];

/// `args` with what looks like a credential shown as [`HIDDEN`]: the value
/// of an option or a `NAME=value` whose name says it is one, the argument
/// after such an option or after a header option, the value of a
/// `Name: value` header whose name says it is one, a variable in capitals
/// set inline, an argument that looks like a key, and what may sign in to a
/// URL.
fn redacted(args: &[String]) -> Vec<String> {
    let mut shown = Vec::with_capacity(args.len());
    let mut hide_next = false;
    for argument in args {
        if std::mem::take(&mut hide_next) && !argument.starts_with('-') {
            shown.push(HIDDEN.to_owned());
            continue;
        }
        if argument.contains("://") {
            shown.push(without_secrets(argument));
        } else if let Some((name, _)) = argument.split_once(':')
            && is_header_name(name)
            && names_secret(name)
        {
            shown.push(format!("{name}: {HIDDEN}"));
        } else if let Some((name, _)) = argument.split_once('=')
            && (names_secret(name) || is_variable(name) || HEADER_OPTIONS.contains(&name))
        {
            shown.push(format!("{name}={HIDDEN}"));
        } else if HEADER_OPTIONS.contains(&argument.as_str())
            || (argument.starts_with('-') && names_secret(argument))
        {
            hide_next = true;
            shown.push(argument.clone());
        } else if looks_like_key(argument) {
            shown.push(HIDDEN.to_owned());
        } else {
            shown.push(argument.clone());
        }
    }
    shown
}

/// Whether `name`, an option or a variable, says its value is a
/// credential.
fn names_secret(name: &str) -> bool {
    let name = name.to_ascii_lowercase();
    SECRET_WORDS.iter().any(|word| name.contains(word))
}

/// Whether `name` could name a request header: one word of letters,
/// digits, `-` and `_`.
fn is_header_name(name: &str) -> bool {
    !name.is_empty()
        && name
            .chars()
            .all(|character| character.is_ascii_alphanumeric() || "-_".contains(character))
}

/// Whether `name` is a variable in capitals, `API_KEY` or `HOME`, as a
/// program's arguments set one inline.
fn is_variable(name: &str) -> bool {
    name.chars()
        .next()
        .is_some_and(|first| first.is_ascii_uppercase())
        && name.chars().all(|character| {
            character.is_ascii_uppercase() || character.is_ascii_digit() || character == '_'
        })
}

/// Whether `argument` looks like a key or a token by itself: long, one
/// word of letters, digits, `-`, `_` and `.`, with both letters and
/// digits, and no path in it.
fn looks_like_key(argument: &str) -> bool {
    argument.len() >= KEY_LIKE
        && argument
            .chars()
            .all(|character| character.is_ascii_alphanumeric() || "-_.".contains(character))
        && argument.chars().any(|character| character.is_ascii_digit())
        && argument
            .chars()
            .any(|character| character.is_ascii_alphabetic())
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

    use super::{info, redacted, without_secrets};

    fn entry(name: &str, transport: CatalogTransport) -> CatalogEntry {
        CatalogEntry {
            name: ConnectorName::new(name).unwrap(),
            transport,
            status: CatalogStatus::NeedsSignIn,
            error: None,
            error_code: None,
            tools: Vec::new(),
            scope: None,
            source: None,
            directory: None,
            reported_in: None,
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

    #[test]
    fn a_programs_arguments_are_shown_without_credentials() {
        let args: Vec<String> = [
            "--api-key=sk-ant-123",
            "--token",
            "abc",
            "--verbose",
            "--password",
            "--port=8080",
            "API_KEY=xyz",
            "HOME=/home/ada",
            "mode=fast",
            "https://me:pw@mcp.example.com/sse?key=1",
            "ghp_0123456789abcdefABCDEF0123",
            "@modelcontextprotocol/server-filesystem",
            "/home/ada/notes",
        ]
        .map(str::to_owned)
        .to_vec();

        assert_eq!(
            redacted(&args),
            [
                "--api-key=…",
                "--token",
                "…",
                "--verbose",
                "--password",
                "--port=8080",
                "API_KEY=…",
                "HOME=…",
                "mode=fast",
                "https://mcp.example.com/sse",
                "…",
                "@modelcontextprotocol/server-filesystem",
                "/home/ada/notes",
            ]
        );
    }

    #[test]
    fn a_header_given_as_an_argument_is_shown_without_its_value() {
        let args: Vec<String> = [
            "mcp-remote",
            "https://mcp.example.com/sse",
            "--header",
            "Authorization:Bearer abc",
            "-H",
            "X-Team: blue",
            "--header=Authorization: Bearer abc",
            "X-Api-Key: 123",
            "Authorization: Basic YWJj=",
            "Accept: text/event-stream",
        ]
        .map(str::to_owned)
        .to_vec();

        assert_eq!(
            redacted(&args),
            [
                "mcp-remote",
                "https://mcp.example.com/sse",
                "--header",
                "…",
                "-H",
                "…",
                "--header=…",
                "X-Api-Key: …",
                "Authorization: …",
                "Accept: text/event-stream",
            ]
        );
    }
}
