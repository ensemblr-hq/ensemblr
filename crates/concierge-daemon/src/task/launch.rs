//! What a Task's `claude` starts with: where it runs, which Folders it gets,
//! what it's told about Concierge, the Task and its Scratch, which
//! Connectors it gets and, below Full access, the sandbox it runs in
//! (ADR 0004, ADR 0006, ADR 0014, ADR 0036, ADR 0056).

use std::path::{Path, PathBuf};
use std::sync::Arc;

use concierge_claude::{PermissionMode, SpawnSettings};
use concierge_computer_use::SERVER_NAME;
use concierge_core::{AccessLevel, ConnectorName, Grant, Project, Task, WorkingDirectory};
use concierge_protocol::ModelOption;
use concierge_sandbox::HostedPrograms;
use concierge_store::Reader;
use serde_json::Value;

use crate::computer_use::launch::{self as computer_use, Attachment, Registration};
use crate::connectors::{self, Launched, Plan};
use crate::registry::Shared;
use crate::remembered::model::fit_level;
use crate::task::prompt::{self, RunOrigin, Surroundings};
use crate::task::sandbox::{self, Sandboxed};

/// What a Task's `claude` starts with.
#[derive(Debug)]
pub(crate) struct Launch {
    pub(crate) settings: SpawnSettings,
    /// The sandbox it runs in below Full access, with the Programs on this
    /// computer the daemon runs for it. It has to live as long as the
    /// `claude` in it.
    pub(crate) sandbox: Option<Sandboxed>,
    /// The token of its Computer use server, while the Task holds the
    /// Grant. It has to live as long as the `claude` it was given to.
    pub(crate) computer_use: Option<Registration>,
    /// What the Task's history should say once `claude` has started.
    pub(crate) notices: Vec<String>,
    /// What it starts with for its Connectors.
    pub(crate) connectors: Launched,
}

/// Reads what the Task needs from the store, makes its Scratch and its
/// Project's directory if they aren't there, prepares its sandbox below
/// Full access, and returns what its `claude` starts with. The error is a
/// message for the user.
pub(crate) async fn launch(shared: &Arc<Shared>, task: &Task) -> Result<Launch, String> {
    let project = read_project(shared, task).await?;
    let run = run_origin(shared, task).await;
    let scratch = shared
        .layout
        .prepare_scratch(task.id())
        .await
        .map_err(|error| format!("Couldn't make the Task's Scratch: {error}"))?;
    let project_directory = match &project {
        Some(project) => Some(prepare_project(shared, project).await?),
        None => None,
    };
    let places = Places {
        home: shared.layout.home(),
        scratch: &scratch,
        project: project_directory.as_deref(),
    };
    let surroundings = Surroundings {
        terminal_client: shared.terminal_client.as_deref(),
        run: run.as_ref(),
    };
    let settings = settings(task, project.as_ref(), &places, surroundings)?;
    let mut settings = fitted(settings, task, &shared.offered.models());
    check_folders(&settings).await?;
    let plan = connectors::for_launch(shared, task, &settings.working_directory).await?;
    let level = task.access().level();
    if level == AccessLevel::FullAccess {
        return unsandboxed(shared, task, settings, &plan);
    }
    // A Scratch holds nothing of the user's configuration: what loads
    // there is what loads in the home directory.
    let probed = if settings.working_directory == scratch {
        shared.layout.home().to_owned()
    } else {
        settings.working_directory.clone()
    };
    let mut reachable = reachable(shared, task, &settings, scratch, project_directory);
    reachable.earlier = other_projects(shared, task).await?;
    let Hosting {
        plan,
        programs,
        names: hosted,
        servers,
    } = host_programs(shared, plan, &settings).await;
    let prepared = sandbox::enter(
        shared,
        level,
        task.access().grants(),
        reachable,
        &plan,
        servers.as_ref(),
        &mut settings,
    )
    .await?;
    let mut connectors = Launched::new(&plan, settings.working_directory.clone(), hosted);
    // The catalog learns their own definitions afresh in the background
    // once this `claude` has started them: it reports Concierge's.
    if !connectors.reporter.overridden.is_empty() {
        connectors.probe = Some(probed);
    }
    Ok(Launch {
        settings,
        sandbox: Some(Sandboxed { prepared, programs }),
        computer_use: None,
        notices: Vec::new(),
        connectors,
    })
}

