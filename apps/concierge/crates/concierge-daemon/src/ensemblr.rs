//! The Ensemblr Connector's link to Ensemblr on this Machine (ADR 0112,
//! ADR 0124). Concierge reaches Ensemblr only over its control server's
//! loopback HTTP, found through the control file Ensemblr writes beside
//! its socket, never through Ensemblr's code.
//!
//! - [`file`] reads the control file and checks it, its version included:
//!   both apps ship together, so another version attaches nothing.
//!   [`watcher`] notices it change, and Ensemblr being installed. What the last read and `/health` found is the [`Link`]: a
//!   change publishes `ConnectorsChanged`, and a Task whose Harness
//!   started against another link is out of date.
//! - [`connect`] mints a starting Harness a token for its Task alone,
//!   released when the Harness stops ([`Attached`]), and [`attach`] gives
//!   it the `ensemblr` server ([`server`]). [`reads`] picks what the Task
//!   reads of its linked Projects (ADR 0187).
//! - [`inbox`] takes agents' messages to the Bridge Task the user picked,
//!   a meta key of this Machine's that never syncs.

mod client;
mod file;
mod inbox;
mod links;
mod reads;
mod server;
pub(crate) mod updates;
mod watcher;

pub(crate) use links::{infos as link_infos, list as list_projects, validate_scope};
pub(crate) use reads::{directories, readable};

use std::fmt;
use std::mem;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use concierge_core::{AccessLevel, ENSEMBLR_CONNECTOR, EnsemblrProject, Project, Task, TaskId};
use concierge_protocol::{ConnectorTool, EnsemblrBridge, EnsemblrState, Failure, FailureKind};
use ensemblr_bridge::ops::{APPROVE_SETTINGS, CONCIERGE_LEASE_MS, MINT, RELEASE, RENEW};
use ensemblr_bridge::{
    ApproveConciergeSettings, Approved, ControlFile, FileProblem, MintConciergeToken, Minted,
    ReleaseConciergeToken, Released, RenewConciergeToken, Renewed, is_token,
};
use ensemblr_harness::{McpServerConfig, McpServerStatus, SpawnSettings};
use serde_json::Value;
use tokio::sync::watch;
use tokio::task::JoinHandle;
use tokio::time::sleep;

use crate::connectors::Plan;
use crate::registry::{Registry, Shared, internal, unknown_task};
use crate::store::StoreHandle;

/// The meta key that holds the Bridge Task: this Machine's, never synced.
const TASK_META: &str = "ensemblr_task";

/// Last trusted root on this Machine; local metadata never syncs.
const ROOT_META: &str = "ensemblr_root";

/// The title a Task without one gives Ensemblr.
const UNTITLED: &str = "Untitled Task";

/// What a report calls the Connector while Ensemblr isn't running.
const NOT_RUNNING: &str = "Ensemblr isn't running";

/// What a report calls the Connector before Ensemblr was ever run here.
const NOT_INSTALLED: &str = "Ensemblr isn't installed";

/// This Concierge's version, which Ensemblr's must be.
const VERSION: &str = env!("CARGO_PKG_VERSION");

/// A Task token's 120-second lease is renewed this often.
const RENEW_EVERY: Duration = Duration::from_millis(CONCIERGE_LEASE_MS / 4);

/// A failed call retries soon enough to survive a transient outage without
/// polling a broken Ensemblr in a tight loop.
const RENEW_RETRY_EVERY: Duration = Duration::from_secs(2);

/// Ensemblr's control server: its port on the loopback and the Bridge
/// token. The token never shows in `Debug`.
#[derive(Clone, PartialEq, Eq)]
pub(crate) struct Endpoint {
    port: u16,
    token: String,
}

impl fmt::Debug for Endpoint {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("Endpoint")
            .field("port", &self.port)
            .field("token", &"…")
            .finish()
    }
}

impl Endpoint {
    /// The endpoint `file` names, if it names a port.
    fn of(file: &ControlFile) -> Option<Self> {
        Some(Self {
            port: file.port()?,
            token: file.token.clone(),
        })
    }

