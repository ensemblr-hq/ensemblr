//! Folding what a `claude` or a `codex` says about its MCP servers into the
//! catalog.
//!
//! Each `claude` sees the servers its own configuration gives it: the
//! user's and the plugins' everywhere, a directory's own where it runs, and
//! none of those its Task turned off. So a report adds and updates the
//! servers it names, a directory's own under that directory, and forgets a
//! server it leaves out only when that `claude` would have loaded it.
//!
//! A `codex` adds only the apps of the user's Codex account (ADR 0096),
//! which no `claude` loads: its other servers come from Codex's own
//! configuration, not Claude Code's. So a Codex report adds, updates and
//! forgets Codex apps alone, and a Claude Code report never forgets one.
//! A Codex report that couldn't list the apps forgets none.

use std::path::PathBuf;

use concierge_computer_use::SERVER_NAME;
use concierge_core::{ConnectorName, ENSEMBLR_CONNECTOR, Harness};
use concierge_store::{CatalogEntry, CatalogKey, CatalogStatus, CatalogTool, CatalogTransport};
use ensemblr_harness::{McpServerConfig, McpServerState, McpServerStatus, McpTool};

use super::applies::{self, same_directory};

/// The `claude` or `codex` a report comes from, as far as the fold needs
/// it.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct Reporter {
    /// Which Harness it is: a Codex report speaks only for Codex apps.
    pub(crate) harness: Harness,
    /// Where it ran.
    pub(crate) working_directory: PathBuf,
    /// The servers it was told to leave out, which it doesn't report.
    pub(crate) denied: Vec<ConnectorName>,
    /// The servers Concierge defined for it with `--mcp-config`, whose
    /// definition in the report is Concierge's, not the user's.
    pub(crate) overridden: Vec<ConnectorName>,
    /// Whether it is known which servers it left out and which Concierge
    /// defined. A `claude` taken from the warm spare before Concierge kept
    /// that isn't, and its report forgets nothing.
    pub(crate) known: bool,
}

/// What a report changes in the catalog.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct Folded {
    /// The entries to write down, replacing those with the same key.
    pub(crate) save: Vec<CatalogEntry>,
    /// The entries to forget.
    pub(crate) remove: Vec<CatalogKey>,
}

impl Folded {
    /// Whether the report changes nothing.
    pub(crate) fn is_empty(&self) -> bool {
        self.save.is_empty() && self.remove.is_empty()
    }
}

/// What `report`, from `reporter` at `seen`, changes in the catalog that
/// holds `existing`.
pub(crate) fn fold(
    existing: &[CatalogEntry],
    report: &[McpServerStatus],
    reporter: &Reporter,
    seen: u64,
) -> Folded {
    let mut save = Vec::new();
    let mut listed = Listed::default();
    let mut apps_unlisted = false;
    for server in report {
        if is_codex_app(&server.config) != (reporter.harness == Harness::Codex) {
            continue;
        }
        // Codex couldn't list its apps: any of them may still be there.
        if matches!(&server.config, McpServerConfig::CodexApp { ids, .. } if ids.is_empty()) {
            apps_unlisted = true;
            continue;
        }
        let Ok(name) = ConnectorName::new(server.name.as_str()) else {
            continue;
        };
        // Concierge's own, whatever defined it: never learned (ADR 0124).
        if name.as_str() == ENSEMBLR_CONNECTOR {
            continue;
        }
        listed.names.push(name.clone());
        if reporter.overridden.contains(&name) {
            // A server Concierge defined reports none of its own scope, so
            // its entry is the one this `claude` would have loaded. One the
            // catalog doesn't have yet only counts as listed: the definition
            // in the report is Concierge's, and a probe learns the user's.
            // Concierge's own Computer use server has no other definition,
            // so its first report is its entry.
            match applies::find(existing, &name, &reporter.working_directory) {
                Some(earlier) => {
                    let entry = with_status(earlier.clone(), server, Some(earlier), reporter, seen);
                    if !same_but_seen(earlier, &entry) {
                        save.push(entry);
                    }
                }
                None if name.as_str() == SERVER_NAME => {
                    save.push(learned(name, server, None, reporter, seen));
                }
                None => {}
            }
            continue;
        }
        let key = CatalogKey {
            name: name.clone(),
            directory: directory_of(server, reporter),
        };
        let earlier = existing.iter().find(|entry| entry.key() == key);
        let entry = learned(name, server, earlier, reporter, seen);
        if earlier.is_none_or(|earlier| !same_but_seen(earlier, &entry)) {
            save.push(entry);
        }
        listed.keys.push(key);
    }
    let remove = if reporter.known {
        existing
            .iter()
            .filter(|entry| !listed.lists(entry))
            .filter(|entry| would_load(entry, reporter))
            .filter(|entry| !(apps_unlisted && is_codex_entry(entry)))
            .map(CatalogEntry::key)
            .collect()
    } else {
        Vec::new()
    };
    Folded { save, remove }
}

