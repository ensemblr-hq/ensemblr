//! What a Task's `claude` starts with: where it runs, which Folders it gets,
//! what it's told about Concierge, the Task and its Scratch, which
//! Connectors it gets and the sandbox it runs in: below Full access, and at
//! Full access when it only reads a Folder (ADR 0004, ADR 0006, ADR 0014,
//! ADR 0036, ADR 0056, ADR 0093).

use std::path::{Path, PathBuf};
use std::sync::Arc;

use concierge_computer_use::SERVER_NAME;
use concierge_core::{AccessLevel, ConnectorName, Folder, Harness, Project, Task};
use concierge_protocol::{AgentSettings, ModelOption, MuseContributorMode};
use concierge_store::Reader;
use ensemblr_harness::{ContributorMode, SpawnSettings};
use ensemblr_sandbox::{HostedPrograms, Unavailable};
use serde_json::{Map, Value};

use crate::agents::Launched as AgentsLaunched;
use crate::computer_use::launch::{self as computer_use, Attachment, Registration};
use crate::connectors::{self, Launched, Plan};
use crate::ensemblr::{Attached, Attachment as EnsemblrAttachment};
use crate::registry::Shared;
use crate::remembered::model::fit_level;
use crate::sync::files::{self, FolderMap};
use crate::task::prompt::{self, EnsemblrRoot, RunOrigin, Surroundings};
use crate::task::sandbox::{self, Sandboxed};

pub(crate) use self::settings::Given;
use self::settings::{Places, given, read_only_here, settings, working_directory};

/// Who a Harness is started for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Seat {
    /// The Task itself.
    Task,
    /// An agent the Task's agent started (ADR 0325), which gets at most what
    /// the Task has: no tools to start agents, none of its Harness's own
    /// Subagents, no Computer use and no Ensemblr server.
    Agent {
        /// The folder its Harness keeps its state in, no other's.
        state: PathBuf,
    },
}

impl Seat {
    /// The folder a Harness in this seat keeps its state in: its own, or
    /// `of_task`, the Task's.
    fn state_or(&self, of_task: PathBuf) -> PathBuf {
        match self {
            Self::Task => of_task,
            Self::Agent { state } => state.clone(),
        }
    }

    /// What of `plan`, the Task's, a Harness in this seat gets.
    fn holding(&self, plan: Plan) -> Plan {
        let own = *self == Self::Task;
        Plan {
            ensemblr: plan.ensemblr && own,
            agents: plan.agents && own,
            ..plan
        }
    }
}

/// `settings` as `task`'s Harness in `seat` starts with them under `agents`:
/// with its own Subagents or without, and an agent's Codex with a state
/// folder at every Access level, so that no two share one.
fn seated(
    settings: SpawnSettings,
    task: &Task,
    seat: &Seat,
    agents: AgentSettings,
) -> SpawnSettings {
    let state_directory = match seat {
        Seat::Agent { state } if task.harness() == Harness::Codex => Some(state.clone()),
        Seat::Agent { .. } | Seat::Task => settings.state_directory.clone(),
    };
    SpawnSettings {
        native_subagents: keeps_subagents(task.harness(), seat, agents),
        state_directory,
        ..settings
    }
}

/// What a Task's `claude` starts with.
#[derive(Debug)]
pub(crate) struct Launch {
    pub(crate) settings: SpawnSettings,
    /// The memory snapshot its first ordinary message carries; `None` when
    /// Ensemblr didn't answer.
    pub(crate) shared_memory: Option<String>,
    /// The sandbox it runs in below Full access, or at Full access with a
    /// Folder it only reads, with the Programs on this computer the daemon
    /// runs for it. It has to live as long as the `claude` in it.
    pub(crate) sandbox: Option<Sandboxed>,
    /// The token of its Computer use server, while the Task holds the
    /// Grant. It has to live as long as the `claude` it was given to.
    pub(crate) computer_use: Option<Registration>,
    /// What the Task's history should say once `claude` has started.
    pub(crate) notices: Vec<String>,
    /// What it starts with for its Connectors.
    pub(crate) connectors: Launched,
    /// The Folders it starts with, as this Machine has them (ADR 0297).
    pub(crate) folders: Vec<Given>,
    /// The token of its Ensemblr server, while the Ensemblr Connector is on
    /// and Ensemblr runs (ADR 0124). It has to live as long as the process
    /// it was given to: dropping it releases it.
    pub(crate) ensemblr: Option<Box<Attached>>,
    /// What it can start agents with (ADR 0325), for as long as the process
    /// it was given to lives.
    pub(crate) agents: AgentsLaunched,
}