    /// Its `/mcp`, which a Task's Harness reaches.
    fn mcp_url(&self) -> String {
        format!("http://127.0.0.1:{}/mcp", self.port)
    }
}

/// Where Concierge looks for Ensemblr.
#[derive(Debug, Clone, Default)]
pub(crate) struct EnsemblrPlaces {
    /// The control file, or `None`: then nothing is read, attached or taken.
    pub(crate) file: Option<PathBuf>,
    /// Release Ensemblr's data directory: while neither it nor the control
    /// file is there, Ensemblr isn't installed. `None` counts as installed.
    pub(crate) data_dir: Option<PathBuf>,
    /// Release Ensemblr's root before a control file names one.
    pub(crate) default_root: Option<PathBuf>,
}

/// Where the Connector's link stands.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Link {
    pub(crate) state: EnsemblrState,
    /// The server, while it is [`EnsemblrState::Running`].
    endpoint: Option<Endpoint>,
    /// The root a trusted control file names, whatever Ensemblr's state:
    /// no Task writes it ([`Bridge::read_only_roots`]).
    root: Option<PathBuf>,
    /// Counts the changes of `endpoint`: a Harness started at another
    /// count has a dead token, or none it could have now.
    pub(crate) generation: u64,
}

/// The link, the Bridge Task and the tools Ensemblr's server last offered,
/// for every Task's actor and the Connectors' reports.
#[derive(Debug)]
pub(crate) struct Bridge {
    /// The control file, or `None` when the daemon was given none: then
    /// nothing is read, attached or taken.
    file: Option<PathBuf>,
    /// Release Ensemblr's data directory: while neither it nor the control
    /// file is there, Ensemblr isn't installed. `None` counts as installed.
    data_dir: Option<PathBuf>,
    /// Release Ensemblr's root before a control file names one.
    default_root: Option<PathBuf>,
    link: watch::Sender<Link>,
    task: watch::Sender<Option<TaskId>>,
    tools: Mutex<Vec<ConnectorTool>>,
    /// Serializes file reads and health checks, so an older slow check can
    /// never publish after a newer one.
    refresh: tokio::sync::Mutex<()>,
    /// How often an Attached token renews. Production uses
    /// [`RENEW_EVERY`]; tests shorten it.
    renew_every: Duration,
}

impl Default for Bridge {
    fn default() -> Self {
        Self::new(EnsemblrPlaces::default(), None, RENEW_EVERY)
    }
}

impl Bridge {
    /// The link through `places`, with `task` the Bridge Task.
    pub(crate) fn new(places: EnsemblrPlaces, task: Option<TaskId>, renew_every: Duration) -> Self {
        let EnsemblrPlaces {
            file,
            data_dir,
            default_root,
        } = places;
        let link = Link {
            state: EnsemblrState::NotRunning,
            endpoint: None,
            root: None,
            generation: 0,
        };
        Self {
            file,
            data_dir,
            default_root,
            link: watch::Sender::new(link),
            task: watch::Sender::new(task),
            tools: Mutex::default(),
            refresh: tokio::sync::Mutex::default(),
            renew_every,
        }
    }

    /// The link through `places`, with the Bridge Task `store` keeps. One
    /// the store can't say is none.
    pub(crate) fn load(
        places: EnsemblrPlaces,
        store: &StoreHandle,
        renew_every: Option<Duration>,
    ) -> Self {
        let task = places
            .file
            .as_ref()
            .and_then(|_| store.meta_now(TASK_META).ok().flatten())
            .and_then(|value| value.parse().ok());
        let root = store
            .meta_now(ROOT_META)
            .ok()
            .flatten()
            .filter(|value| !value.is_empty())
            .map(PathBuf::from);
        let bridge = Self::new(places, task, renew_every.unwrap_or(RENEW_EVERY));
        bridge.link.send_modify(|link| link.root = root);
        bridge
    }

    /// Follows the link's changes.
    pub(crate) fn subscribe(&self) -> watch::Receiver<Link> {
        self.link.subscribe()
    }

