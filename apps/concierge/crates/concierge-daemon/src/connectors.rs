//! Connectors on the daemon's side (ADR 0056): the catalog of every MCP
//! server a `claude` on this Machine reported, and every app of the user's
//! Codex account a `codex` did (ADR 0096), what the defaults, a Project, an
//! Automation or a Task say about each, and what a Task's `claude` or
//! `codex` starts with because of it.
//!
//! The catalog and the defaults are this Machine's, kept beside the log;
//! what a Project, an Automation or a Task says is in the log and travels
//! with it. A change to the defaults, a Project or an Automation applies
//! from the next `claude` a Task starts. A change to a Task that only opens
//! Connectors up waits for the turn to end; any other stops its `claude` at
//! once, as ADR 0083 says.

mod applies;
mod fold;
mod hosting;
mod info;
pub(crate) mod loopback;
mod notice;
pub(crate) mod pi;
mod plan;
mod probe;

use std::path::{Path, PathBuf};

use concierge_core::{
    AccessLevel, ConnectorChange, ConnectorChoices, ConnectorName, ConnectorSetting, Harness, Task,
};
use concierge_event::{AutomationEvent, Event, ProjectEvent};
use concierge_protocol::{
    ConnectorChangeSpec, ConnectorScope, ConnectorsReport, Failure, FailureKind,
    NamedConnectorSetting,
};
use concierge_store::{CatalogEntry, CatalogTransport, Reader, StoreError, defaults_meta};
use ensemblr_harness::{McpServerConfig, McpServerStatus, mcp_tool_prefix};
use serde_json::Value;

pub(crate) use fold::Reporter;
pub(crate) use hosting::host;
pub(crate) use notice::{Failed, servers_failed};
pub(crate) use plan::{ENSEMBLR_SETTINGS_TOOL, Plan};
pub(crate) use probe::{
    CatalogProbes, listing_settings, probe_after_launch, probe_after_sign_in, probe_after_start,
};

use crate::automation::unknown_automation;
use crate::layout::Layout;
use crate::projects::unknown_project;
use crate::registry::{Registry, Shared, internal, unknown_task};
use crate::store::StoreFailure;

/// What the names of the tools of every Codex app start with.
const CODEX_APPS: &str = "mcp__codex_apps__";

/// What a call reaches that nothing was decided about when its Harness started.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Undecided {
    /// This MCP server, new to this Machine.
    Server(ConnectorName),
    /// Every MCP server, those new to this Machine too: a Pi call that reads
    /// resources and names no server.
    EveryServer,
    /// A Codex app that the catalog doesn't have. Its tools' names don't say
    /// which Connector it is.
    CodexApp,
}

/// Whether `layers` allow every Connector that none of them names.
pub(crate) fn allow_the_others(layers: &[ConnectorChoices]) -> bool {
    let others = layers.iter().find_map(ConnectorChoices::others);
    others.is_none_or(|setting| setting == ConnectorSetting::Allowed)
}

/// What a Task's running `claude` was started with for its Connectors.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct Launched {
    /// What its reports about its MCP servers mean for the catalog.
    pub(crate) reporter: Reporter,
    /// Its Ask first Connectors, each with a prefix of its tools.
    pub(crate) ask_first: Vec<(String, ConnectorName)>,
    /// The prefixes of the calls to the tools of the Codex apps it started
    /// with, each with its Connector.
    pub(crate) app_prefixes: Vec<(String, ConnectorName)>,
    /// Every Connector its settings decided about, and every one decided
    /// since: a server it reports that isn't here is new to it.
    pub(crate) decided: Vec<ConnectorName>,
    /// The Connectors it loaded that turned out to be Off for its Task:
    /// new to the catalog when it started, so nothing left them out. Each
    /// with a prefix of its tools.
    pub(crate) turned_off: Vec<(String, ConnectorName)>,
    /// Where the catalog probe goes once it has answered its first
    /// `mcp_status`, when it runs Programs on the host: their own
    /// definitions never show in its reports.
    pub(crate) probe: Option<PathBuf>,
    /// Whether it is a Pi: its tools carry the names Pi gives them, and its
    /// resource tools name their server in an argument (ADR 0089).
    pub(crate) pi_names: bool,
    /// The tools every call to which asks, by their whole name, each with
    /// its Connector.
    pub(crate) always_ask: Vec<(String, ConnectorName)>,
    /// With the Ensemblr Connector on, the count of Ensemblr's link it
    /// started at: another one makes it out of date (ADR 0124).
    pub(crate) ensemblr: Option<u64>,
    /// Whether asking Ensemblr for its token failed: it is out of date for
    /// the next turn, which asks again.
    pub(crate) ensemblr_retry: bool,
}