/// What a report lists: every name in it, and the entry each server it
/// defines itself resolves to.
#[derive(Debug, Default)]
struct Listed {
    names: Vec<ConnectorName>,
    keys: Vec<CatalogKey>,
}

impl Listed {
    /// Whether the report lists `entry`. A directory's own server is
    /// listed by its key alone: a `claude` there that reports the name
    /// from the user's settings, a plugin or claude.ai means the directory
    /// no longer defines it. One every `claude` loads is listed by its
    /// name, which a directory's own server of the same name hides there.
    fn lists(&self, entry: &CatalogEntry) -> bool {
        if entry.directory.is_some() {
            self.keys.contains(&entry.key())
        } else {
            self.names.contains(&entry.name)
        }
    }
}

/// The catalog entry for `server`, as `name`, as it reports itself.
fn learned(
    name: ConnectorName,
    server: &McpServerStatus,
    earlier: Option<&CatalogEntry>,
    reporter: &Reporter,
    seen: u64,
) -> CatalogEntry {
    let entry = CatalogEntry {
        transport: transport(&name, &server.config),
        name,
        status: CatalogStatus::Connected,
        error: None,
        error_code: None,
        tools: Vec::new(),
        scope: server.scope.clone(),
        source: server.source.clone(),
        directory: directory_of(server, reporter),
        reported_in: None,
        seen,
    };
    with_status(entry, server, earlier, reporter, seen)
}

/// `entry` with the status, error and tools `server` reports, seen at
/// `seen`. A status that holds in one directory only, Claude Code's own
/// switch or a code for why it didn't start, notes where it was reported.
fn with_status(
    entry: CatalogEntry,
    server: &McpServerStatus,
    earlier: Option<&CatalogEntry>,
    reporter: &Reporter,
    seen: u64,
) -> CatalogEntry {
    let (status, error) = status(server);
    let error_code = server.error_code.clone();
    let tools: Vec<CatalogTool> = server.tools.iter().map(tool).collect();
    // A server that didn't connect offers no tools; the ones it offered
    // when it last did are what Settings lists.
    let tools = match earlier {
        Some(earlier) if tools.is_empty() && status != CatalogStatus::Connected => {
            earlier.tools.clone()
        }
        _ => tools,
    };
    let reported_in = (status == CatalogStatus::Disabled || error_code.is_some())
        .then(|| reporter.working_directory.clone());
    CatalogEntry {
        status,
        error,
        error_code,
        tools,
        reported_in,
        seen,
        ..entry
    }
}

/// The directory whose configuration defines `server`, as the `claude`
/// `reporter` describes it: its working directory for a directory's own
/// server, and none for one every `claude` loads.
fn directory_of(server: &McpServerStatus, reporter: &Reporter) -> Option<PathBuf> {
    is_directorys(server.scope.as_deref(), server.source.as_deref())
        .then(|| reporter.working_directory.clone())
}