/// Reads what the Task needs from the store, makes its Scratch and its
/// Project's directory if they aren't there, prepares its sandbox when it
/// runs in one, and returns what the `claude` in `seat` starts with. The
/// error is a message for the user.
///
/// Ensemblr's link is read once, before anything it changes: while Ensemblr is
/// installed its root is read only (ADR 0093), so the sandbox and the prompt
/// need it, and with the Bridge its server comes from the same link. The local
/// refusals that don't depend on what Ensemblr reads come before its token is
/// minted, so a refused launch mints none. Only Codex reads `codex_apps`, and
/// only a Codex Task's plan has any (ADR 0096).
///
/// An agent's `task` is the Task as the agent runs it: on its own Harness,
/// session and model, without Computer use.
pub(crate) async fn launch(
    shared: &Arc<Shared>,
    task: &Task,
    seat: &Seat,
) -> Result<Launch, String> {
    let project = read_project(shared, task).await?;
    let folders = read_folders(shared, task).await?;
    let run = run_origin(shared, task).await;
    let scratch = shared
        .layout
        .prepare_scratch(task.id())
        .await
        .map_err(|error| format!("Couldn't make the Task's Scratch. ({error})"))?;
    let (project_directory, memory) = prepare_project_places(shared, project.as_ref()).await?;
    let skills = crate::skills::prepared(shared).await;
    let codex_state = seat.state_or(shared.layout.codex_state(task.id()));
    let muse_state = seat.state_or(shared.layout.muse_state(task.id()));
    let places = Places {
        home: shared.layout.home(),
        scratch: &scratch,
        project: project_directory.as_deref(),
        codex_state: Some(&codex_state),
        muse_state: Some(&muse_state),
        skills: skills.as_deref(),
    };
    let index = memory_index(task, memory.as_deref()).await;
    let plan = connectors::for_launch(shared, task, working_directory(task, &places)?).await?;
    let mut plan = seat.holding(plan);
    let agents = agents_for(shared, seat, &plan);
    let link = crate::ensemblr::link_for(shared, &plan).await;
    let ensemblr_roots = crate::ensemblr::read_only_roots(shared, link.as_ref()).await;
    let remembered = memory_snapshot(shared).await;
    let linked = crate::ensemblr::scope(task, project.as_ref(), plan.ensemblr)?;
    let own_read_only = read_only_here(task, project.as_ref(), &folders)?;
    let given = given(task, project.as_ref(), &folders);
    let level = task.access().level();
    runs_sandboxed(
        level,
        &own_read_only,
        shared.sandboxing.sandbox.as_ref().err(),
    )?;
    let attaching = crate::ensemblr::Attaching {
        link,
        scope: &linked,
    };
    let (ensemblr, reads) = connect_ensemblr(shared, task, attaching).await?;
    let (reached, unreached) = ensemblr_names(ensemblr.as_ref());
    let surroundings = Surroundings {
        terminal_client: shared.terminal_client.as_deref(),
        run: run.as_ref(),
        memory: told_memory(memory.as_deref(), index.as_deref()),
        read_only: &[],
        ensemblr_root: ensemblr_roots.first().map(|path| EnsemblrRoot {
            path,
            reads: &reads,
        }),
        ensemblr_reached: &reached,
        ensemblr_unreached: unreached,
        agents: told_of_agents(seat, &agents),
    };
    let mut settings = settings(task, project.as_ref(), &places, surroundings, &folders)?;
    let mandatory_read_only: Vec<PathBuf> = ensemblr_roots
        .into_iter()
        .chain(crate::ensemblr::directories(&reads))
        .collect();
    settings
        .additional_directories
        .extend(crate::ensemblr::directories(&reads));
    let settings = fitted(settings, task, &shared.offered_by(task.harness()).models());
    check_folders(&settings, level, &scratch).await?;
    let read_only = own_read_only
        .into_iter()
        .chain(mandatory_read_only.iter().cloned())
        .collect::<Vec<_>>();
    let sandboxed = runs_sandboxed(level, &read_only, shared.sandboxing.sandbox.as_ref().err())?;
    let mut settings = SpawnSettings {
        codex_apps: plan.codex_apps.clone(),
        ..seated(settings, task, seat, agents.settings)
    };
    attach_servers(&agents, ensemblr.as_ref(), task, &mut plan, &mut settings);
    prepare_harness(shared, task, &mut settings, sandboxed).await?;
    if !sandboxed {
        let launch = unsandboxed(shared, task, settings, &plan, memory.as_deref());
        return with_servers(launch, ensemblr, agents, given, remembered);
    }
    let reachable = ensemblr_sandbox::Places {
        mandatory_read_only,
        ..reachable(
            shared,
            task,
            &settings,
            scratch,
            project_directory,
            memory,
            read_only,
        )
    };
    let launch = if level == AccessLevel::FullAccess {
        guarded(shared, task, settings, plan, reachable).await
    } else {
        contained(shared, task, settings, plan, reachable).await
    };
    with_servers(launch, ensemblr, agents, given, remembered)
}

/// Gives the Harness that `settings` start for `task` the daemon's own
/// servers, each with its token and the port `plan` lets through: the tools
/// that start agents when `agents` has any, and Ensemblr's when `ensemblr`
/// does.
fn attach_servers(
    agents: &AgentsLaunched,
    ensemblr: Option<&EnsemblrAttachment>,
    task: &Task,
    plan: &mut Plan,
    settings: &mut SpawnSettings,
) {
    if let Some(registration) = &agents.registration {
        registration.attach(task, plan, settings);
    }
    if let Some(attachment) = ensemblr {
        crate::ensemblr::attach(attachment, task, plan, settings);
    }
}