/// The Programs on this computer the daemon runs on the host for one
/// `claude` below Full access.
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
/// `settings` describe on the host, and forwards their port. A daemon that
/// can't run them, or has no sandbox, leaves them to start inside the
/// sandbox.
async fn host_programs(shared: &Shared, mut plan: Plan, settings: &SpawnSettings) -> Hosting {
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
        servers: Some(programs.mcp_config(sandbox)),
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
        .map_err(|error| format!("Couldn't read the Task's Project: {error}"))?
        .ok_or_else(|| {
            format!("This Task belongs to Project {id}, which this Machine doesn't know.")
        })?;
    Ok(Some(project))
}

/// Fails when a Folder `settings` attach isn't there. The error is a
/// message for the user.
async fn check_folders(settings: &SpawnSettings) -> Result<(), String> {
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
) -> Result<Launch, String> {
    let mut settings = with_connectors(settings, plan);
    let (computer_use, notices) =
        match computer_use::attach(&shared.computer_use, task, &mut settings)? {
            Attachment::None => (None, Vec::new()),
            Attachment::Attached(registration) => (Some(registration), Vec::new()),
            Attachment::Missing(notice) => (None, vec![notice]),
        };
    let overridden = computer_use
        .as_ref()
        .and_then(|_| ConnectorName::new(SERVER_NAME).ok())
        .into_iter()
        .collect();
    let connectors = Launched::new(plan, settings.working_directory.clone(), overridden);
    Ok(Launch {
        settings,
        sandbox: None,
        computer_use,
        notices,
        connectors,
    })
}

/// `settings` at Full access with what `plan` leaves out or asks first
/// about, as Claude Code settings given inline: nothing else is layered
/// over the user's own there.
fn with_connectors(settings: SpawnSettings, plan: &Plan) -> SpawnSettings {
    SpawnSettings {
        settings: plan.settings().map(|settings| settings.to_string()),
        ..settings
    }
}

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

/// What `task` reaches below Full access, as its sandbox shows it, for
/// the `claude` that `settings` describe: the one description both its
/// sandbox and the files "@" lists come from (ADR 0026).
fn reachable(
    shared: &Shared,
    task: &Task,
    settings: &SpawnSettings,
    scratch: PathBuf,
    project_directory: Option<PathBuf>,
) -> concierge_sandbox::Places {
    concierge_sandbox::Places {
        home: shared.layout.home().to_owned(),
        project: project_directory,
        folders: settings
            .additional_directories
            .iter()
            .filter(|directory| **directory != scratch)
            .cloned()
            .collect(),
        private: vec![
            shared.layout.data().to_owned(),
            shared.sandboxing.socket_directory.clone(),
        ],
        programs: sandbox::programs(shared),
        working_directory: settings.working_directory.clone(),
        session: Some(task.claude_session().to_string()),
        scratch,
        earlier: Vec::new(),
    }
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
        .map_err(|error| format!("Couldn't read the Projects: {error}"))?;
    Ok(projects
        .iter()
        .filter(|project| Some(project.id()) != own)
        .map(|project| shared.layout.project_directory(project))
        .collect())
}

/// What `task`, in `project` if it is in one, reaches, as [`launch`]
/// would give its sandbox, without making anything on disk. The error is
/// a message for the user.
pub(crate) fn reachable_places(
    shared: &Shared,
    task: &Task,
    project: Option<&Project>,
) -> Result<concierge_sandbox::Places, String> {
    let scratch = shared.layout.scratch(task.id());
    let project_directory = project.map(|project| shared.layout.project_directory(project));
    let places = Places {
        home: shared.layout.home(),
        scratch: &scratch,
        project: project_directory.as_deref(),
    };
    // What `claude` is told changes nothing it reaches.
    let settings = settings(task, project, &places, Surroundings::default())?;
    Ok(reachable(
        shared,
        task,
        &settings,
        scratch,
        project_directory,
    ))
}

/// Makes `project`'s directory and its Instructions file if they aren't
/// there, and returns the directory. The file is made up front because a
/// sandbox shows only the Project directory's existing entries writable
/// (ADR 0018), and Claude may need to write the Instructions.
async fn prepare_project(shared: &Shared, project: &Project) -> Result<PathBuf, String> {
    let failed = |error: std::io::Error| format!("Couldn't make the Project's directory: {error}");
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

/// The directories a Task's working directory can be.
#[derive(Debug, Clone, Copy)]
struct Places<'a> {
    home: &'a Path,
    scratch: &'a Path,
    /// The Project's directory, for a Task in a Project.
    project: Option<&'a Path>,
}