/// Whether `earlier` and `entry` differ in nothing but when they were seen,
/// so writing `entry` down would change nothing anyone reads.
fn same_but_seen(earlier: &CatalogEntry, entry: &CatalogEntry) -> bool {
    CatalogEntry {
        seen: entry.seen,
        ..earlier.clone()
    } == *entry
}

/// Whether the `claude` `reporter` describes would have loaded `entry` had
/// it still been configured: one of the user's, a plugin's or claude.ai's
/// anywhere, a directory's own where it ran, and never one it was told to
/// leave out or one Concierge defined for it. A `codex` would have loaded
/// every Codex app and nothing else; a `claude`, no Codex app.
fn would_load(entry: &CatalogEntry, reporter: &Reporter) -> bool {
    if reporter.denied.contains(&entry.name) || reporter.overridden.contains(&entry.name) {
        return false;
    }
    let codex = reporter.harness == Harness::Codex;
    if codex || is_codex_entry(entry) {
        return codex && is_codex_entry(entry);
    }
    let (scope, source) = (entry.scope.as_deref(), entry.source.as_deref());
    if is_global(scope, source) {
        return true;
    }
    is_directorys(scope, source)
        && entry
            .directory
            .as_deref()
            .is_some_and(|directory| same_directory(directory, &reporter.working_directory))
}

/// Whether `config` is an app of the user's Codex account.
fn is_codex_app(config: &McpServerConfig) -> bool {
    matches!(config, McpServerConfig::CodexApp { .. })
}

/// Whether `entry` is an app of the user's Codex account.
fn is_codex_entry(entry: &CatalogEntry) -> bool {
    matches!(entry.transport, CatalogTransport::CodexApp { .. })
}

/// Whether a server comes from configuration every `claude` reads,
/// wherever it runs.
fn is_global(scope: Option<&str>, source: Option<&str>) -> bool {
    const GLOBAL: [&str; 5] = ["user", "plugin", "claudeai", "managed", "enterprise"];
    source.is_some_and(|source| GLOBAL.contains(&source))
        || (source.is_none() && scope.is_some_and(|scope| GLOBAL.contains(&scope)))
}

/// Whether a server comes from one directory's configuration: its
/// `.mcp.json`, or the user's settings for that directory.
fn is_directorys(scope: Option<&str>, source: Option<&str>) -> bool {
    const DIRECTORY: [&str; 2] = ["project", "local"];
    source.is_some_and(|source| DIRECTORY.contains(&source))
        || (source.is_none() && scope.is_some_and(|scope| DIRECTORY.contains(&scope)))
}

/// How the catalog keeps `config`, the server `name`'s. A server's headers
/// never reach it, and neither does the environment of Concierge's own
/// Computer use server, which holds the token of the Task it was given to.
fn transport(name: &ConnectorName, config: &McpServerConfig) -> CatalogTransport {
    match config {
        McpServerConfig::Stdio { command, args, env } => CatalogTransport::Program {
            command: command.clone(),
            args: args.clone(),
            env: if name.as_str() == SERVER_NAME {
                Vec::new()
            } else {
                env.clone()
            },
        },
        McpServerConfig::Http { url } => CatalogTransport::Http { url: url.clone() },
        McpServerConfig::Sse { url } => CatalogTransport::Sse { url: url.clone() },
        McpServerConfig::WebSocket { url } => CatalogTransport::WebSocket { url: url.clone() },
        McpServerConfig::ClaudeAiProxy { url } => CatalogTransport::ClaudeAi { url: url.clone() },
        McpServerConfig::CodexApp { ids, tool_prefixes } => CatalogTransport::CodexApp {
            ids: ids.clone(),
            tool_prefixes: tool_prefixes.clone(),
        },
        McpServerConfig::Other { .. } => CatalogTransport::Unknown,
    }
}

