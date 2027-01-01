//! The daemon's answers to every request about Projects and Workspaces,
//! and, through `sessions::handle`, about Sessions. `Status`, `Stop` and the
//! subscriptions are the connection's and `live`'s; everything else comes
//! here (phase 4, Builder C).

use std::future::Future;
use std::pin::Pin;
use std::sync::Arc;

use ensemblr_core::Lifecycle;
use ensemblr_protocol::{AutomationRequest, Failure, Request, Response};

use crate::shared::Shared;
use crate::{
    agent, projects, review, sessions, settings, settings_ops, terminals, user_config, workspaces,
};

/// The answer to `request`. The connection and [`answer`] route the
/// subscriptions and later phases' requests first. Uses `shared` for daemon
/// state and returns a response or the operation's failure.
///
/// # Errors
///
/// The [`Failure`] the delegated operation returns.
///
/// The future is boxed on purpose: [`route`]'s holds the future of every
/// request's handler, so a caller that held it inline would carry the whole
/// daemon's chain of futures in its own layout, which the compiler's query
/// depth limit (128) stops on Linux for a test that opens a daemon.
pub(crate) fn handle(
    shared: &Arc<Shared>,
    request: Request,
) -> Pin<Box<dyn Future<Output = Result<Response, Failure>> + Send + '_>> {
    Box::pin(route(shared, request))
}

/// Answers `request` with the handler of its kind.
///
/// # Arguments
///
/// * `shared` - the daemon's state.
/// * `request` - the request.
///
/// # Errors
///
/// The operation's [`Failure`].
#[expect(
    clippy::too_many_lines,
    reason = "one arm per request: the list of what this router doesn't answer grows with each phase"
)]
async fn route(shared: &Arc<Shared>, request: Request) -> Result<Response, Failure> {
    match request {
        Request::Status
        | Request::Stop
        | Request::SubscribeWorkspaces
        | Request::SubscribeWorkspace { .. }
        | Request::SubscribeSession { .. }
        | Request::Unsubscribe { .. }
        | Request::Terminal(_)
        | Request::Review(_)
        | Request::Agent(_)
        | Request::Control(_)
        | Request::Integrations(_)
        | Request::Media(_)
        | Request::Blob(_)
        | Request::Upload(_)
        | Request::Move(_)
        | Request::Fleet(_)
        | Request::Automation(_)
        | Request::ListFolder { .. }
        | Request::LogTail { .. }
        | Request::Dictation(_)
        | Request::Updates(_)
        | Request::Settings(_)
        | Request::ListBranches { .. }
        | Request::ListPullRequests { .. }
        | Request::ListIssues { .. } => Err(Failure::Unsupported),
        request @ (Request::ListProjects
        | Request::AddProject { .. }
        | Request::CloneProject { .. }
        | Request::CloneHostedProject { .. }
        | Request::RemoveProject { .. }
        | Request::SetPersonalSetting { .. }) => project(shared, request).await,
        Request::Memory(request) => crate::memory::feed::answer(shared, request),
        Request::RestartHarness { session } => sessions::restart_harness(shared, session).await,
        Request::ContinueAtReset { session, on } => {
            sessions::continue_at_reset(shared, session, on).await
        }
        Request::ListWorkspaces { project, archived } => {
            Ok(workspaces::list(shared, project, archived))
        }
        Request::CreateWorkspace(new) => Box::pin(workspaces::create(shared, new)).await,
        Request::RenameWorkspace {
            workspace,
            name,
            branch,
        } => workspaces::rename(shared, workspace, name, branch).await,
        Request::ProposeName { workspace, prompt } => {
            workspaces::propose_name(shared, workspace, &prompt).await
        }
        Request::SetColumn {
            workspace,
            column,
            before,
        } => workspaces::set_column(shared, workspace, column, before),
        Request::SetPinned { workspace, pinned } => {
            workspaces::set_pinned(shared, workspace, pinned)
        }
        request @ (Request::CutWorktree { .. }
        | Request::MergeWorktree { .. }
        | Request::DiscardWorktree { .. }) => workspaces::children::handle(shared, request).await,
        request @ (Request::SetLocked { .. }
        | Request::ArchiveWorkspace { .. }
        | Request::RestoreWorkspace { .. }
        | Request::ContinueWorkspace { .. }
        | Request::DeleteWorkspace { .. }
        | Request::DeleteUnlockedWorkspace { .. }
        | Request::DeleteUntouchedWorkspace { .. }) => workspace_lifecycle(shared, request).await,
        request @ (Request::SetBase { .. }
        | Request::WriteScripts { .. }
        | Request::WriteInfisical { .. }
        | Request::WriteAutomations { .. }) => workspace_settings(shared, request).await,
        request @ (Request::StartSession(_)
        | Request::SendMessage { .. }
        | Request::InterruptSession { .. }
        | Request::StopBackground { .. }
        | Request::MoveToBackground { .. }
        | Request::ReadBackgroundOutput { .. }
        | Request::ChangeGoal { .. }
        | Request::CloseSession { .. }
        | Request::ReopenSession { .. }
        | Request::BranchSession { .. }
        | Request::SetSessionModel { .. }
        | Request::SetSessionThinking { .. }
        | Request::PromoteSession { .. }
        | Request::RenameSession { .. }
        | Request::MarkRead { .. }
        | Request::AnswerApproval { .. }
        | Request::AnswerQuestion { .. }
        | Request::TakeQueued { .. }
        | Request::EditQueue { .. }
        | Request::ResumeQueue { .. }
        | Request::SendQueued { .. }
        | Request::ReadTimeline { .. }
        | Request::ReadPrompts { .. }
        | Request::ListHarnesses
        | Request::ProbeHarnesses
        | Request::ListModels
        | Request::SetPermissionMode { .. }
        | Request::SetBranchName { .. }
        | Request::Metrics
        | Request::ChatTab(_)) => sessions::handle(shared, request).await,
    }
}