/// What `task`'s `claude` starts with, once its places are known.
///
/// - It runs where [`Task::working_directory`] says.
/// - Every Folder it reaches, its Project's and its own, comes in with
///   `--add-dir`, and so does its Scratch when it runs somewhere else.
/// - An appended system prompt says it runs in Concierge, what the Task is
///   and may do, and names the Scratch, so the files Claude makes land
///   where the daemon looks for Outputs. `surroundings` adds the terminal
///   client and the Run.
fn settings(
    task: &Task,
    project: Option<&Project>,
    places: &Places<'_>,
    surroundings: Surroundings<'_>,
) -> Result<SpawnSettings, String> {
    let working_directory = match task.working_directory() {
        WorkingDirectory::Home => places.home,
        WorkingDirectory::Scratch => places.scratch,
        WorkingDirectory::Project(_) => places
            .project
            .ok_or("The Task's Project has no directory.")?,
    };
    let folders = task.folders(project).map_err(|error| error.to_string())?;
    // A Task at Sandboxed keeps its Folders but can't reach them.
    let reached = task.access().level().reaches_folders();
    let mut additional_directories: Vec<PathBuf> = folders
        .iter()
        .filter(|_| reached)
        .map(|folder| folder.path().to_owned())
        .collect();
    if working_directory != places.scratch {
        additional_directories.push(places.scratch.to_owned());
    }
    Ok(SpawnSettings {
        additional_directories,
        append_system_prompt: Some(prompt::system_prompt(
            task,
            project,
            places.scratch,
            surroundings,
        )),
        // The daemon decides every permission request by the Approval
        // mode, so `claude` asks about everything the user's own rules
        // don't settle, whatever mode their settings pick.
        permission_mode: Some(PermissionMode::Default),
        chrome: task.access().grants().contains(Grant::BrowserControl),
        // Checked when it was picked, and passed as `--model=<model>`, so
        // it stays a value whatever it holds.
        model: task.model().map(ToString::to_string),
        effort: task.thinking_level(),
        ..SpawnSettings::new(working_directory)
    })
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
/// the terminal client runs as `terminal_client` and its Connectors are as
/// `connectors` plans them, as [`launch`] would build it, or `None` when
/// `task` isn't a plain Chat. It has no Run: only `Registry::create` takes
/// a spare (ADR 0023).
pub(crate) fn plain_chat_settings(
    task: &Task,
    home: &Path,
    scratch: &Path,
    terminal_client: Option<&Path>,
    connectors: &Plan,
) -> Option<SpawnSettings> {
    if !is_plain_chat(task) {
        return None;
    }
    let places = Places {
        home,
        scratch,
        project: None,
    };
    let surroundings = Surroundings {
        terminal_client,
        run: None,
    };
    settings(task, None, &places, surroundings)
        .ok()
        .map(|settings| with_connectors(settings, connectors))
}

#[cfg(test)]
mod tests {
    use std::path::{Path, PathBuf};

    use concierge_core::{
        Access, AccessLevel, ApprovalMode, ClaudeSessionId, Folder, Grant, Name, Project,
        ProjectId, Task, TaskId,
    };
    use uuid::Uuid;

    use super::{
        Places, Plan, Surroundings, fitted, is_plain_chat, plain_chat_settings, settings,
        with_connectors,
    };

    fn places() -> Places<'static> {
        Places {
            home: Path::new("/home/ada"),
            scratch: Path::new("/data/scratch/t"),
            project: None,
        }
    }

    fn task_at(level: AccessLevel) -> Task {
        Task::new(
            TaskId::from_uuid(Uuid::from_u128(1)),
            ClaudeSessionId::from_uuid(Uuid::from_u128(2)),
            Access::new(level),
            ApprovalMode::Ask,
        )
    }

    fn project() -> Project {
        Project::new(
            ProjectId::from_uuid(Uuid::from_u128(3)),
            Name::new("Taxes").unwrap(),
        )
        .with_folder(Folder::new("/home/ada/Taxes").unwrap())
    }

    fn paths(directories: &[&str]) -> Vec<PathBuf> {
        directories.iter().map(PathBuf::from).collect()
    }

    #[test]
    fn a_chat_runs_where_its_level_says_and_gets_its_scratch_as_a_directory_elsewhere() {
        let cases = [
            (AccessLevel::Sandboxed, "/data/scratch/t", &[][..]),
            (AccessLevel::FolderAccess, "/data/scratch/t", &[]),
            (AccessLevel::HomeAccess, "/home/ada", &["/data/scratch/t"]),
            (AccessLevel::FullAccess, "/home/ada", &["/data/scratch/t"]),
        ];
        for (level, working_directory, additional) in cases {
            let built =
                settings(&task_at(level), None, &places(), Surroundings::default()).unwrap();

            assert_eq!(
                built.working_directory,
                Path::new(working_directory),
                "{level}"
            );
            assert_eq!(built.additional_directories, paths(additional), "{level}");
            let prompt = built.append_system_prompt.unwrap_or_default();
            assert!(prompt.contains("/data/scratch/t"), "{level}: {prompt}");
        }
    }

    #[test]
    fn only_a_chat_at_full_access_without_grants_is_plain() {
        let plain = task_at(AccessLevel::FullAccess);
        let cowork = plain
            .clone()
            .with_folder(Folder::new("/home/ada/Bank").unwrap());
        let in_project = plain.clone().in_project(project().id());
        let browsing = plain.with_grant(Grant::BrowserControl).unwrap();

        assert!(is_plain_chat(&task_at(AccessLevel::FullAccess)));
        assert!(!is_plain_chat(&task_at(AccessLevel::HomeAccess)));
        assert!(!is_plain_chat(&cowork));
        assert!(!is_plain_chat(&in_project));
        assert!(!is_plain_chat(&browsing));
    }

    #[test]
    fn a_plain_chats_settings_are_the_ones_its_launch_builds() {
        let task = task_at(AccessLevel::FullAccess);
        let client = Some(Path::new("concierge"));
        let surroundings = Surroundings {
            terminal_client: client,
            run: None,
        };

        let planned = plain_chat_settings(
            &task,
            Path::new("/home/ada"),
            places().scratch,
            client,
            &Plan::default(),
        );

        assert_eq!(planned, settings(&task, None, &places(), surroundings).ok());
        let prompt = planned.and_then(|planned| planned.append_system_prompt);
        assert!(
            prompt
                .as_deref()
                .is_some_and(|prompt| prompt.contains("`concierge automation create`")),
            "{prompt:?}"
        );
        assert_eq!(
            plain_chat_settings(
                &task_at(AccessLevel::Sandboxed),
                places().home,
                places().scratch,
                client,
                &Plan::default()
            ),
            None
        );
    }

    #[test]
    fn a_task_starts_on_its_model_and_thinking_level_and_stays_a_plain_chat() {
        let task = task_at(AccessLevel::FullAccess)
            .with_model(Some(concierge_core::Model::new("opus").unwrap()))
            .with_thinking_level(Some(concierge_core::ThinkingLevel::Max));
        let bare = task_at(AccessLevel::FullAccess);

        let built = settings(&task, None, &places(), Surroundings::default()).unwrap();
        let default = settings(&bare, None, &places(), Surroundings::default()).unwrap();

        assert_eq!(built.model.as_deref(), Some("opus"));
        assert_eq!(built.effort, Some(concierge_core::ThinkingLevel::Max));
        assert_eq!((default.model, default.effort), (None, None));
        assert!(is_plain_chat(&task));
    }

    #[test]
    fn the_thinking_level_a_claude_gets_is_fitted_to_the_model_the_task_runs_on() {
        use concierge_core::{Model, ThinkingLevel};
        use concierge_protocol::ModelOption;

        let listed = |value: &str, levels: &[ThinkingLevel]| ModelOption {
            value: value.to_owned(),
            display_name: String::new(),
            description: String::new(),
            thinking_levels: Some(levels.to_vec()),
        };
        let shown = [
            listed("opus", &[ThinkingLevel::Low, ThinkingLevel::High]),
            listed("haiku", &[]),
        ];
        let at = |model: &str| {
            task_at(AccessLevel::FullAccess)
                .with_model(Some(Model::new(model).unwrap()))
                .with_thinking_level(Some(ThinkingLevel::Max))
        };
        let plain = |task: &Task| settings(task, None, &places(), Surroundings::default()).unwrap();
        let opus = at("opus");
        let haiku = at("haiku");
        let older = at("claude-opus-4-6");

        assert_eq!(
            fitted(plain(&opus), &opus, &shown).effort,
            Some(ThinkingLevel::High)
        );
        assert_eq!(fitted(plain(&haiku), &haiku, &shown).effort, None);
        // A model the list doesn't show keeps the level as chosen.
        assert_eq!(
            fitted(plain(&older), &older, &shown).effort,
            Some(ThinkingLevel::Max)
        );
        assert_eq!(
            fitted(plain(&opus), &opus, &[]).effort,
            Some(ThinkingLevel::Max)
        );
        // The Task itself still holds the user's choice.
        assert_eq!(opus.thinking_level(), Some(ThinkingLevel::Max));
    }

    #[test]
    fn at_full_access_what_connectors_leave_out_is_given_inline() {
        let task = task_at(AccessLevel::FullAccess);
        let plan = Plan {
            denied: vec![concierge_core::ConnectorName::new("linear").unwrap()],
            ..Plan::default()
        };
        let bare = settings(&task, None, &places(), Surroundings::default()).unwrap();

        let built = with_connectors(bare.clone(), &plan);

        assert_eq!(
            built.settings.as_deref(),
            Some(r#"{"deniedMcpServers":[{"serverName":"linear"}]}"#)
        );
        assert_eq!(with_connectors(bare, &Plan::default()).settings, None);
        assert_eq!(
            plain_chat_settings(&task, places().home, places().scratch, None, &plan)
                .and_then(|planned| planned.settings),
            built.settings
        );
    }

    #[test]
    fn a_plain_chat_starts_with_its_approval_mode_in_its_prompt() {
        let asking = task_at(AccessLevel::FullAccess);
        let auto = asking.clone().with_approval_mode(ApprovalMode::Auto);

        // So a warm spare fits only Chats in the mode it was started for.
        let prompt = |task: &Task| {
            plain_chat_settings(
                task,
                places().home,
                places().scratch,
                None,
                &Plan::default(),
            )
            .and_then(|settings| settings.append_system_prompt)
            .unwrap_or_default()
        };
        assert!(prompt(&asking).contains("- Approval mode: Ask."));
        assert!(prompt(&auto).contains("- Approval mode: Auto."));
    }

    #[test]
    fn two_plain_chats_differ_only_in_their_scratch() {
        let other = Places {
            scratch: Path::new("/data/scratch/u"),
            ..places()
        };
        let task = task_at(AccessLevel::FullAccess);

        let first = settings(&task, None, &places(), Surroundings::default()).unwrap();
        let second = settings(&task, None, &other, Surroundings::default()).unwrap();

        assert_ne!(first, second);
        assert_eq!(
            first
                .append_system_prompt
                .map(|p| p.replace("/data/scratch/t", "/data/scratch/u")),
            second.append_system_prompt
        );
        assert_eq!(first.working_directory, second.working_directory);
    }

    #[test]
    fn a_cowork_task_gets_its_folders_and_never_runs_in_one() {
        let task =
            task_at(AccessLevel::FolderAccess).with_folder(Folder::new("/home/ada/Bank").unwrap());

        let built = settings(&task, None, &places(), Surroundings::default()).unwrap();

        assert_eq!(built.working_directory, Path::new("/data/scratch/t"));
        assert_eq!(built.additional_directories, paths(&["/home/ada/Bank"]));
    }

    #[test]
    fn a_sandboxed_task_keeps_its_folders_but_gets_no_directory_for_them() {
        let task =
            task_at(AccessLevel::Sandboxed).with_folder(Folder::new("/home/ada/Bank").unwrap());

        let built = settings(&task, None, &places(), Surroundings::default()).unwrap();

        assert_eq!(built.working_directory, Path::new("/data/scratch/t"));
        assert_eq!(built.additional_directories, Vec::<PathBuf>::new());
    }

    #[test]
    fn a_task_in_a_project_runs_in_its_directory_with_every_folder_and_its_scratch() {
        let project = project();
        let task = task_at(AccessLevel::FullAccess)
            .in_project(project.id())
            .with_folder(Folder::new("/home/ada/Bank").unwrap());
        let places = Places {
            project: Some(Path::new("/data/projects/p")),
            ..places()
        };

        let built = settings(&task, Some(&project), &places, Surroundings::default()).unwrap();

        assert_eq!(built.working_directory, Path::new("/data/projects/p"));
        assert_eq!(
            built.additional_directories,
            paths(&["/home/ada/Taxes", "/home/ada/Bank", "/data/scratch/t"])
        );
    }

    #[test]
    fn chrome_starts_with_the_task_only_while_it_holds_browser_control() {
        let plain = task_at(AccessLevel::FolderAccess);
        let granted = plain.with_grant(Grant::BrowserControl).unwrap();

        assert!(
            !settings(&plain, None, &places(), Surroundings::default())
                .unwrap()
                .chrome
        );
        assert!(
            settings(&granted, None, &places(), Surroundings::default())
                .unwrap()
                .chrome
        );
        let revoked = granted.without_grant(Grant::BrowserControl);
        assert!(
            !settings(&revoked, None, &places(), Surroundings::default())
                .unwrap()
                .chrome
        );
    }

    #[test]
    fn a_task_given_someone_elses_project_doesnt_start() {
        let task =
            task_at(AccessLevel::FullAccess).in_project(ProjectId::from_uuid(Uuid::from_u128(9)));
        let places = Places {
            project: Some(Path::new("/data/projects/p")),
            ..places()
        };

        assert!(settings(&task, Some(&project()), &places, Surroundings::default()).is_err());
    }
}