    /// The link now.
    pub(crate) fn link(&self) -> Link {
        self.link.borrow().clone()
    }

    /// Whether the daemon was given a control file and Ensemblr is
    /// installed, so the Connector is listed.
    pub(crate) fn is_configured(&self) -> bool {
        self.file.is_some() && self.link.borrow().state != EnsemblrState::NotInstalled
    }

    /// The directory of the control file, which no sandbox shows.
    pub(crate) fn private_directory(&self) -> Option<PathBuf> {
        self.file
            .as_deref()
            .and_then(Path::parent)
            .map(Path::to_owned)
    }

    /// What a report for the defaults says of it, or `None` without a
    /// control file.
    pub(crate) fn report(&self) -> Option<EnsemblrBridge> {
        self.file.as_ref().map(|_| EnsemblrBridge {
            state: self.link.borrow().state.clone(),
            task: *self.task.borrow(),
        })
    }

    /// Every installed root stays read only, including Release's default.
    pub(crate) fn read_only_roots(&self, link: &Link) -> Vec<PathBuf> {
        if self.file.is_none() || link.state == EnsemblrState::NotInstalled {
            return Vec::new();
        }
        let mut roots: Vec<_> = link
            .root
            .iter()
            .chain(self.default_root.iter())
            .cloned()
            .collect();
        roots.dedup();
        roots
    }

    /// The `/mcp` while Ensemblr runs.
    pub(crate) fn mcp_url(&self) -> Option<String> {
        self.link.borrow().endpoint.as_ref().map(Endpoint::mcp_url)
    }

    /// Why a Task gets no server now, in a report's words, or `None` while
    /// Ensemblr runs.
    pub(crate) fn problem(&self) -> Option<String> {
        match &self.link.borrow().state {
            EnsemblrState::Running => None,
            EnsemblrState::NotRunning => Some(NOT_RUNNING.to_owned()),
            EnsemblrState::NotInstalled => Some(NOT_INSTALLED.to_owned()),
            EnsemblrState::VersionMismatch {
                ensemblr,
                concierge,
            } => Some(format!(
                "Ensemblr {ensemblr} and Concierge {concierge} must match. Update both."
            )),
            EnsemblrState::NotAnswering { reason } | EnsemblrState::Untrusted { reason } => {
                Some(reason.clone())
            }
        }
    }