impl Launched {
    /// What a `claude` started in `working_directory` with `plan` holds,
    /// with the servers in `overridden` defined by Concierge.
    pub(crate) fn new(
        plan: &Plan,
        working_directory: PathBuf,
        overridden: Vec<ConnectorName>,
    ) -> Self {
        Self {
            reporter: Reporter {
                harness: plan.harness,
                working_directory,
                denied: plan.denied.clone(),
                overridden,
                known: true,
            },
            ask_first: plan.ask_prefixes(),
            app_prefixes: plan.app_prefixes.clone(),
            decided: plan.decided.clone(),
            turned_off: Vec::new(),
            probe: None,
            pi_names: false,
            always_ask: plan.always_ask(),
            ensemblr: None,
            ensemblr_retry: false,
        }
    }

    /// This with Concierge's tools for starting agents among its servers
    /// (ADR 0326). They are Concierge's own, so its reports say nothing about
    /// them to the catalog, and nothing is left to decide about them.
    #[must_use]
    pub(crate) fn with_agents(self) -> Self {
        let Ok(name) = ConnectorName::new(crate::agents::SERVER_NAME) else {
            return self;
        };
        let overridden = [self.reporter.overridden, vec![name.clone()]].concat();
        Self {
            reporter: Reporter {
                overridden,
                ..self.reporter
            },
            decided: [self.decided, vec![name]].concat(),
            ..self
        }
    }

    /// What a call of `tool` with `input` reaches, when nothing was decided
    /// about it. `None` for what was, and for a tool of no MCP server.
    pub(crate) fn undecided_by(&self, tool: &str, input: &Value) -> Option<Undecided> {
        if self.pi_names && pi::is_resource_tool(tool) {
            let Some(server) = pi::named_server(input) else {
                return Some(Undecided::EveryServer);
            };
            let known = self.decided.iter().any(|name| name.as_str() == server);
            return ConnectorName::new(server)
                .ok()
                .filter(|_| !known)
                .map(Undecided::Server);
        }
        let (server, _) = tool.strip_prefix("mcp__")?.split_once("__")?;
        let known = self.decided.iter().any(|name| {
            tool.starts_with(&mcp_tool_prefix(name.as_str()))
                || (self.pi_names && tool.starts_with(&pi::tool_prefix(name.as_str())))
        }) || self
            .app_prefixes
            .iter()
            .any(|(prefix, _)| tool.starts_with(prefix.as_str()));
        if known {
            return None;
        }
        if self.reporter.harness == Harness::Codex && tool.starts_with(CODEX_APPS) {
            return Some(Undecided::CodexApp);
        }
        ConnectorName::new(server).ok().map(Undecided::Server)
    }

    /// This, refusing the calls to the Connectors it was told to leave out.
    /// Claude Code's settings leave them out; another Harness reads its own
    /// configuration, so its calls to them are refused instead (ADR 0087).
    #[must_use]
    pub(crate) fn refusing_denied(self) -> Self {
        let denied: Vec<(String, ConnectorName)> = self
            .reporter
            .denied
            .iter()
            .flat_map(|name| {
                plan::tool_prefixes(&self.app_prefixes, name)
                    .into_iter()
                    .map(|prefix| (prefix, name.clone()))
            })
            .collect();
        let turned_off = self.turned_off.iter().cloned().chain(denied).collect();
        Self { turned_off, ..self }
    }

    /// This, naming the tools of its Connectors as Pi does: a Pi Task also
    /// matches its calls by the prefix Pi gives (ADR 0089). Matching both
    /// forms only ever asks or refuses more.
    #[must_use]
    pub(crate) fn naming_tools_as_pi(self) -> Self {
        Self {
            pi_names: true,
            ..self
        }
    }