/// Runs the Workspace lifecycle operation in `request` and returns its response.
async fn workspace_lifecycle(shared: &Arc<Shared>, request: Request) -> Result<Response, Failure> {
    match request {
        Request::SetLocked { workspace, locked } => {
            workspaces::set_locked(shared, workspace, locked)
        }
        Request::ArchiveWorkspace { workspace } => workspaces::archive(shared, workspace).await,
        Request::RestoreWorkspace { workspace } => workspaces::restore(shared, workspace).await,
        Request::ContinueWorkspace { workspace } => {
            workspaces::continue_on(shared, workspace).await
        }
        Request::DeleteWorkspace { workspace } => workspaces::delete(shared, workspace).await,
        Request::DeleteUnlockedWorkspace { workspace } => {
            workspaces::delete_unlocked(shared, workspace).await
        }
        Request::DeleteUntouchedWorkspace { workspace } => {
            workspaces::delete_untouched(shared, workspace).await
        }
        _ => Err(Failure::Unsupported),
    }
}

/// Writes the Workspace settings selected by `request` and returns their response.
async fn workspace_settings(shared: &Arc<Shared>, request: Request) -> Result<Response, Failure> {
    match request {
        Request::SetBase { workspace, base } => {
            workspaces::set_base(shared, workspace, &base).await
        }
        Request::WriteScripts { workspace, scripts } => {
            settings::write_scripts(shared, workspace, &scripts).await
        }
        Request::WriteInfisical {
            workspace,
            infisical,
        } => settings::write_infisical(shared, workspace, infisical.as_ref()).await,
        Request::WriteAutomations {
            workspace,
            was,
            next,
        } => settings::write_automations(shared, workspace, &was, &next).await,
        _ => Err(Failure::Unsupported),
    }
}

/// The answer to a request about Projects: [`handle`] routes them here, so
/// it stays within rust-doctor's complexity. Uses `shared` to read or update
/// daemon state, returning the response or the operation's failure.
///
/// # Arguments
///
/// * `shared` - the daemon's state.
/// * `request` - a request about Projects.
///
/// # Errors
///
/// The operation's [`Failure`], or [`Failure::Unsupported`] for a request that
/// isn't about Projects.
async fn project(shared: &Arc<Shared>, request: Request) -> Result<Response, Failure> {
    match request {
        Request::ListProjects => Ok(projects::list(shared)),
        Request::AddProject { path } => projects::add(shared, path).await,
        Request::CloneProject {
            repository,
            destination,
        } => projects::clone(shared, repository, destination, &|_| {}).await,
        Request::CloneHostedProject {
            host,
            repository,
            destination,
        } => projects::clone_hosted(shared, host, repository, destination, &|_| {}).await,
        Request::RemoveProject { project } => projects::remove(shared, project).await,
        Request::SetPersonalSetting { project, setting } => {
            projects::set_personal(shared, project, setting)
        }
        _ => Err(Failure::Unsupported),
    }
}