    /// The tools Ensemblr's server last offered a Task.
    pub(crate) fn tools(&self) -> Vec<ConnectorTool> {
        self.tools
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    /// Makes `state`, `endpoint` and `root` the link's. Returns whether
    /// that changed it.
    fn publish(
        &self,
        state: EnsemblrState,
        endpoint: Option<Endpoint>,
        root: Option<PathBuf>,
    ) -> bool {
        self.link.send_if_modified(|link| {
            if link.state == state && link.endpoint == endpoint && link.root == root {
                return false;
            }
            if link.endpoint != endpoint || link.root != root {
                link.generation += 1;
            }
            link.state = state;
            link.endpoint = endpoint;
            link.root = root;
            true
        })
    }
}

/// Reads the control file again and asks `/health`, publishes what changed
/// and returns the link. Without a control file it changes nothing.
pub(crate) async fn refresh(shared: &Shared) -> Link {
    let bridge = &shared.ensemblr;
    let _refresh = bridge.refresh.lock().await;
    let Some(path) = bridge.file.clone() else {
        return bridge.link();
    };
    let data_dir = bridge.data_dir.clone();
    let read = tokio::task::spawn_blocking(move || {
        let read = file::read(&path);
        let installed = data_dir.is_none_or(|dir| dir.is_dir());
        (read, installed)
    })
    .await
    .unwrap_or_else(|_| {
        let reason = "Couldn't reach Ensemblr. Make sure it's running, then check again.";
        (file::Read::Untrusted(reason.into()), true)
    });
    let (state, endpoint, root) = match read {
        (file::Read::Missing, false) if bridge.link().root.is_none() => {
            (EnsemblrState::NotInstalled, None, None)
        }
        (file::Read::Missing, _) => (EnsemblrState::NotRunning, None, bridge.link().root),
        (file::Read::Untrusted(reason), _) => (
            EnsemblrState::Untrusted { reason },
            None,
            bridge.link().root,
        ),
        (file::Read::Trusted(control), _) => {
            let root = PathBuf::from(&control.root);
            if bridge.link().root.as_ref() != Some(&root)
                && let Err(error) = shared
                    .store
                    .append_with_meta(
                        Vec::new(),
                        vec![(ROOT_META.to_owned(), control.root.clone())],
                    )
                    .await
            {
                tracing::error!(%error, "couldn't remember Ensemblr's root on this Machine");
            }
            let (state, endpoint) = reach(&control).await;
            (state, endpoint, Some(root))
        }
    };
    if bridge.publish(state, endpoint, root) {
        tracing::info!(state = ?bridge.link().state, "Ensemblr's link changed");
        shared.publish_connectors();
    }
    bridge.link()
}

/// What the trusted `control` file leads to: Ensemblr of Concierge's own
/// version that answers `/health`, and its endpoint.
async fn reach(control: &ControlFile) -> (EnsemblrState, Option<Endpoint>) {
    if control.app_version != VERSION {
        let state = EnsemblrState::VersionMismatch {
            ensemblr: control.app_version.clone(),
            concierge: VERSION.to_owned(),
        };
        return (state, None);
    }
    let Some(endpoint) = Endpoint::of(control) else {
        let reason = FileProblem::Url.to_string();
        return (EnsemblrState::Untrusted { reason }, None);
    };
    match client::health(&endpoint).await {
        Ok(()) => (EnsemblrState::Running, Some(endpoint)),
        Err(error) => {
            let reason = error.to_string();
            (EnsemblrState::NotAnswering { reason }, None)
        }
    }
}

/// Starts following Ensemblr: the control file's watch and the Bridge
/// Task's inbox, until `stopping`. `None` without a control file.
pub(crate) fn spawn(
    registry: &Arc<Registry>,
    stopping: &watch::Receiver<bool>,
) -> Option<JoinHandle<()>> {
    let file = registry.shared.ensemblr.file.clone()?;
    let shared = Arc::clone(&registry.shared);
    let data_dir = registry.shared.ensemblr.data_dir.clone();
    let watching = watcher::run(shared, file, data_dir, stopping.clone());
    let inbox = inbox::run(Arc::clone(registry), stopping.clone());
    let updates = updates::run(Arc::clone(registry), stopping.clone());
    Some(tokio::spawn(async move {
        tokio::join!(watching, inbox, updates);
    }))
}

/// Makes `task` the Bridge Task, or with `None` sets none.
///
/// # Errors
///
/// `UnknownTask` for a Task the daemon doesn't know, `Archived` for an
/// archived one, and `Internal` when the store fails.
pub(crate) async fn set_task(shared: &Shared, task: Option<TaskId>) -> Result<(), Failure> {
    if let Some(id) = task {
        let summary = shared
            .store
            .read(move |reader| reader.task(id))
            .await
            .map_err(|error| internal(&error))?
            .ok_or_else(|| unknown_task(id))?;
        if summary.archived {
            return Err(Failure::new(
                FailureKind::Archived,
                "This Task is archived. Unarchive it to have it take Ensemblr's messages.",
            ));
        }
    }
    remember(shared, task).await?;
    if task.is_some() {
        inbox::await_initial_poll(shared).await;
    }
    Ok(())
}

/// Stops `task` being the Bridge Task, if it is: it was archived or
/// deleted. A store that fails is logged.
pub(crate) async fn task_left(shared: &Shared, task: TaskId) {
    if *shared.ensemblr.task.borrow() != Some(task) {
        return;
    }
    if let Err(failure) = remember(shared, None).await {
        tracing::warn!(%task, %failure, "couldn't clear the Bridge Task");
    }
}

/// Writes `task` down as the Bridge Task and tells whoever follows it.
async fn remember(shared: &Shared, task: Option<TaskId>) -> Result<(), Failure> {
    let value = task.map(|task| task.to_string()).unwrap_or_default();
    shared
        .store
        .append_with_meta(Vec::new(), vec![(TASK_META.to_owned(), value)])
        .await
        .map_err(|error| internal(&error))?;
    if shared.ensemblr.task.send_if_modified(|current| {
        let changed = *current != task;
        *current = task;
        changed
    }) {
        shared.publish_connectors();
    }
    Ok(())
}

/// Keeps the tools a `claude` reported for Ensemblr's server, when `report`
/// has the server this daemon gave it.
pub(crate) fn reported(shared: &Shared, report: &[McpServerStatus]) {
    let Some(mcp_url) = shared.ensemblr.mcp_url() else {
        return;
    };
    let Some(server) = report.iter().find(|server| {
        server.name == ENSEMBLR_CONNECTOR
            && matches!(&server.config, McpServerConfig::Http { url } if *url == mcp_url)
    }) else {
        return;
    };
    let tools: Vec<ConnectorTool> = server
        .tools
        .iter()
        .map(|tool| ConnectorTool {
            name: tool.name.clone(),
            description: tool.description.clone(),
            read_only: tool.read_only,
            destructive: tool.destructive,
        })
        .collect();
    let changed = {
        let mut kept = shared
            .ensemblr
            .tools
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        let changed = *kept != tools;
        *kept = tools;
        changed
    };
    if changed {
        shared.publish_connectors();
    }
}

/// A Task token one Harness process holds. Dropping it, once that process
/// has stopped, releases it, in the background; a token from a link that
/// has gone since is forgotten, since its Ensemblr is too.
pub(crate) struct Attached {
    endpoint: Endpoint,
    token: String,
    generation: u64,
    link: watch::Receiver<Link>,
    invalidated: Arc<AtomicBool>,
    renewal: JoinHandle<()>,
}

impl fmt::Debug for Attached {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("Attached")
            .field("endpoint", &self.endpoint)
            .field("generation", &self.generation)
            .finish_non_exhaustive()
    }
}