/// The catalog's status for `server`, and why it didn't work. A status
/// Claude Code has that Concierge doesn't know reads as failed, in its
/// words.
fn status(server: &McpServerStatus) -> (CatalogStatus, Option<String>) {
    let status = match &server.state {
        McpServerState::Connected => CatalogStatus::Connected,
        McpServerState::Failed => CatalogStatus::Failed,
        McpServerState::NeedsAuth => CatalogStatus::NeedsSignIn,
        McpServerState::Pending => CatalogStatus::Starting,
        McpServerState::Disabled => CatalogStatus::Disabled,
        McpServerState::Other(word) => {
            let error = server.error.clone().unwrap_or_else(|| {
                format!("Claude Code reported it as \"{}\".", word.escape_debug())
            });
            return (CatalogStatus::Failed, Some(error));
        }
    };
    (status, server.error.clone())
}

fn tool(tool: &McpTool) -> CatalogTool {
    CatalogTool {
        name: tool.name.clone(),
        description: tool.description.clone(),
        read_only: tool.read_only,
        destructive: tool.destructive,
    }
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use concierge_core::{ConnectorName, Harness};
    use concierge_store::{CatalogEntry, CatalogKey, CatalogStatus, CatalogTransport};
    use ensemblr_harness::{McpServerConfig, McpServerState, McpServerStatus, McpTool};

    use super::{Reporter, fold};

    fn name(text: &str) -> ConnectorName {
        ConnectorName::new(text).unwrap()
    }

    fn key(text: &str, directory: Option<&str>) -> CatalogKey {
        CatalogKey {
            name: name(text),
            directory: directory.map(PathBuf::from),
        }
    }

    fn server(name: &str, source: &str, config: McpServerConfig) -> McpServerStatus {
        McpServerStatus {
            name: name.to_owned(),
            state: McpServerState::Connected,
            error: None,
            error_code: None,
            scope: Some(source.to_owned()),
            source: Some(source.to_owned()),
            config,
            tools: vec![McpTool {
                name: "go".to_owned(),
                description: None,
                read_only: false,
                destructive: false,
            }],
        }
    }

    fn http(url: &str) -> McpServerConfig {
        McpServerConfig::Http {
            url: url.to_owned(),
        }
    }

    fn reporter(directory: &str) -> Reporter {
        Reporter {
            working_directory: PathBuf::from(directory),
            known: true,
            ..Reporter::default()
        }
    }

    fn catalog(report: &[McpServerStatus], from: &Reporter) -> Vec<CatalogEntry> {
        fold(&[], report, from, 1).save
    }

    #[test]
    fn a_report_learns_each_server_with_how_it_is_reached() {
        let report = [
            server("linear", "user", http("https://mcp.linear.app/mcp")),
            server(
                "files",
                "project",
                McpServerConfig::Stdio {
                    command: "files-mcp".to_owned(),
                    args: vec!["--root".to_owned()],
                    env: vec![("TOKEN".to_owned(), "x".to_owned())],
                },
            ),
        ];
        let saved = catalog(&report, &reporter("/work"));

        assert_eq!(saved.len(), 2);
        assert_eq!(
            saved[0].transport,
            CatalogTransport::Http {
                url: "https://mcp.linear.app/mcp".to_owned()
            }
        );
        assert_eq!(saved[0].directory, None);
        assert_eq!(saved[1].directory, Some(PathBuf::from("/work")));
        assert!(matches!(
            saved[1].transport,
            CatalogTransport::Program { ref env, .. } if env.len() == 1
        ));
    }

    #[test]
    fn a_global_server_left_out_of_a_report_is_forgotten_unless_it_was_denied() {
        let from = reporter("/work");
        let existing = catalog(
            &[
                server("linear", "user", http("https://a/")),
                server("plugin:hm:rea", "plugin", http("https://b/")),
            ],
            &from,
        );

        let gone = fold(&existing, &[], &from, 2);
        assert_eq!(
            gone.remove,
            vec![key("linear", None), key("plugin:hm:rea", None)]
        );

        let denied = Reporter {
            denied: vec![name("plugin:hm:rea")],
            ..from.clone()
        };
        assert_eq!(
            fold(&existing, &[], &denied, 2).remove,
            vec![key("linear", None)]
        );

        let unknown = Reporter {
            known: false,
            ..from
        };
        assert!(fold(&existing, &[], &unknown, 2).is_empty());
    }

    #[test]
    fn a_directorys_own_server_is_forgotten_only_by_a_claude_in_that_directory() {
        let existing = catalog(
            &[server("files", "project", http("https://c/"))],
            &reporter("/work"),
        );

        assert!(fold(&existing, &[], &reporter("/elsewhere"), 2).is_empty());
        assert_eq!(
            fold(&existing, &[], &reporter("/work"), 2).remove,
            vec![key("files", Some("/work"))]
        );
    }

    #[test]
    fn a_server_concierge_defined_keeps_the_users_definition() {
        let from = reporter("/work");
        let existing = catalog(
            &[server(
                "plugin:hm:rea",
                "plugin",
                McpServerConfig::Stdio {
                    command: "rea".to_owned(),
                    args: Vec::new(),
                    env: Vec::new(),
                },
            )],
            &from,
        );
        let bridged = McpServerStatus {
            state: McpServerState::Failed,
            error: Some("didn't start".to_owned()),
            tools: Vec::new(),
            ..server(
                "plugin:hm:rea",
                "dynamic",
                McpServerConfig::Stdio {
                    command: "/usr/libexec/concierge-sandbox-init".to_owned(),
                    args: vec!["--pipe".to_owned()],
                    env: Vec::new(),
                },
            )
        };
        let overriding = Reporter {
            overridden: vec![name("plugin:hm:rea")],
            ..from
        };

        let folded = fold(&existing, &[bridged], &overriding, 2);

        let entry = &folded.save[0];
        assert_eq!(entry.transport, existing[0].transport);
        assert_eq!(entry.source.as_deref(), Some("plugin"));
        assert_eq!(entry.status, CatalogStatus::Failed);
        assert_eq!(entry.error.as_deref(), Some("didn't start"));
        // The tools it offered when it last connected stay listed.
        assert_eq!(entry.tools, existing[0].tools);
    }

    #[test]
    fn a_report_that_changes_nothing_but_the_time_writes_nothing() {
        let from = reporter("/work");
        let report = [server("linear", "user", http("https://a/"))];
        let existing = catalog(&report, &from);

        assert!(fold(&existing, &report, &from, 99).is_empty());
    }

    #[test]
    fn a_status_concierge_doesnt_know_reads_as_failed_in_claude_codes_words() {
        let odd = McpServerStatus {
            state: McpServerState::Other("sleeping".to_owned()),
            ..server("linear", "user", http("https://a/"))
        };

        let saved = catalog(&[odd], &reporter("/work"));

        assert_eq!(saved[0].status, CatalogStatus::Failed);
        assert_eq!(
            saved[0].error.as_deref(),
            Some("Claude Code reported it as \"sleeping\".")
        );
    }

    #[test]
    fn the_same_name_in_two_directories_is_kept_twice_and_each_updated_in_its_own() {
        let files = |url: &str| server("files", "project", http(url));
        let mut existing = catalog(&[files("https://taxes/")], &reporter("/work/taxes"));
        existing.extend(catalog(&[files("https://mail/")], &reporter("/work/mail")));
        assert_eq!(existing.len(), 2);

        let folded = fold(
            &existing,
            &[files("https://taxes-2/")],
            &reporter("/work/taxes"),
            2,
        );

        assert_eq!(folded.remove, Vec::new());
        assert_eq!(folded.save.len(), 1);
        assert_eq!(
            folded.save[0].directory.as_deref(),
            Some(std::path::Path::new("/work/taxes"))
        );
        assert_eq!(
            folded.save[0].transport,
            CatalogTransport::Http {
                url: "https://taxes-2/".to_owned()
            }
        );
    }

    #[test]
    fn a_report_keeps_claude_codes_code_for_why_a_server_didnt_start() {
        let waiting = McpServerStatus {
            state: McpServerState::Failed,
            error: Some("MCP server not approved for this project".to_owned()),
            error_code: Some("APPROVAL_REQUIRED".to_owned()),
            ..server("files", "project", http("https://c/"))
        };

        let saved = catalog(&[waiting], &reporter("/work"));

        assert_eq!(saved[0].error_code.as_deref(), Some("APPROVAL_REQUIRED"));
    }

    #[test]
    fn a_server_concierge_defined_that_the_catalog_doesnt_know_is_not_saved() {
        let from = Reporter {
            overridden: vec![name("rea")],
            ..reporter("/work")
        };
        let bridged = server(
            "rea",
            "dynamic",
            McpServerConfig::Stdio {
                command: "/usr/libexec/concierge-sandbox-init".to_owned(),
                args: vec!["--pipe".to_owned()],
                env: Vec::new(),
            },
        );

        assert!(fold(&[], &[bridged], &from, 1).is_empty());
    }

    #[test]
    fn a_directorys_server_its_claude_now_reports_from_the_users_settings_is_forgotten() {
        let existing = catalog(
            &[server("files", "project", http("https://old/"))],
            &reporter("/work"),
        );

        let folded = fold(
            &existing,
            &[server("files", "user", http("https://users/"))],
            &reporter("/work"),
            2,
        );

        assert_eq!(folded.remove, vec![key("files", Some("/work"))]);
        assert_eq!(folded.save[0].key(), key("files", None));
    }

    #[test]
    fn the_users_server_a_directorys_own_hides_there_is_kept() {
        let existing = catalog(
            &[server("files", "user", http("https://users/"))],
            &reporter("/home/ada"),
        );

        let folded = fold(
            &existing,
            &[server("files", "project", http("https://own/"))],
            &reporter("/work"),
            2,
        );

        assert_eq!(folded.remove, Vec::new());
        assert_eq!(folded.save[0].key(), key("files", Some("/work")));
    }

    #[test]
    fn a_status_claude_code_keeps_per_directory_notes_where_it_was_reported() {
        let disabled = McpServerStatus {
            state: McpServerState::Disabled,
            tools: Vec::new(),
            ..server("linear", "user", http("https://a/"))
        };
        let waiting = McpServerStatus {
            state: McpServerState::Failed,
            error_code: Some("APPROVAL_REQUIRED".to_owned()),
            ..server("files", "project", http("https://c/"))
        };
        let working = server("rea", "user", http("https://b/"));

        let saved = catalog(&[disabled, waiting, working], &reporter("/work"));

        let reported_in: Vec<Option<PathBuf>> = saved
            .iter()
            .map(|entry| entry.reported_in.clone())
            .collect();
        assert_eq!(
            reported_in,
            [
                Some(PathBuf::from("/work")),
                Some(PathBuf::from("/work")),
                None
            ]
        );
    }

    #[test]
    fn computer_use_is_learned_from_the_claude_concierge_gave_it_to_without_its_environment() {
        let computer_use = server(
            concierge_computer_use::SERVER_NAME,
            "dynamic",
            McpServerConfig::Stdio {
                command: "concierge-computer-use-mcp".to_owned(),
                args: Vec::new(),
                env: vec![("CONCIERGE_COMPUTER_USE_TOKEN".to_owned(), "t".to_owned())],
            },
        );
        let given = Reporter {
            overridden: vec![name(concierge_computer_use::SERVER_NAME)],
            ..reporter("/work")
        };

        for from in [given, reporter("/work")] {
            let saved = catalog(std::slice::from_ref(&computer_use), &from);

            assert_eq!(saved.len(), 1);
            assert!(matches!(
                &saved[0].transport,
                CatalogTransport::Program { command, env, .. }
                    if command == "concierge-computer-use-mcp" && env.is_empty()
            ));
        }
    }

    fn app(text: &str, id: &str) -> McpServerStatus {
        McpServerStatus {
            scope: None,
            ..server(
                &format!("Codex {text}"),
                "codex",
                McpServerConfig::CodexApp {
                    ids: vec![id.to_owned()],
                    tool_prefixes: vec![format!("mcp__codex_apps__{}.", text.to_lowercase())],
                },
            )
        }
    }

    fn codex(directory: &str) -> Reporter {
        Reporter {
            harness: Harness::Codex,
            ..reporter(directory)
        }
    }

    #[test]
    fn a_codex_report_saves_its_apps_and_forgets_none_of_claude_codes_servers() {
        let existing = catalog(
            &[server("linear", "user", http("https://a/"))],
            &reporter("/home/ada"),
        );
        let report = [
            app("GitHub", "connector_1"),
            // Codex's own configuration, not Claude Code's: not folded.
            server("rea", "user", http("https://b/")),
        ];

        let folded = fold(&existing, &report, &codex("/home/ada"), 2);

        assert_eq!(folded.remove, Vec::new());
        assert_eq!(folded.save.len(), 1);
        let saved = &folded.save[0];
        assert_eq!(saved.key(), key("Codex GitHub", None));
        assert_eq!(
            saved.transport,
            CatalogTransport::CodexApp {
                ids: vec!["connector_1".to_owned()],
                tool_prefixes: vec!["mcp__codex_apps__github.".to_owned()],
            }
        );
    }

    #[test]
    fn a_claude_code_report_forgets_no_codex_app() {
        let existing = catalog(&[app("GitHub", "connector_1")], &codex("/home/ada"));
        assert_eq!(existing.len(), 1);

        assert!(fold(&existing, &[], &reporter("/home/ada"), 2).is_empty());
    }

    #[test]
    fn a_codex_report_missing_an_app_forgets_it_unless_it_was_denied() {
        let from = codex("/work");
        let existing = catalog(
            &[app("GitHub", "connector_1"), app("Linear", "connector_2")],
            &from,
        );

        let folded = fold(&existing, &[app("Linear", "connector_2")], &from, 2);
        assert_eq!(folded.remove, vec![key("Codex GitHub", None)]);

        let denied = Reporter {
            denied: vec![name("Codex GitHub")],
            ..from
        };
        assert!(fold(&existing, &[app("Linear", "connector_2")], &denied, 2).is_empty());
    }

    #[test]
    fn a_codex_report_that_couldnt_list_its_apps_forgets_none() {
        let from = codex("/work");
        let existing = catalog(&[app("GitHub", "connector_1")], &from);
        let unlisted = McpServerStatus {
            name: "codex_apps".to_owned(),
            state: McpServerState::NeedsAuth,
            tools: Vec::new(),
            ..app("Apps", "x")
        };
        let unlisted = McpServerStatus {
            config: McpServerConfig::CodexApp {
                ids: Vec::new(),
                tool_prefixes: Vec::new(),
            },
            ..unlisted
        };

        assert!(fold(&existing, &[unlisted], &from, 2).is_empty());
    }

    #[test]
    fn the_ensemblr_server_is_never_learned_whoever_defined_it() {
        let report = [
            server("ensemblr", "dynamic", http("http://127.0.0.1:43127/mcp")),
            server("linear", "user", http("https://mcp.linear.app/mcp")),
        ];
        let saved = catalog(&report, &reporter("/work"));

        assert_eq!(saved.len(), 1);
        assert_eq!(saved[0].name, name("linear"));
    }
}