/// What the Harness in `seat` starts agents with: the settings now, and a
/// token when `plan` gives it the tools (ADR 0325).
fn agents_for(shared: &Shared, seat: &Seat, plan: &Plan) -> AgentsLaunched {
    AgentsLaunched {
        settings: shared.agents.settings(),
        registration: (*seat == Seat::Task && plan.agents)
            .then(|| shared.agents.register())
            .flatten()
            .map(Arc::new),
    }
}

/// What a Harness in `seat` that can start agents with `agents` is told about
/// that.
const fn told_of_agents(seat: &Seat, agents: &AgentsLaunched) -> prompt::Agents {
    match seat {
        Seat::Agent { .. } => prompt::Agents::Started,
        Seat::Task if agents.registration.is_some() => prompt::Agents::Starts(agents.settings),
        Seat::Task => prompt::Agents::None,
    }
}

/// Whether `harness` in `seat` keeps its own Subagents under `settings`. An
/// agent never does, so that everything that runs has a row in the Task.
fn keeps_subagents(harness: Harness, seat: &Seat, settings: AgentSettings) -> bool {
    *seat == Seat::Task && settings.native.of(harness).unwrap_or(true)
}

/// Mints `task` its token for Ensemblr's server when the Connector is on,
/// and finds the linked Projects' clones and Workspaces it reads and never
/// writes: none at Sandboxed, which reaches no Folder (ADR 0187). The
/// error is a message for the user.
async fn connect_ensemblr(
    shared: &Shared,
    task: &Task,
    attaching: crate::ensemblr::Attaching<'_>,
) -> Result<
    (
        Option<EnsemblrAttachment>,
        Vec<ensemblr_bridge::ops::EnsemblrProject>,
    ),
    String,
> {
    let ensemblr = crate::ensemblr::connect(shared, task, attaching).await;
    let reads = match &ensemblr {
        Some(attachment) if task.access().level().reaches_folders() => {
            crate::ensemblr::readable(&attachment.projects, shared.layout.home()).await?
        }
        _ => Vec::new(),
    };
    Ok((ensemblr, reads))
}

/// The names of the linked Ensemblr Projects `attachment`'s token reaches,
/// and of those no token reaches.
fn ensemblr_names(attachment: Option<&EnsemblrAttachment>) -> (Vec<String>, &[String]) {
    attachment.map_or((Vec::new(), &[]), |attachment| {
        let reached = attachment
            .projects
            .iter()
            .map(|project| project.name.clone())
            .collect();
        (reached, attachment.unreached.as_slice())
    })
}

/// What a launch's first ordinary message says of Ensemblr's Shared memory,
/// or `None` when Ensemblr didn't answer.
async fn memory_snapshot(shared: &Shared) -> Option<String> {
    let memories = crate::ensemblr::shared_memories(shared).await?;
    let block = prompt::shared_block(&memories);
    Some(ensemblr_base::memory::current(block.as_deref()))
}

/// `launch` holding the `folders` it starts with, what it starts `agents`
/// with, and what it got of the Ensemblr Connector, when it was on.
fn with_servers(
    launch: Result<Launch, String>,
    attachment: Option<EnsemblrAttachment>,
    agents: AgentsLaunched,
    folders: Result<Vec<Given>, String>,
    shared_memory: Option<String>,
) -> Result<Launch, String> {
    let mut launch = launch?;
    if agents.registration.is_some() {
        launch.connectors = launch.connectors.with_agents();
    }
    launch.agents = agents;
    launch.folders = folders?;
    launch.shared_memory = shared_memory;
    if let Some(attachment) = attachment {
        launch.connectors.ensemblr = Some(attachment.generation);
        launch.connectors.ensemblr_retry = attachment.retry;
        launch.ensemblr = attachment.token.map(Box::new);
    }
    Ok(launch)
}

/// What `task` below Full access starts with: the `claude` that
/// `settings` describe, in the sandbox of its level that shows what
/// `reachable` holds, with its Programs on this computer run on the host
/// as `plan` gives them. The error is a message for the user.
///
/// Where `plan` overrides a Connector's definition, the launch carries a
/// probe, so that the catalog learns the Connector's own definition afresh
/// in the background once this `claude` has started it: what `claude` itself
/// reports is Concierge's.
async fn contained(
    shared: &Shared,
    task: &Task,
    mut settings: SpawnSettings,
    plan: Plan,
    mut reachable: ensemblr_sandbox::Places,
) -> Result<Launch, String> {
    let probed = probed(shared, &settings, &reachable.scratch);
    reachable.earlier = other_projects(shared, task).await?;
    let Hosting {
        plan,
        programs,
        names: hosted,
        servers,
    } = host_programs(shared, plan, &settings, task.access().level()).await;
    let prepared = sandbox::enter(
        shared,
        task.access().level(),
        task.access().working_on(task.harness()).grants(),
        reachable,
        &plan,
        servers.as_ref(),
        &mut settings,
    )
    .await?;
    let mut connectors = Launched::new(&plan, settings.working_directory.clone(), hosted);
    if !connectors.reporter.overridden.is_empty() {
        connectors.probe = Some(probed);
    }
    Ok(Launch {
        shared_memory: None,
        settings,
        sandbox: Some(Sandboxed { prepared, programs }),
        computer_use: None,
        notices: Vec::new(),
        connectors,
        ensemblr: None,
        folders: Vec::new(),
        agents: AgentsLaunched::default(),
    })
}