    /// This, as the calls of a Harness on `harness` are judged by it. Claude
    /// Code leaves out what it was told to and names tools as the plan does.
    #[must_use]
    pub(crate) fn held_by(self, harness: Harness) -> Self {
        match harness {
            Harness::ClaudeCode => self,
            Harness::Codex | Harness::Muse => self.refusing_denied(),
            Harness::Pi => self.refusing_denied().naming_tools_as_pi(),
        }
    }

    /// The Connector `tool` belongs to, when it is one set to Ask first:
    /// every call to it asks the user, whatever the Approval mode.
    pub(crate) fn asks_first(&self, tool: &str) -> Option<&ConnectorName> {
        self.owner(&self.ask_first, tool).or_else(|| {
            self.always_ask
                .iter()
                .find(|(always, _)| always == tool)
                .map(|(_, name)| name)
        })
    }

    /// The Connector `tool` belongs to, when it is one that turned out to
    /// be Off for the Task after its `claude` loaded it.
    pub(crate) fn turned_off(&self, tool: &str) -> Option<&ConnectorName> {
        self.owner(&self.turned_off, tool)
    }

    /// The Ask first Connector a Pi call to `tool` with `input` reads the
    /// resources of: see [`Self::resource_owner`].
    pub(crate) fn asks_first_for_resources(
        &self,
        tool: &str,
        input: &Value,
    ) -> Option<&ConnectorName> {
        self.resource_owner(&self.ask_first, tool, input)
    }

    /// The Off Connector a Pi call to `tool` with `input` reads the
    /// resources of: see [`Self::resource_owner`].
    pub(crate) fn turned_off_for_resources(
        &self,
        tool: &str,
        input: &Value,
    ) -> Option<&ConnectorName> {
        self.resource_owner(&self.turned_off, tool, input)
    }

    /// The Connector of `entries` whose tools `tool` is one of, by the
    /// prefix Claude Code gives them or, for a Pi, the one Pi does.
    fn owner<'a>(
        &self,
        entries: &'a [(String, ConnectorName)],
        tool: &str,
    ) -> Option<&'a ConnectorName> {
        entries
            .iter()
            .find(|(prefix, name)| {
                tool.starts_with(prefix.as_str())
                    || (self.pi_names && tool.starts_with(&pi::tool_prefix(name.as_str())))
            })
            .map(|(_, name)| name)
    }

    /// The Connector of `entries` a Pi call to `tool` with `input` reads
    /// the resources of: Pi's resource tools name the server in `server`,
    /// not in their own name. A call that names none reaches every server,
    /// so any Connector of `entries` is one it reaches.
    fn resource_owner<'a>(
        &self,
        entries: &'a [(String, ConnectorName)],
        tool: &str,
        input: &Value,
    ) -> Option<&'a ConnectorName> {
        if !(self.pi_names && pi::is_resource_tool(tool)) {
            return None;
        }
        let server = pi::named_server(input);
        entries
            .iter()
            .map(|(_, name)| name)
            .find(|name| server.is_none_or(|server| name.as_str() == server))
    }

    /// The servers in `reported` its settings didn't decide about, each
    /// with the prefixes of the calls to its tools: those a Codex app
    /// reports, and the one Claude Code gives any other. A Codex report
    /// that couldn't list its apps names none of them. A Codex app is known by
    /// its prefixes: a layer can name one that the catalog doesn't have, and
    /// then nothing ties its calls to that name yet.
    pub(crate) fn undecided(
        &self,
        reported: &[McpServerStatus],
    ) -> Vec<(ConnectorName, Vec<String>)> {
        let mut names: Vec<(ConnectorName, Vec<String>)> = reported
            .iter()
            .filter_map(|server| {
                let name = ConnectorName::new(server.name.as_str()).ok()?;
                let prefixes = match &server.config {
                    McpServerConfig::CodexApp { ids, .. } if ids.is_empty() => return None,
                    McpServerConfig::CodexApp { tool_prefixes, .. } => tool_prefixes.clone(),
                    _ => vec![mcp_tool_prefix(name.as_str())],
                };
                Some((name, prefixes))
            })
            .filter(|(name, prefixes)| !self.decided.contains(name) || self.is_new_app(prefixes))
            .collect();
        names.sort();
        names.dedup_by(|left, right| left.0 == right.0);
        names
    }

    /// Whether `prefixes` are of a Codex app that it doesn't know by one of
    /// them.
    fn is_new_app(&self, prefixes: &[String]) -> bool {
        prefixes.iter().any(|prefix| {
            let mut known = self.app_prefixes.iter().map(|(known, _)| known);
            prefix.starts_with(CODEX_APPS) && !known.any(|known| known == prefix)
        })
    }

    /// Decides about `names`, new to it, each with the prefixes of its
    /// tools, as `layers` say: an Off one's calls are refused, an Ask first
    /// one's always ask.
    pub(crate) fn decide(
        &mut self,
        names: Vec<(ConnectorName, Vec<String>)>,
        layers: &[ConnectorChoices],
    ) {
        let refs: Vec<&ConnectorChoices> = layers.iter().collect();
        for (name, prefixes) in names {
            if self.is_new_app(&prefixes) {
                let app = prefixes.iter().map(|prefix| (prefix.clone(), name.clone()));
                self.app_prefixes.extend(app);
            }
            let decided = match ConnectorChoices::effective(&refs, &name) {
                ConnectorSetting::Off => Some(&mut self.turned_off),
                ConnectorSetting::AskFirst => Some(&mut self.ask_first),
                ConnectorSetting::Allowed => None,
            };
            if let Some(decided) = decided {
                decided.extend(prefixes.into_iter().map(|prefix| (prefix, name.clone())));
            }
            self.decided.push(name);
        }
    }
}