impl Attached {
    /// Makes a one-use permit for the exact settings input the Harness
    /// asked to run. Only the actor calls this, immediately before Allow.
    pub(crate) async fn approve_settings(&self, input: &Value) -> Result<bool, client::CallError> {
        let args = ApproveConciergeSettings {
            token: self.token.clone(),
            input: input.clone(),
        };
        let Approved { approved } = client::invoke(
            &self.endpoint,
            APPROVE_SETTINGS,
            &args,
            client::CALL_TIMEOUT,
        )
        .await?;
        Ok(approved)
    }

    /// Whether Ensemblr explicitly rejected this token's renewal. A
    /// transient call failure never invalidates it: the renewal task keeps
    /// retrying.
    pub(crate) fn invalidated(&self) -> bool {
        self.invalidated.load(Ordering::Acquire)
    }
}

impl Drop for Attached {
    fn drop(&mut self) {
        self.renewal.abort();
        if self.link.borrow().generation != self.generation {
            return;
        }
        let Ok(runtime) = tokio::runtime::Handle::try_current() else {
            return;
        };
        let endpoint = self.endpoint.clone();
        let release = ReleaseConciergeToken {
            token: mem::take(&mut self.token),
        };
        runtime.spawn(async move {
            let released =
                client::invoke::<Released>(&endpoint, RELEASE, &release, client::CALL_TIMEOUT)
                    .await;
            if let Err(error) = released {
                tracing::info!(%error, "couldn't release a Task's token in Ensemblr");
            }
        });
    }
}

/// Ensemblr's root a launch keeps read only, from the `link` it read when
/// the Connector is on, else from the link as the watch last saw it, when
/// it is a directory: a root that isn't there holds no Workspace.
pub(crate) async fn read_only_root(shared: &Shared, link: Option<&Link>) -> Option<PathBuf> {
    read_only_roots(shared, link).await.into_iter().next()
}