/// Puts on disk what the Task's Harness needs before it starts: Pi's extension
/// and session directory, Codex's state folder, or Muse Code's data folder and
/// Contributor mode.
async fn prepare_harness(
    shared: &Shared,
    task: &Task,
    settings: &mut SpawnSettings,
    sandboxed: bool,
) -> Result<(), String> {
    match task.harness() {
        Harness::Pi => prepare_pi(shared, task, sandboxed).await,
        Harness::Muse => prepare_muse(shared, settings).await,
        Harness::Codex => prepare_state(shared, Harness::Codex, settings).await,
        Harness::ClaudeCode => Ok(()),
    }
}

/// Makes the state folder the `settings` of a Harness on `harness` name, if
/// they name one: Bubblewrap shows only what exists. The error is a message
/// for the user.
async fn prepare_state(
    shared: &Shared,
    harness: Harness,
    settings: &SpawnSettings,
) -> Result<(), String> {
    let Some(directory) = settings.state_directory.clone() else {
        return Ok(());
    };
    shared
        .layout
        .prepare_state(directory)
        .await
        .map(drop)
        .map_err(|error| format!("Couldn't make the directory for {harness}'s data. ({error})"))
}

/// Makes the Muse Code Task's data folder, which every level needs, and
/// settles its Contributor mode as the defaults have it now.
async fn prepare_muse(shared: &Shared, settings: &mut SpawnSettings) -> Result<(), String> {
    prepare_state(shared, Harness::Muse, settings).await?;
    let mode = crate::remembered::muse_contributor_mode(&shared.store)
        .await
        .map_err(|failure| format!("Couldn't read the Contributor mode setting. ({failure})"))?;
    settings.contributor_mode = match mode {
        MuseContributorMode::AsInMuse => ContributorMode::AsInMuse,
        MuseContributorMode::Off => ContributorMode::Off,
    };
    Ok(())
}

/// Writes Concierge's Pi extension afresh if it changed, right before each
/// Pi starts, since it is the Task's approval gate, and when it is
/// `sandboxed` makes the Task's session directory, which a sandbox shows
/// only once it is there (ADR 0089).
async fn prepare_pi(shared: &Shared, task: &Task, sandboxed: bool) -> Result<(), String> {
    shared
        .layout
        .prepare_pi_extension()
        .await
        .map_err(|error| format!("Couldn't write Concierge's Pi extension. ({error})"))?;
    if sandboxed {
        let directory = ensemblr_pi::session_directory(&files::pi_home(shared), task.session());
        crate::layout::refuse_link(&directory)
            .map_err(|error| format!("Couldn't make the directory for Pi's session. ({error})"))?;
        tokio::fs::create_dir_all(&directory)
            .await
            .map_err(|error| format!("Couldn't make the directory for Pi's session. ({error})"))?;
    }
    Ok(())
}

/// Where the catalog probe goes for the `claude` that `settings` describe:
/// a Scratch holds nothing of the user's configuration, so what loads in
/// `scratch` is what loads in the home directory.
fn probed(shared: &Shared, settings: &SpawnSettings, scratch: &Path) -> PathBuf {
    if settings.working_directory == scratch {
        shared.layout.home().to_owned()
    } else {
        settings.working_directory.clone()
    }
}

/// The Programs on this computer the daemon runs on the host for one
/// sandboxed `claude`.
struct Hosting {
    /// The plan, with their port forwarded.
    plan: Plan,
    /// The running programs, which live as long as that `claude`.
    programs: Option<HostedPrograms>,
    /// Their Connectors' names.
    names: Vec<ConnectorName>,
    /// The MCP servers that take their place in that `claude`, for its
    /// `--mcp-config`. It holds their tokens, so it goes in a private file
    /// in the sandbox's session directory, never on the command line.
    servers: Option<Value>,
}

/// Runs the Programs on this computer `plan` gives the `claude` that
/// `settings` describe, in a sandbox at `level`, on the host, and forwards
/// their port. A daemon that can't run them, or has no sandbox, leaves them
/// to start inside the sandbox.
async fn host_programs(
    shared: &Shared,
    mut plan: Plan,
    settings: &SpawnSettings,
    level: AccessLevel,
) -> Hosting {
    let none = |plan| Hosting {
        plan,
        programs: None,
        names: Vec::new(),
        servers: None,
    };
    let Ok(sandbox) = &shared.sandboxing.sandbox else {
        return none(plan);
    };
    let Some((programs, names)) =
        connectors::host(shared, &plan, &settings.working_directory).await
    else {
        return none(plan);
    };
    plan.ports.push(programs.port());
    Hosting {
        plan,
        servers: Some(programs.mcp_config(sandbox, level)),
        programs: Some(programs),
        names,
    }
}

/// `task`'s Project, or `None` when it is in none. The error is a message
/// for the user.
async fn read_project(shared: &Shared, task: &Task) -> Result<Option<Project>, String> {
    let Some(id) = task.project() else {
        return Ok(None);
    };
    let project = shared
        .store
        .read(move |reader| reader.project(id))
        .await
        .map_err(|error| format!("Couldn't read the Task's Project. ({error})"))?
        .ok_or_else(|| {
            format!("This Task belongs to Project {id}, which this Machine doesn't know.")
        })?;
    Ok(Some(project))
}