/// The tool of the MCP server `server` that `name` calls, however `harness`
/// writes that: with the server's name as Claude Code or as Pi spells it, or
/// with the twelve digits Codex alone adds to a name two servers share.
/// Returns it, or `None` for any other tool.
pub(crate) fn tool_of<'a>(server: &str, name: &'a str, harness: Harness) -> Option<&'a str> {
    [mcp_tool_prefix(server), pi::tool_prefix(server)]
        .iter()
        .find_map(|prefix| {
            name.strip_prefix(prefix.as_str()).or_else(|| {
                if harness != Harness::Codex {
                    return None;
                }
                let stem = prefix.strip_suffix("__")?;
                let marked = name.strip_prefix(stem)?.strip_prefix('_')?;
                let (hash, tool) = marked.split_once("__")?;
                let digits = hash.len() == 12 && hash.bytes().all(|byte| byte.is_ascii_hexdigit());
                digits.then_some(tool)
            })
        })
        .filter(|tool| !tool.is_empty() && !tool.contains("__"))
}

/// What the layers of a scope say, the scope's own first and the defaults
/// last.
type Layers = Vec<ConnectorChoices>;

/// The layers `task` runs with: its own, its Automation's while it is a
/// Run and the Automation is still there, its Project's, then the
/// defaults.
pub(crate) fn task_layers(reader: &Reader, task: &Task) -> Result<Layers, StoreError> {
    let mut layers = vec![reader.task_connectors(task.id())?.unwrap_or_default()];
    if let Some(run) = reader.run_of_task(task.id())?
        && let Some(automation) = reader.automation_connectors(run.automation())?
    {
        layers.push(automation);
    }
    if let Some(project) = task.project()
        && let Some(choices) = reader.project_connectors(project)?
    {
        layers.push(choices);
    }
    layers.push(reader.connector_defaults()?);
    Ok(layers)
}

/// Reads `task`'s next-start Connector layers from `reader` and returns whether
/// Ensemblr is allowed, including its Automation, Project and default choices.
///
/// # Errors
/// Returns the store error if any Connector layer cannot be read.
pub(crate) fn ensemblr_on(reader: &Reader, task: &Task) -> Result<bool, StoreError> {
    let layers = task_layers(reader, task)?;
    let refs: Vec<&ConnectorChoices> = layers.iter().collect();
    Ok(plan::ensemblr_on(&refs))
}

/// The layers of `scope`, or `None` when the store doesn't know what it
/// belongs to.
fn layers(reader: &Reader, scope: ConnectorScope) -> Result<Option<Layers>, StoreError> {
    let defaults = reader.connector_defaults()?;
    Ok(match scope {
        ConnectorScope::Defaults => Some(vec![defaults]),
        ConnectorScope::Project { project } => {
            if reader.project(project)?.is_none() {
                return Ok(None);
            }
            let own = reader.project_connectors(project)?.unwrap_or_default();
            Some(vec![own, defaults])
        }
        ConnectorScope::Automation { automation } => {
            let Some(found) = reader.automation(automation)? else {
                return Ok(None);
            };
            let mut layers = vec![
                reader
                    .automation_connectors(automation)?
                    .unwrap_or_default(),
            ];
            if let Some(project) = found.definition().project()
                && let Some(choices) = reader.project_connectors(project)?
            {
                layers.push(choices);
            }
            layers.push(defaults);
            Some(layers)
        }
        ConnectorScope::Task { task } => match reader.task(task)? {
            Some(summary) => Some(task_layers(reader, &summary.task)?),
            None => None,
        },
    })
}