/// Existing installed roots, for the sandbox and Claude Code's deny rules.
pub(crate) async fn read_only_roots(shared: &Shared, link: Option<&Link>) -> Vec<PathBuf> {
    let bridge = &shared.ensemblr;
    let roots = bridge.read_only_roots(link.unwrap_or(&bridge.link()));
    let mut existing = Vec::new();
    for root in roots {
        if tokio::fs::metadata(&root)
            .await
            .is_ok_and(|metadata| metadata.is_dir())
        {
            existing.push(root);
        }
    }
    existing
}

/// What a launch got of the Ensemblr Connector.
#[derive(Debug)]
pub(crate) struct Attachment {
    /// The link's count the launch saw: another one makes it out of date.
    pub(crate) generation: u64,
    /// The token of the server it got, when it got one.
    pub(crate) token: Option<Attached>,
    /// The linked Ensemblr Projects that token reaches, each naming its
    /// clone and its Workspaces' directory (ADR 0187).
    pub(crate) projects: Vec<ensemblr_bridge::ops::EnsemblrProject>,
}

/// The link a launch whose Connectors `plan` gives works from, read afresh,
/// or `None` when the Connector is off. A launch reads it once, so the
/// root it keeps read only and the server it attaches are one Ensemblr's.
pub(crate) async fn link_for(shared: &Shared, plan: &Plan) -> Option<Link> {
    let link = refresh(shared).await;
    plan.ensemblr.then_some(link)
}

/// What [`connect`] works from: the link from [`link_for`], and the
/// Ensemblr Projects the Task reaches, from [`scope`].
pub(crate) struct Attaching<'a> {
    pub(crate) link: Option<Link>,
    pub(crate) scope: &'a [&'a EnsemblrProject],
}

/// The Ensemblr Projects `task`, in `project`, reaches with the Connector
/// on: its Project's links first, then its own, each once.
/// None when `connector` is off.
///
/// # Errors
///
/// A message for the user when `project` isn't the Task's.
pub(crate) fn scope<'a>(
    task: &'a Task,
    project: Option<&'a Project>,
    connector: bool,
) -> Result<Vec<&'a EnsemblrProject>, String> {
    if !connector {
        return Ok(Vec::new());
    }
    task.ensemblr_projects(project)
        .map_err(|error| error.to_string())
}

/// Mints `task` a token for Ensemblr's server when the link has Ensemblr
/// answering and the Task reaches an Ensemblr Project: scoped to the Task
/// and those Projects, and renewed until it is dropped. `None` when the
/// Connector is off. A Task that links no Ensemblr Project, or none
/// Ensemblr knows, or whose Ensemblr isn't there or refuses, gets no
/// token and starts without the server. [`attach`] gives it to the
/// Harness.
pub(crate) async fn connect(
    shared: &Shared,
    task: &Task,
    attaching: Attaching<'_>,
) -> Option<Attachment> {
    let link = attaching.link?;
    let none = Attachment {
        generation: link.generation,
        token: None,
        projects: Vec::new(),
    };
    let Some(endpoint) = link.endpoint.clone() else {
        return Some(none);
    };
    if attaching.scope.is_empty() {
        return Some(none);
    }
    let (Minted { token, projects }, resolved) = match mint(
        shared,
        task,
        attaching.scope,
        &endpoint,
    )
    .await
    {
        Ok(answer) => answer,
        Err(error) => {
            tracing::warn!(task = %task.id(), %error, "Ensemblr gave no token; the Task starts without its server");
            return Some(none);
        }
    };
    let projects = projects
        .into_iter()
        .filter(|minted| resolved.contains(&minted.project_id))
        .collect();
    let invalidated = Arc::new(AtomicBool::new(false));
    let renewal = tokio::spawn(renew(
        endpoint.clone(),
        token.clone(),
        shared.ensemblr.renew_every,
        Arc::clone(&invalidated),
    ));
    Some(Attachment {
        generation: link.generation,
        token: Some(Attached {
            endpoint,
            token,
            generation: link.generation,
            link: shared.ensemblr.subscribe(),
            invalidated,
            renewal,
        }),
        projects,
    })
}