/// Every Folder `task` has now, its Project's too, and those of them a Harness
/// started for it now would be given. The error is a message for the user.
pub(crate) async fn given_now(
    shared: &Shared,
    task: &Task,
) -> Result<(Vec<Folder>, Vec<Given>), String> {
    let project = read_project(shared, task).await?;
    let folders = read_folders(shared, task).await?;
    let attached = task
        .folders(project.as_ref())
        .map_err(|error| error.to_string())?
        .into_iter()
        .cloned()
        .collect();
    Ok((attached, given(task, project.as_ref(), &folders)?))
}

/// Where this Machine has the Folders `task` reaches, its Project's and its
/// own (ADR 0076). The error is a message for the user.
async fn read_folders(shared: &Shared, task: &Task) -> Result<FolderMap, String> {
    let machine = shared.store.machine();
    let task = task.clone();
    shared
        .store
        .read(move |reader| FolderMap::of_task(reader, machine, &task))
        .await
        .map_err(|error| format!("Couldn't read where the Task's Folders are. ({error})"))
}

/// Fails when a Folder `settings` attach isn't there, or, at a `level`
/// below Full access, is a link now or leads through one. A Folder is kept
/// at its path without links, so such a one was swapped after it was
/// attached, and a sandbox would open wherever it leads. `scratch`, which is
/// attached beside the Folders, is Concierge's own, so the error names what
/// happened to it instead. The error is a message for the user.
async fn check_folders(
    settings: &SpawnSettings,
    level: AccessLevel,
    scratch: &Path,
) -> Result<(), String> {
    for folder in &settings.additional_directories {
        let present = tokio::fs::metadata(folder)
            .await
            .is_ok_and(|metadata| metadata.is_dir());
        if !present {
            return Err(format!(
                "The Folder {} isn't there any more. Put it back, or detach it, then send the \
                 message again.",
                folder.display()
            ));
        }
        let moved = level != AccessLevel::FullAccess
            && tokio::fs::canonicalize(folder)
                .await
                .is_ok_and(|real| real != *folder);
        if moved && folder == scratch {
            return Err(format!(
                "{} is in Concierge's data folder, and it is a link now or is inside one. Move \
                 the folder back in place of the link, then send the message again.",
                folder.display()
            ));
        }
        if moved {
            return Err(format!(
                "The Folder {} is a link now, or is inside one. Detach it and attach it again, \
                 then send the message again.",
                folder.display()
            ));
        }
    }
    Ok(())
}

/// What `task` at Full access starts with: `settings` with what `plan`
/// leaves out or asks first about, no sandbox, and its Computer use server
/// while it holds the Grant. Computer use needs Full access, so only an
/// unsandboxed `claude` gets the server (ADR 0022).
fn unsandboxed(
    shared: &Shared,
    task: &Task,
    settings: SpawnSettings,
    plan: &Plan,
    memory: Option<&Path>,
) -> Result<Launch, String> {
    let mut settings = with_connectors(settings, plan, memory);
    let ComputerUse {
        registration: computer_use,
        notices,
        overridden,
    } = attach_computer_use(shared, task, &mut settings)?;
    let connectors = Launched::new(plan, settings.working_directory.clone(), overridden);
    Ok(Launch {
        shared_memory: None,
        settings,
        sandbox: None,
        computer_use,
        notices,
        connectors,
        ensemblr: None,
        folders: Vec::new(),
        agents: AgentsLaunched::default(),
    })
}

/// What `task` at Full access with a Folder it only reads starts with:
/// what [`unsandboxed`] gives it, in a sandbox that lets everything
/// through but the Folders `places` names read only, so a shell can't
/// write them either (ADR 0093). What `plan` leaves out and the Project's
/// Memory go in the sandbox's settings file, under its rules, rather than
/// inline. Its allowed Programs on this computer run on the host, as below
/// Full access: the sandbox would keep Apple Events from them (ADR 0185).
/// The error is a message for the user.
///
/// The launch carries a probe only when a Program is hosted, for the reason
/// [`contained`] gives; Concierge's Computer use server needs none.
async fn guarded(
    shared: &Shared,
    task: &Task,
    mut settings: SpawnSettings,
    plan: Plan,
    places: ensemblr_sandbox::Places,
) -> Result<Launch, String> {
    let ComputerUse {
        registration: computer_use,
        notices,
        overridden,
    } = attach_computer_use(shared, task, &mut settings)?;
    let probed = probed(shared, &settings, &places.scratch);
    let Hosting {
        plan,
        programs,
        names: hosted,
        servers,
    } = host_programs(shared, plan, &settings, AccessLevel::FullAccess).await;
    let prepared = sandbox::enter(
        shared,
        AccessLevel::FullAccess,
        task.access().working_on(task.harness()).grants(),
        places,
        &plan,
        servers.as_ref(),
        &mut settings,
    )
    .await?;
    let probe = (!hosted.is_empty()).then_some(probed);
    let mut connectors = Launched::new(
        &plan,
        settings.working_directory.clone(),
        [overridden, hosted].concat(),
    );
    connectors.probe = probe;
    Ok(Launch {
        shared_memory: None,
        settings,
        sandbox: Some(Sandboxed { prepared, programs }),
        computer_use,
        notices,
        connectors,
        ensemblr: None,
        folders: Vec::new(),
        agents: AgentsLaunched::default(),
    })
}