/// Which of the catalog's entries a report about a scope shows.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Shown {
    /// Those a `claude` in this directory loads: a Task's working
    /// directory, or a Project's.
    In(PathBuf),
    /// Those every `claude` loads: an Automation in no Project, whose Runs
    /// may run anywhere.
    Everywhere,
    /// Every name once, as last seen: the defaults, which every Task
    /// starts from wherever it runs.
    Latest,
}

impl Shown {
    fn pick<'a>(&self, catalog: &'a [CatalogEntry]) -> Vec<&'a CatalogEntry> {
        match self {
            Self::In(directory) => applies::in_directory(catalog, directory),
            Self::Everywhere => applies::everywhere(catalog),
            Self::Latest => applies::latest(catalog),
        }
    }
}

/// What a report about `scope` shows, from `reader` and `layout`: the
/// entries that apply where its Tasks run. A Project that went missing shows
/// what applies everywhere.
fn shown(reader: &Reader, layout: &Layout, scope: ConnectorScope) -> Result<Shown, StoreError> {
    let in_project = |project| -> Result<Shown, StoreError> {
        Ok(reader.project(project)?.map_or(Shown::Everywhere, |found| {
            Shown::In(layout.project_directory(&found))
        }))
    };
    match scope {
        ConnectorScope::Defaults => Ok(Shown::Latest),
        ConnectorScope::Project { project } => in_project(project),
        ConnectorScope::Automation { automation } => {
            match reader
                .automation(automation)?
                .and_then(|found| found.definition().project())
            {
                Some(project) => in_project(project),
                None => Ok(Shown::Everywhere),
            }
        }
        ConnectorScope::Task { task } => match reader.task(task)? {
            Some(summary) => {
                if let Some(project) = summary.task.project()
                    && reader.project(project)?.is_none()
                {
                    return Ok(Shown::Everywhere);
                }
                Ok(Shown::In(layout.working_directory(&summary.task)))
            }
            None => Ok(Shown::Everywhere),
        },
    }
}

/// Whether `scope`'s Tasks can get the apps of the user's Codex account
/// (ADR 0096): those of the defaults, of a Project and of an Automation,
/// which may run on Codex (ADR 0200), and a Codex Task.
fn gets_codex_apps(reader: &Reader, scope: ConnectorScope) -> Result<bool, StoreError> {
    Ok(match scope {
        ConnectorScope::Defaults
        | ConnectorScope::Project { .. }
        | ConnectorScope::Automation { .. } => true,
        ConnectorScope::Task { task } => reader
            .task(task)?
            .is_some_and(|summary| summary.task.harness() == Harness::Codex),
    })
}

/// Whether `entry` is an app of the user's Codex account.
fn is_codex_app(entry: &CatalogEntry) -> bool {
    matches!(entry.transport, CatalogTransport::CodexApp { .. })
}

/// What a request about `scope` fails with when the daemon doesn't know
/// what it belongs to.
fn unknown(scope: ConnectorScope) -> Failure {
    match scope {
        ConnectorScope::Defaults => Failure::new(
            FailureKind::Internal,
            "The defaults for Connectors went missing.",
        ),
        ConnectorScope::Project { project } => unknown_project(project),
        ConnectorScope::Automation { automation } => unknown_automation(automation),
        ConnectorScope::Task { task } => unknown_task(task),
    }
}