/// Gives the Harness `settings` start for `task` the server of
/// `attachment`'s token, when it has one: its entry and its variables,
/// and below Full access the port let through the sandbox.
pub(crate) fn attach(
    attachment: &Attachment,
    task: &Task,
    plan: &mut Plan,
    settings: &mut SpawnSettings,
) {
    let Some(attached) = &attachment.token else {
        return;
    };
    let endpoint = &attached.endpoint;
    if task.access().level() != AccessLevel::FullAccess && !plan.ports.contains(&endpoint.port) {
        plan.ports.push(endpoint.port);
    }
    let (config, environment) = server::entry(task.harness(), &endpoint.mcp_url(), &attached.token);
    settings.mcp_configs.push(config);
    settings.environment.extend(environment);
}

/// Keeps a Task token's 120-second lease alive until its Harness stops.
/// Transport and server failures retry; an explicit unknown token marks the
/// attachment unusable so its actor starts a fresh Harness before another
/// turn.
async fn renew(endpoint: Endpoint, token: String, every: Duration, invalidated: Arc<AtomicBool>) {
    let every = every.max(Duration::from_millis(1));
    let mut next = every;
    loop {
        sleep(next).await;
        let args = RenewConciergeToken {
            token: token.clone(),
        };
        match client::invoke::<Renewed>(&endpoint, RENEW, &args, client::CALL_TIMEOUT).await {
            Ok(Renewed { renewed: true }) => next = every,
            Ok(Renewed { renewed: false }) => {
                invalidated.store(true, Ordering::Release);
                return;
            }
            Err(error) if error.denies_permission() => {
                invalidated.store(true, Ordering::Release);
                return;
            }
            Err(error) => {
                tracing::info!(%error, "couldn't renew a Task's token in Ensemblr; retrying");
                next = every.min(RENEW_RETRY_EVERY);
            }
        }
    }
}

/// A token for `task`, reaching the Ensemblr Projects of `scope` that
/// Ensemblr knows, from the server at `endpoint`, and those Projects.
/// Returns the mint and resolved ids, rejecting invalid tokens or failed calls.
/// Ensemblr refuses when it knows none of them.
async fn mint(
    shared: &Shared,
    task: &Task,
    scope: &[&EnsemblrProject],
    endpoint: &Endpoint,
) -> Result<(Minted, Vec<String>), String> {
    let id = task.id();
    let title = shared
        .store
        .read(move |reader| Ok(reader.task(id)?.and_then(|summary| summary.title)))
        .await
        .map_err(|error| error.to_string())?;
    let title = title.as_ref().map_or(UNTITLED, |title| title.as_str());
    let listed = if scope.iter().any(|project| project.origin().is_some()) {
        client::invoke::<ensemblr_bridge::ops::Projects>(
            endpoint,
            ensemblr_bridge::ops::LIST_PROJECTS,
            &ensemblr_bridge::ops::ListConciergeProjects {},
            client::CALL_TIMEOUT,
        )
        .await
        .map_or_else(|error| {
            tracing::info!(%error, "couldn't resolve linked Ensemblr Projects; using stored ids");
            Vec::new()
        }, |answer| answer.projects)
    } else {
        Vec::new()
    };
    let scope: Vec<String> = scope
        .iter()
        .map(|link| {
            listed
                .iter()
                .find(|known| known.project_id == link.id())
                .or_else(|| {
                    listed.iter().find(|known| {
                        link.origin().is_some() && known.origin.as_deref() == link.origin()
                    })
                })
                .map_or_else(|| link.id().to_owned(), |known| known.project_id.clone())
        })
        .fold(Vec::new(), |kept, id| {
            if kept.contains(&id) {
                kept
            } else {
                kept.into_iter().chain(std::iter::once(id)).collect()
            }
        });
    let args = MintConciergeToken::new(id.to_string(), title, scope.clone());
    let minted: Minted = client::invoke(endpoint, MINT, &args, client::CALL_TIMEOUT)
        .await
        .map_err(|error| error.to_string())?;
    if is_token(&minted.token) {
        Ok((minted, scope))
    } else {
        Err("its token isn't 32 lowercase hex digits".to_owned())
    }
}