/// A Task's Computer use server, as its `claude` starts with it.
struct ComputerUse {
    /// Its token, while the Task holds the Grant at Full access.
    registration: Option<Registration>,
    /// What the Task's history should say about it.
    notices: Vec<String>,
    /// The Connector Concierge's server takes the place of.
    overridden: Vec<ConnectorName>,
}

/// Gives the `claude` that `settings` describe `task`'s Computer use
/// server while it holds the Grant at Full access (ADR 0022). The error
/// is a message for the user.
fn attach_computer_use(
    shared: &Shared,
    task: &Task,
    settings: &mut SpawnSettings,
) -> Result<ComputerUse, String> {
    let (computer_use, notices) = match computer_use::attach(&shared.computer_use, task, settings)?
    {
        Attachment::None => (None, Vec::new()),
        Attachment::Attached(registration) => (Some(registration), Vec::new()),
        Attachment::Missing(notice) => (None, vec![notice]),
    };
    let overridden = computer_use
        .as_ref()
        .and_then(|_| ConnectorName::new(SERVER_NAME).ok())
        .into_iter()
        .collect();
    Ok(ComputerUse {
        registration: computer_use,
        notices,
        overridden,
    })
}

/// Whether a Task at `level` that only reads the Folders `read_only` runs
/// in a sandbox. Below Full access it always does; at Full access only
/// with such a Folder, since nothing else would stop a shell writing it
/// (ADR 0093). `unavailable` says why this machine has no sandbox, if it
/// has none: a Task that needs one then doesn't start, rather than run
/// with its read-only Folders writable. The error is a message for the
/// user.
fn runs_sandboxed(
    level: AccessLevel,
    read_only: &[PathBuf],
    unavailable: Option<&Unavailable>,
) -> Result<bool, String> {
    if level != AccessLevel::FullAccess {
        return Ok(true);
    }
    if read_only.is_empty() {
        return Ok(false);
    }
    match unavailable {
        None => Ok(true),
        Some(unavailable) => Err(format!(
            "This Task only reads some of its Folders, or Ensemblr's Workspaces, and keeping \
             them read only at Full access needs the sandbox, which can't start on this \
             machine: {}. {}",
            unavailable.reason, unavailable.fix
        )),
    }
}

/// `settings` at Full access with what `plan` leaves out or asks first
/// about, and the Project's `memory`, as Claude Code settings given
/// inline: nothing else is layered over the user's own there.
fn with_connectors(settings: SpawnSettings, plan: &Plan, memory: Option<&Path>) -> SpawnSettings {
    SpawnSettings {
        settings: Some(layered_settings(plan, memory).to_string()),
        ..settings
    }
}

/// The Claude Code settings Concierge layers over the user's own: what
/// `plan` leaves out or asks first about, and the Project's `memory` as
/// `autoMemoryDirectory`, so Claude Code's auto-memory is the Memory every
/// Harness shares (ADR 0090). Flag settings outrank the user's and the
/// Project's own; only a managed policy's choice wins over them. Without
/// Project Memory, the returned settings disable Claude Code's auto-memory.
pub(crate) fn layered_settings(plan: &Plan, memory: Option<&Path>) -> Value {
    let mut layered = plan.settings().unwrap_or_else(|| Value::Object(Map::new()));
    let Some(memory) = memory else {
        if let Some(object) = layered.as_object_mut() {
            ensemblr_claude::turn_memory_off(object);
        }
        return layered;
    };
    if let Some(object) = layered.as_object_mut() {
        object.insert(
            AUTO_MEMORY_DIRECTORY.to_owned(),
            Value::String(memory.to_string_lossy().into_owned()),
        );
    }
    layered
}

/// The Claude Code setting that says where its auto-memory is.
const AUTO_MEMORY_DIRECTORY: &str = "autoMemoryDirectory";

/// The Run `task` is and its Automation, or `None` when no Automation
/// started it. A store that can't say is logged, and the Task starts
/// without being told: the Run is context, not something it needs.
async fn run_origin(shared: &Shared, task: &Task) -> Option<RunOrigin> {
    let id = task.id();
    let read = shared
        .store
        .read(move |reader| {
            let Some(run) = reader.run_of_task(id)? else {
                return Ok(None);
            };
            let automation = reader.automation(run.automation())?;
            Ok(Some(RunOrigin { run, automation }))
        })
        .await;
    read.unwrap_or_else(|error| {
        tracing::warn!(task = %id, %error, "couldn't read whether the Task is a Run; its claude isn't told");
        None
    })
}

