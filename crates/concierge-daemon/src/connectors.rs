//! Connectors on the daemon's side (ADR 0056): the catalog of every MCP
//! server a `claude` on this Machine reported, what the defaults, a
//! Project, an Automation or a Task say about each, and what a Task's
//! `claude` starts with because of it.
//!
//! The catalog and the defaults are this Machine's, kept beside the log;
//! what a Project, an Automation or a Task says is in the log and travels
//! with it. A change to the defaults, a Project or an Automation applies
//! from the next `claude` a Task starts; a change to a Task stops its
//! `claude`, as a Grant change does, and the next message starts it again.

mod fold;
mod hosting;
mod info;
mod notice;
mod plan;

use std::path::PathBuf;

use concierge_claude::McpServerStatus;
use concierge_core::{ConnectorChange, ConnectorChoices, ConnectorName, Task};
use concierge_protocol::{
    ConnectorChangeSpec, ConnectorScope, ConnectorsReport, Failure, FailureKind,
    NamedConnectorSetting,
};
use concierge_store::{AutomationEvent, Event, ProjectEvent, Reader, StoreError, defaults_meta};

pub(crate) use fold::Reporter;
pub(crate) use hosting::host;
pub(crate) use notice::{Failed, servers_failed};
pub(crate) use plan::Plan;

use crate::automation::unknown_automation;
use crate::projects::unknown_project;
use crate::registry::{Registry, Shared, internal, unknown_task};

/// What a Task's running `claude` was started with for its Connectors.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct Launched {
    /// What its reports about its MCP servers mean for the catalog.
    pub(crate) reporter: Reporter,
    /// The prefixes of the tools of its Ask first Connectors.
    pub(crate) ask_first: Vec<String>,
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
                working_directory,
                denied: plan.denied.clone(),
                overridden,
                known: true,
            },
            ask_first: plan.ask_prefixes(),
        }
    }

    /// Whether every call to `tool` asks the user first, whatever the
    /// Approval mode.
    pub(crate) fn asks_first(&self, tool: &str) -> bool {
        self.ask_first.iter().any(|prefix| tool.starts_with(prefix))
    }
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

/// Every Connector this Machine knows, and what `scope` says about them.
///
/// # Errors
///
/// `UnknownProject`, `UnknownAutomation` or `UnknownTask` for a scope the
/// daemon doesn't know, and `Internal` when the store can't be read.
pub(crate) async fn report(
    shared: &Shared,
    scope: ConnectorScope,
) -> Result<ConnectorsReport, Failure> {
    let (catalog, layers) = shared
        .store
        .read(move |reader| Ok((reader.catalog()?, layers(reader, scope)?)))
        .await
        .map_err(|error| internal(&error))?;
    let layers = layers.ok_or_else(|| unknown(scope))?;
    let refs: Vec<&ConnectorChoices> = layers.iter().collect();
    let defaults = layers.last().cloned().unwrap_or_default();
    let mut connectors: Vec<_> = catalog
        .iter()
        .map(|entry| (entry, info::info(entry, &refs, &defaults)))
        .collect();
    connectors.sort_by(|(left, _), (right, _)| {
        (left.name.title().to_lowercase(), &left.name)
            .cmp(&(right.name.title().to_lowercase(), &right.name))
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
    })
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

/// Changes what `scope` says about Connectors. A Task's own change goes
/// through its actor, which stops its `claude`; the rest applies from the
/// next `claude` a Task starts.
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
    // Nothing lands in a Project while its deletion is recorded.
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

/// What `task`'s `claude` starts with for its Connectors. The error is a
/// message for the user.
pub(crate) async fn for_launch(shared: &Shared, task: &Task) -> Result<Plan, String> {
    let level = task.access().level();
    let task = task.clone();
    let (catalog, layers) = shared
        .store
        .read(move |reader| Ok((reader.catalog()?, task_layers(reader, &task)?)))
        .await
        .map_err(|error| format!("Couldn't read the Task's Connectors: {error}"))?;
    let refs: Vec<&ConnectorChoices> = layers.iter().collect();
    Ok(Plan::new(&catalog, &refs, level))
}

/// What a plain new Chat's `claude` starts with for its Connectors: the
/// defaults alone, at Full access, as [`for_launch`] would plan it for a
/// Chat that says nothing of its own and is in no Project. A store that
/// can't be read gives `None`, and no warm spare is offered.
pub(crate) async fn for_plain_chat(shared: &Shared) -> Option<Plan> {
    let read = shared
        .store
        .read(|reader| Ok((reader.catalog()?, reader.connector_defaults()?)))
        .await;
    match read {
        Ok((catalog, defaults)) => Some(Plan::new(
            &catalog,
            &[&ConnectorChoices::new(), &defaults],
            concierge_core::AccessLevel::FullAccess,
        )),
        Err(error) => {
            tracing::warn!(%error, "couldn't read the Connectors a new Chat starts with");
            None
        }
    }
}

#[cfg(test)]
mod tests {
    use concierge_core::{ConnectorChange, ConnectorChoices, ConnectorName, ConnectorSetting};
    use concierge_protocol::{ConnectorChangeSpec, FailureKind};

    use super::{Launched, Plan, changed, changes};

    fn name(text: &str) -> ConnectorName {
        ConnectorName::new(text).unwrap()
    }

    #[test]
    fn a_name_no_connector_can_have_is_an_invalid_request() {
        let failure = changes(vec![ConnectorChangeSpec {
            connector: Some("  ".to_owned()),
            setting: Some(ConnectorSetting::Off),
        }])
        .unwrap_err();

        assert_eq!(failure.kind, FailureKind::InvalidRequest);
    }

    #[test]
    fn replacing_forgets_what_was_said_before_the_changes() {
        let current = ConnectorChoices::only([name("linear")]);
        let change = ConnectorChange {
            connector: Some(name("rea")),
            setting: Some(ConnectorSetting::AskFirst),
        };

        let kept = changed(current.clone(), false, std::slice::from_ref(&change));
        let replaced = changed(current, true, &[change]);

        assert_eq!(kept.others(), Some(ConnectorSetting::Off));
        assert_eq!(replaced.others(), None);
        assert_eq!(replaced.get(&name("linear")), None);
        assert_eq!(replaced.get(&name("rea")), Some(ConnectorSetting::AskFirst));
    }

    #[test]
    fn only_the_tools_of_an_ask_first_connector_ask_first() {
        let plan = Plan {
            ask_first: vec![name("plugin:hm:mailspring")],
            ..Plan::default()
        };
        let launched = Launched::new(&plan, "/work".into(), Vec::new());

        assert!(launched.asks_first("mcp__plugin_hm_mailspring__send_draft"));
        assert!(!launched.asks_first("mcp__plugin_hm_mailspring_two__send"));
        assert!(!launched.asks_first("Bash"));
    }
}