/// Every Connector this Machine knows that applies where `scope`'s Tasks
/// run, and what `scope` says about them: a directory's own Connector shows
/// for a Task or a Project in that directory alone, and for the defaults
/// once, as last seen.
///
/// # Errors
///
/// `UnknownProject`, `UnknownAutomation` or `UnknownTask` for a scope the
/// daemon doesn't know, and `Internal` when the store can't be read.
pub(crate) async fn report(
    shared: &Shared,
    scope: ConnectorScope,
) -> Result<ConnectorsReport, Failure> {
    let layout = shared.layout.clone();
    let (catalog, layers, shown, codex_apps) = shared
        .store
        .read(move |reader| {
            Ok((
                reader.catalog()?,
                layers(reader, scope)?,
                shown(reader, &layout, scope)?,
                gets_codex_apps(reader, scope)?,
            ))
        })
        .await
        .map_err(|error| internal(&error))?;
    let layers = layers.ok_or_else(|| unknown(scope))?;
    let refs: Vec<&ConnectorChoices> = layers.iter().collect();
    let defaults = layers.last().cloned().unwrap_or_default();
    let mut connectors: Vec<_> = shown
        .pick(&catalog)
        .into_iter()
        .filter(|entry| codex_apps || !is_codex_app(entry))
        .map(|entry| (entry.name.clone(), info::info(entry, &refs, &defaults)))
        .chain(info::ensemblr(&shared.ensemblr, &refs, &defaults))
        .collect();
    connectors.sort_by(|(left, _), (right, _)| {
        (left.title().to_lowercase(), left).cmp(&(right.title().to_lowercase(), right))
    });
    let own = layers.first().cloned().unwrap_or_default();
    Ok(ConnectorsReport {
        connectors: connectors.into_iter().map(|(_, info)| info).collect(),
        named: own
            .named()
            .map(|(name, setting)| NamedConnectorSetting {
                name: name.as_str().to_owned(),
                setting,
            })
            .collect(),
        others: own.others(),
        ensemblr: (scope == ConnectorScope::Defaults)
            .then(|| shared.ensemblr.report(shared))
            .flatten(),
    })
}

/// What an Automation says about Connectors once `specs` are made to
/// choices that say nothing: what a create or an update of it carries.
///
/// # Errors
///
/// `InvalidRequest` for a name no Connector can have.
pub(crate) fn choices_of(specs: Vec<ConnectorChangeSpec>) -> Result<ConnectorChoices, Failure> {
    Ok(changed(ConnectorChoices::new(), true, &changes(specs)?))
}

/// The changes `specs` ask for.
///
/// # Errors
///
/// `InvalidRequest` for a name no Connector can have.
pub(crate) fn changes(specs: Vec<ConnectorChangeSpec>) -> Result<Vec<ConnectorChange>, Failure> {
    specs
        .into_iter()
        .map(|spec| {
            let connector =
                spec.connector
                    .map(ConnectorName::new)
                    .transpose()
                    .map_err(|invalid| {
                        Failure::new(FailureKind::InvalidRequest, invalid.to_string())
                    })?;
            Ok(ConnectorChange {
                connector,
                setting: spec.setting,
            })
        })
        .collect()
}

/// `current` with `changes` made, after forgetting it all with `replace`.
pub(crate) fn changed(
    current: ConnectorChoices,
    replace: bool,
    changes: &[ConnectorChange],
) -> ConnectorChoices {
    let start = if replace {
        ConnectorChoices::new()
    } else {
        current
    };
    changes.iter().fold(start, ConnectorChoices::changed)
}