/// What `task` reaches, as its sandbox shows it, for the `claude` that
/// `settings` describe, which only reads the Folders at `read_only`: the
/// one description both its sandbox and the files "@" lists come from
/// (ADR 0026). Uses `shared` for host paths, `scratch` and `project_directory` for work,
/// and `memory` for the Task's memory. The control file stays private because its token mints Task tokens.
/// Where the login shell names no Claude Code or Codex home, the daemon's own
/// variables do, which the Harness inherits.
fn reachable(
    shared: &Shared,
    task: &Task,
    settings: &SpawnSettings,
    scratch: PathBuf,
    project_directory: Option<PathBuf>,
    memory: Option<PathBuf>,
    read_only: Vec<PathBuf>,
) -> ensemblr_sandbox::Places {
    ensemblr_sandbox::Places {
        home: shared.layout.home().to_owned(),
        harness: task.harness(),
        claude_home: shared
            .backend
            .as_ref()
            .and_then(|backend| backend.cli().config_directory())
            .map(PathBuf::from)
            .or_else(|| std::env::var_os("CLAUDE_CONFIG_DIR").map(PathBuf::from)),
        codex_home: shared
            .codex
            .as_ref()
            .and_then(|backend| backend.codex().home_directory())
            .map(PathBuf::from)
            .or_else(|| std::env::var_os("CODEX_HOME").map(PathBuf::from)),
        codex_state: settings
            .state_directory
            .clone()
            .filter(|_| task.harness() == Harness::Codex),
        muse_config: muse_folder(shared, "XDG_CONFIG_HOME"),
        muse_data: settings
            .state_directory
            .clone()
            .filter(|_| task.harness() == Harness::Muse),
        muse_user_data: muse_folder(shared, "XDG_DATA_HOME"),
        pi_home: shared
            .pi
            .as_ref()
            .map(|backend| backend.pi_home().to_owned()),
        pi_session: (task.harness() == Harness::Pi)
            .then(|| ensemblr_pi::session_directory(&files::pi_home(shared), task.session())),
        pi_extension: (task.harness() == Harness::Pi).then(|| shared.layout.pi_extension()),
        memory,
        skills: settings.skills.first().cloned(),
        project: project_directory,
        folders: settings
            .additional_directories
            .iter()
            .filter(|directory| **directory != scratch)
            .cloned()
            .collect(),
        read_only,
        mandatory_read_only: Vec::new(),
        private: private_directories(
            shared.layout.data(),
            &shared.sandboxing,
            shared.ensemblr.private_directory(),
        ),
        programs: sandbox::programs(shared),
        harness_program: shared.harness_program(task.harness()).map(Path::to_owned),
        working_directory: settings.working_directory.clone(),
        session: Some(task.session().to_string()),
        scratch,
        earlier: Vec::new(),
    }
}

/// Where the user's `muse` keeps what `variable` moves, an XDG base directory's
/// name: the folder `muse` in it, or `None` when it isn't set to an absolute
/// path. The value is the one Muse itself starts with, which `shared` knows
/// from the login shell, or the daemon's own when no `muse` is installed.
pub(crate) fn muse_folder(shared: &Shared, variable: &str) -> Option<PathBuf> {
    shared
        .muse
        .as_ref()
        .map_or_else(
            || std::env::var_os(variable),
            |backend| backend.muse().variable(variable),
        )
        .map(PathBuf::from)
        .filter(|base| base.is_absolute())
        .map(|base| base.join("muse"))
}

/// The directories no sandbox shows: the data and socket directories,
/// Ensemblr's, and the one holding the sandbox settings, which a custom
/// `XDG_CONFIG_HOME` puts outside the `~/.config/concierge` the sandbox
/// already guards, so a Task couldn't rewrite what the next one is built from.
fn private_directories(
    data: &Path,
    sandboxing: &sandbox::Sandboxing,
    ensemblr: Option<PathBuf>,
) -> Vec<PathBuf> {
    [data.to_owned(), sandboxing.socket_directory.clone()]
        .into_iter()
        .chain(ensemblr)
        .chain(
            sandboxing
                .settings
                .as_deref()
                .and_then(Path::parent)
                .map(Path::to_owned),
        )
        .collect()
}

/// The directories of every Project but `task`'s own. A Task that moved
/// out of one may have its session's transcript there, since Claude Code
/// keeps a transcript where the session started; its sandbox shows it
/// that transcript and nothing else of theirs (ADR 0028).
async fn other_projects(shared: &Shared, task: &Task) -> Result<Vec<PathBuf>, String> {
    let own = task.project();
    // Deleted ones too: the Task may have left one before it went.
    let projects = shared
        .store
        .read(Reader::every_project)
        .await
        .map_err(|error| format!("Couldn't read the Projects. ({error})"))?;
    Ok(projects
        .iter()
        .filter(|project| Some(project.id()) != own)
        .map(|project| shared.layout.project_directory(project))
        .collect())
}

/// What `task`, in `project` if it is in one, reaches, as [`launch`]
/// would give its sandbox, without making anything on disk. What the Harness
/// is told is left out, since it changes nothing the Task reaches. The error
/// is a message for the user.
pub(crate) async fn reachable_places(
    shared: &Shared,
    task: &Task,
    project: Option<&Project>,
) -> Result<ensemblr_sandbox::Places, String> {
    let folders = read_folders(shared, task).await?;
    let scratch = shared.layout.scratch(task.id());
    let project_directory = project.map(|project| shared.layout.project_directory(project));
    let codex_state = shared.layout.codex_state(task.id());
    let muse_state = shared.layout.muse_state(task.id());
    let memory = project.map(|project| shared.layout.memory_directory(project.id()));
    let skills = shared.layout.skills();
    let places = Places {
        home: shared.layout.home(),
        scratch: &scratch,
        project: project_directory.as_deref(),
        codex_state: Some(&codex_state),
        muse_state: Some(&muse_state),
        skills: Some(&skills),
    };
    let settings = settings(task, project, &places, Surroundings::default(), &folders)?;
    let read_only = read_only_here(task, project, &folders)?;
    Ok(reachable(
        shared,
        task,
        &settings,
        scratch,
        project_directory,
        memory,
        read_only,
    ))
}