/// The answer to `request`: later phases' own enums and the Create from…
/// dialog's lists go straight to their modules, so [`handle`] stays within
/// rust-doctor's complexity; the rest goes through it.
///
/// A Workspace held for a Move refuses what would change it, before any
/// routing (ADR 0194); the choke points check again for what the daemon
/// starts itself.
///
/// # Errors
///
/// The operation's [`Failure`], or that of the hold.
pub(crate) async fn answer(shared: &Arc<Shared>, request: Request) -> Result<Response, Failure> {
    if let Some(failure) = crate::moves::hold::refuses(shared, &request) {
        return Err(failure);
    }
    match request {
        Request::Terminal(request) => terminals::handle(shared, request).await,
        Request::Review(request) => review::handle(shared, request).await,
        Request::Agent(request) => agent::handle(shared, request).await,
        Request::Control(request) => crate::control::handle(shared, &request),
        Request::Integrations(request) => {
            Box::pin(crate::integrations::handle(shared, request)).await
        }
        Request::Updates(request) => crate::updates::answer(shared, request, None).await,
        Request::Media(request) => crate::media::handle(shared, request).await,
        Request::Dictation(request) => crate::dictation::handle(shared, request).await,
        Request::Settings(request) => settings_ops::handle(shared, request).await,
        Request::ListBranches { project } => workspaces::branches(shared, project).await,
        Request::ListPullRequests {
            project,
            every_state,
            search,
        } => workspaces::pull_requests(shared, project, every_state, &search).await,
        Request::ListIssues { project, search } => {
            workspaces::issues(shared, project, &search).await
        }
        request => environments(shared, request).await,
    }
}

/// What phase 19 added to [`answer`]: bytes, uploads, Moves, the Fleet, the
/// folder browser and the log. A request that isn't one of them goes on to
/// [`handle`].
async fn environments(shared: &Arc<Shared>, request: Request) -> Result<Response, Failure> {
    match request {
        Request::Blob(request) => crate::blobs::handle(shared, request).await,
        Request::Upload(request) => crate::uploads::handle(shared, request).await,
        Request::Move(request) => crate::moves::handle(shared, request).await,
        Request::Fleet(request) => crate::fleet::handle(shared, request).await,
        Request::Automation(AutomationRequest::ForgeLabels { project }) => {
            workspaces::forge_labels(shared, project).await
        }
        Request::Automation(request) => crate::automation::handle(shared, request).await,
        Request::ListFolder { path, files } => crate::folders::handle(path, files).await,
        Request::LogTail { lines } => crate::environment::log_tail(shared, lines).await,
        request => handle(shared, request).await,
    }
}

/// Runs once the daemon's state is open: tells the hub every Project,
/// Workspace and Session, marks a live Workspace whose worktree is gone
/// `Missing`, and watches every other live one. Repairs eligible names in
/// `shared` before publishing. The sweep must run first because the daemon
/// starts process groups of its own after it. Kept plan approvals load
/// before any Session can start a turn, which may be the one that takes one.
pub(crate) fn started(shared: &Arc<Shared>) {
    crate::leftovers::sweep(shared);
    crate::control::notifications::restore(shared);
    projects::publish_all(shared);
    workspaces::publish_all(shared);
    crate::live::started(shared);
    workspaces::children::trust_links(shared);
    crate::plans::started(shared);
    shared.control.bridge.started.load(shared);
    sessions::started(shared);
    crate::integrations::trackers::started(shared);
    terminals::started(shared);
    review::started(shared);
    workspaces::sweep_archived(shared);
    crate::moves::recover(shared);
    workspaces::children::recover(shared);
    log_strays(shared);
    user_config::follow(shared);
    settings_ops::started(shared);
    #[cfg(target_os = "linux")]
    crate::integrations::keyring::late::started(shared);
    agent::started(shared);
    crate::control::started(shared);
    crate::automation::started(shared);
}

/// Logs folders under `workspaces/` no Workspace holds, and leaves them
/// alone: Ensemblr adopts nothing it didn't create (Ensemblr 0.2
/// ADR 0015).
fn log_strays(shared: &Shared) {
    let known: Vec<_> = shared
        .state
        .records()
        .workspaces
        .values()
        .filter(|entry| entry.workspace.lifecycle == Lifecycle::Live)
        .map(|entry| entry.place.path.clone())
        .collect();
    let Ok(projects) = std::fs::read_dir(shared.config.places.workspaces()) else {
        return;
    };
    for folder in projects.filter_map(Result::ok) {
        let Ok(entries) = std::fs::read_dir(folder.path()) else {
            continue;
        };
        for entry in entries.filter_map(Result::ok) {
            if !known.contains(&entry.path()) {
                tracing::info!(path = %entry.path().display(), "leaving alone a folder no Workspace holds");
            }
        }
    }
}

/// Runs as the daemon stops: ends the Sessions `shared` started and writes
/// what they left to store, then ends the setup scripts and the rest. The
/// Sessions go first: terminals wait seconds for their processes, and the
/// timeline entries mustn't wait behind them.
pub(crate) fn stopping(shared: &Shared) {
    shared.state.stop_tasks();
    sessions::stopping(shared);
    workspaces::stop_setups(shared);
    terminals::stopping(shared);
    review::stopping(shared);
    crate::automation::stopping(shared);
    crate::compute_queue::stopping(shared);
    crate::control::stopping(shared);
}