/// Changes what `scope` says about Connectors: `specs` are the changes,
/// and `replace` drops what the scope said before. A Task's own change goes
/// through its actor in `registry`: a narrowing one stops its `claude` at
/// once, and a widening one waits for the turn at work. The rest applies from
/// the next `claude` a Task starts.
///
/// A change to a Project waits for a deletion of one, so that nothing lands
/// in a Project while its deletion is recorded.
///
/// # Errors
///
/// `InvalidRequest` for a name no Connector can have, `UnknownProject`,
/// `UnknownAutomation` or `UnknownTask` for a scope the daemon doesn't
/// know, and `Internal` when the store fails.
pub(crate) async fn set(
    registry: &Registry,
    scope: ConnectorScope,
    replace: bool,
    specs: Vec<ConnectorChangeSpec>,
) -> Result<(), Failure> {
    let changes = changes(specs)?;
    if let ConnectorScope::Task { task } = scope {
        let handle = registry.task(task).await?;
        return handle.set_connectors(replace, changes).reply().await;
    }
    let shared = &registry.shared;
    let _writing = shared.connectors.lock().await;
    let _projects = shared.project_deletions.read().await;
    let current = shared
        .store
        .read(move |reader| layers(reader, scope))
        .await
        .map_err(|error| internal(&error))?
        .ok_or_else(|| unknown(scope))?
        .into_iter()
        .next()
        .unwrap_or_default();
    let choices = changed(current.clone(), replace, &changes);
    if choices == current {
        return Ok(());
    }
    let written = match scope {
        ConnectorScope::Defaults => {
            let (key, value) = defaults_meta(&choices);
            shared
                .store
                .append_with_meta(Vec::new(), vec![(key, value)])
                .await
        }
        ConnectorScope::Project { project } => {
            shared
                .store
                .append(vec![Event::from(ProjectEvent::ConnectorsChanged {
                    project,
                    choices,
                })])
                .await
        }
        ConnectorScope::Automation { automation } => {
            shared
                .store
                .append(vec![Event::from(AutomationEvent::ConnectorsChanged {
                    automation,
                    choices,
                })])
                .await
        }
        ConnectorScope::Task { .. } => return Ok(()),
    };
    written.map_err(|error| internal(&error))?;
    shared.publish_connectors();
    Ok(())
}

/// Folds what a `claude` reported about its MCP servers into the catalog,
/// and tells the Task list's subscribers when that changed it. A store that
/// fails is logged: the next `claude` reports again.
pub(crate) async fn refresh(shared: &Shared, report: &[McpServerStatus], reporter: &Reporter) {
    crate::ensemblr::reported(shared, report);
    let _writing = shared.connectors.lock().await;
    let existing = match shared.store.read(Reader::catalog).await {
        Ok(existing) => existing,
        Err(error) => {
            tracing::warn!(%error, "couldn't read the catalog of Connectors");
            return;
        }
    };
    let seen = u64::try_from(shared.clock.now().timestamp_millis()).unwrap_or_default();
    let folded = fold::fold(&existing, report, reporter, seen);
    if folded.is_empty() {
        return;
    }
    if let Err(error) = shared
        .store
        .update_catalog(folded.save, folded.remove)
        .await
    {
        tracing::warn!(%error, "couldn't write the catalog of Connectors");
        return;
    }
    shared.publish_connectors();
}

/// What `task`'s `claude`, `codex` or `pi`, which runs in
/// `working_directory`, starts with for its Connectors. The error is a
/// message for the user.
pub(crate) async fn for_launch(
    shared: &Shared,
    task: &Task,
    working_directory: &Path,
) -> Result<Plan, String> {
    let level = task.access().level();
    let harness = task.harness();
    let task = task.clone();
    let (catalog, layers) = shared
        .store
        .read(move |reader| Ok((reader.catalog()?, task_layers(reader, &task)?)))
        .await
        .map_err(|error| format!("Couldn't read the Task's Connectors. ({error})"))?;
    let refs: Vec<&ConnectorChoices> = layers.iter().collect();
    Ok(Plan::new(
        &catalog,
        &refs,
        level,
        working_directory,
        harness,
    ))
}

/// What a `claude` at Full access in `working_directory` starts with for
/// its Connectors when only the defaults speak.
async fn for_defaults(shared: &Shared, working_directory: &Path) -> Result<Plan, StoreFailure> {
    let (catalog, defaults) = shared
        .store
        .read(|reader| Ok((reader.catalog()?, reader.connector_defaults()?)))
        .await?;
    Ok(Plan::new(
        &catalog,
        &[&ConnectorChoices::new(), &defaults],
        AccessLevel::FullAccess,
        working_directory,
        Harness::ClaudeCode,
    ))
}

/// What a plain new Chat's `claude` starts with for its Connectors: the
/// defaults alone, at Full access in the home directory, as [`for_launch`]
/// would plan it for a Chat that says nothing of its own and is in no
/// Project. A store that can't be read gives `None`: then no warm spare is
/// offered, and Claude Code's models aren't listed without one (ADR 0327).
pub(crate) async fn for_plain_chat(shared: &Shared) -> Option<Plan> {
    match for_defaults(shared, shared.layout.home()).await {
        Ok(plan) => Some(plan),
        Err(error) => {
            tracing::warn!(%error, "couldn't read the Connectors a new Chat starts with");
            None
        }
    }
}

#[cfg(test)]
mod tests;