/// Makes `project`'s directory and its Instructions file if they aren't
/// there, and returns the directory. The file is made up front because a
/// sandbox shows only the Project directory's existing entries writable
/// (ADR 0018), and Claude may need to write the Instructions.
async fn prepare_project(shared: &Shared, project: &Project) -> Result<PathBuf, String> {
    let failed =
        |error: std::io::Error| format!("Couldn't make the Project's directory. ({error})");
    let directory = shared
        .layout
        .prepare_project(project)
        .await
        .map_err(failed)?;
    shared
        .layout
        .prepare_instructions(project)
        .await
        .map_err(failed)?;
    Ok(directory)
}

/// The directory and the Memory of `project`, each made if it isn't
/// there, or neither for a Task in no Project. The Memory comes with what
/// Claude Code kept before (ADR 0090), and is made up front because a
/// sandbox shows only what exists. The error is a message for the user.
async fn prepare_project_places(
    shared: &Shared,
    project: Option<&Project>,
) -> Result<(Option<PathBuf>, Option<PathBuf>), String> {
    let Some(project) = project else {
        return Ok((None, None));
    };
    let directory = prepare_project(shared, project).await?;
    let memory = crate::memory::ensure(shared, project, true).await?;
    Ok((Some(directory), Some(memory)))
}

/// What a Task is told of the Memory in `directory`, whose index starts
/// with `index`.
fn told_memory<'a>(
    directory: Option<&'a Path>,
    index: Option<&'a str>,
) -> Option<prompt::Memory<'a>> {
    directory.map(|directory| prompt::Memory { directory, index })
}

/// The start of the Memory's index in `memory`, for a Harness that doesn't
/// load it itself: Codex and Pi. Claude Code reads it through
/// `autoMemoryDirectory`.
async fn memory_index(task: &Task, memory: Option<&Path>) -> Option<String> {
    let memory = memory.filter(|_| task.harness() != Harness::ClaudeCode)?;
    let memory = memory.to_owned();
    tokio::task::spawn_blocking(move || crate::memory::index_for_prompt(&memory))
        .await
        .ok()
        .flatten()
}

/// `settings` with the Task's thinking level fitted to the model it runs
/// on, as the models `shown` list their levels. The Task keeps the level the
/// user chose; only the `--effort` this `claude` gets is narrowed, so a
/// switch to a model with fewer levels, or a Claude Code update that drops
/// one, never starts `claude` with a level it would refuse.
fn fitted(mut settings: SpawnSettings, task: &Task, shown: &[ModelOption]) -> SpawnSettings {
    settings.effort = fit_level(task.model(), task.thinking_level(), shown);
    settings
}

/// Whether `task` is a plain new Chat: no Project, no Folders, no Grants,
/// at Full access. Its `claude` starts the same way for every such Chat
/// with the same Approval mode, model and thinking level but for the
/// Task's own id and Scratch, which is what a warm spare relies on
/// (ADR 0023, ADR 0036, ADR 0040).
pub(crate) fn is_plain_chat(task: &Task) -> bool {
    task.project().is_none()
        && task.own_folders().is_empty()
        && task.access().level() == AccessLevel::FullAccess
        && task.access().grants().is_empty()
}

/// What a plain Chat's `claude` starts with when its Scratch is `scratch`,
/// the terminal client runs as `terminal_client`, its Connectors are as
/// `connectors` plans them and it starts agents with `agents`, as [`launch`]
/// would build it, or `None` when
/// `task` isn't a plain Chat. It has no Run: only `Registry::create` takes
/// a spare (ADR 0023). It has no Folders to map either.
pub(crate) fn plain_chat_settings(
    task: &Task,
    home: &Path,
    scratch: &Path,
    terminal_client: Option<&Path>,
    skills: Option<&Path>,
    connectors: &Plan,
    agents: &AgentsLaunched,
) -> Option<SpawnSettings> {
    if !is_plain_chat(task) {
        return None;
    }
    let places = Places {
        home,
        scratch,
        project: None,
        codex_state: None,
        muse_state: None,
        skills,
    };
    let surroundings = Surroundings {
        terminal_client,
        agents: told_of_agents(&Seat::Task, agents),
        ..Surroundings::default()
    };
    let settings = settings(task, None, &places, surroundings, &FolderMap::default()).ok()?;
    let mut settings = SpawnSettings {
        native_subagents: keeps_subagents(task.harness(), &Seat::Task, agents.settings),
        ..with_connectors(settings, connectors, None)
    };
    if let Some(registration) = &agents.registration {
        registration.configure(task.harness(), &mut settings);
    }
    Some(settings)
}

mod settings;
#[cfg(test)]
mod tests;
