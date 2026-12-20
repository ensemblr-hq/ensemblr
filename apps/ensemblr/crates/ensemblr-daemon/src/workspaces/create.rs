//! Creating a Workspace (phase plan §4.4, "Create flow"): resolve the
//! source, refuse a held branch before git runs, refresh the base, allocate
//! the folder (the given name's slug, else a placeholder), branch and port,
//! add the worktree, copy the files, record it, name it from its prompt,
//! and start its setup script.

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard};

use ensemblr_core::branch::{self, BranchFacts, BranchPlan, Placement, WorktreeEntry};
use ensemblr_core::events::{self, WorkspaceEvent};
use ensemblr_core::naming;
use ensemblr_core::{
    BaseBranch, BoardColumn, BranchName, NameState, Ownership, ProjectId, Source, Tracker,
    WorkspaceId, WorkspaceName, layers, port,
};
use ensemblr_protocol::{
    Failure, NewWorkspace, Notice, Response, SetupState, SourceRequest, WorkState,
};

use super::{base, copy_files, names, setup};
use crate::git::cli;
use crate::settings::{self, LayerData};
use crate::shared::Shared;
use crate::state::WorkspaceEntry;
use crate::store::{self, WorkspacePlace};
use crate::{gh, workspaces};

/// What a source request comes to once `gh` has answered.
#[derive(Debug)]
struct Resolved {
    source: Source,
    /// The Base branch the source names: a pull request's, or the branch a
    /// new one is cut from.
    base: Option<String>,
    /// What an adopted branch's Workspace is called.
    label: Option<String>,
    /// What names a cut Workspace provisionally, an issue's title.
    prompt: Option<String>,
}

/// The Project's checkout, its folder under `workspaces/` and its GitHub
/// repository.
pub(super) fn project_place(
    shared: &Shared,
    project: ProjectId,
) -> Result<(PathBuf, String, Option<String>), Failure> {
    let records = shared.state.records();
    let entry = records
        .projects
        .get(&project)
        .ok_or(Failure::UnknownProject { project })?;
    Ok((
        entry.place.path.clone(),
        entry.place.slug.clone(),
        entry.project.remote.clone(),
    ))
}

/// What a new Workspace will be, worked out before git writes anything.
struct Creation {
    /// The name asked for, the user's.
    explicit: Option<WorkspaceName>,
    /// The layers, with the checkout's settings.
    layers: LayerData,
    /// The remote.
    remote: String,
    /// The source, looked up.
    resolved: Resolved,
    /// Adopt or cut.
    plan: BranchPlan,
    /// The branch it adopts.
    adopted: Option<BranchName>,
    /// Its Base branch.
    base: Option<BaseBranch>,
    /// What a cut forks from unless the source names a branch.
    fork_source: Option<String>,
    /// What names it provisionally.
    prompt: Option<String>,
    /// What went differently so far.
    notices: Vec<Notice>,
}

/// The worktree a creation made.
struct Made {
    path: PathBuf,
    slug: String,
    branch: BranchName,
    cut: bool,
}

/// Records `path` as the existing worktree for a Workspace with `name` and
/// `branch` in `project`, returning its id without changing any Git checkout.
/// A name that repeats the branch's last segment is displayed as words.
///
/// # Errors
///
/// An invalid name, branch or path, or failure to record the Workspace.
pub(crate) fn adopt(
    shared: &Shared,
    project: ProjectId,
    path: &Path,
    name: &str,
    branch: &str,
) -> Result<WorkspaceId, Failure> {
    let id = WorkspaceId::from_uuid(uuid::Uuid::now_v7());
    let name =
        WorkspaceName::new(name.to_owned()).map_err(|problem| Failure::InvalidName { problem })?;
    let branch = BranchName::new(branch.to_owned()).map_err(|_| Failure::InvalidBranchName {
        branch: branch.to_owned(),
    })?;
    let name = if branch.as_str().rsplit('/').next() == Some(name.as_str()) {
        naming::display_name(name.as_str()).unwrap_or(name)
    } else {
        name
    };
    let slug = path
        .file_name()
        .and_then(|part| part.to_str())
        .ok_or(Failure::Internal)?
        .to_owned();
    let event = WorkspaceEvent::Created {
        project,
        name,
        naming: NameState::default(),
        branch: branch.clone(),
        ownership: Ownership::Adopted,
        base: None,
        source: Source::Branch {
            name: branch.clone(),
            duplicate: false,
        },
        column: BoardColumn::InProgress,
    };
    let made = Made {
        path: path.to_owned(),
        slug,
        branch,
        cut: false,
    };
    insert(shared, id, &event, &made, settings::read(path))?;
    workspaces::publish(shared, id);
    Ok(id)
}

/// A place for a Workspace that arrives by a Move (ADR 0194): the worktree's
/// folder, its slug and its port, chosen like a new Workspace's, nothing
/// written yet.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Allocated {
    /// The worktree.
    pub(crate) path: PathBuf,
    /// Its folder's name.
    pub(crate) slug: String,
    /// Its `ENSEMBLR_PORT`.
    pub(crate) port: u16,
}

/// Chooses the place of `workspace`, called `name`, in `project`'s folder:
/// the name's slug made free, else a placeholder, and a free port. Writes
/// nothing.
pub(crate) fn allocate(
    shared: &Shared,
    project: ProjectId,
    workspace: WorkspaceId,
    name: &WorkspaceName,
) -> Result<Allocated, Failure> {
    let (root, slug, _) = project_place(shared, project)?;
    let folder = workspaces::project_folder(shared, &slug);
    let taken = workspaces::taken(shared, project, &root, Some(&folder))?;
    let slug = naming::slug(name.as_str()).map_or_else(
        || naming::placeholder(workspace.uuid().as_u64_pair().1, &taken),
        |slug| naming::allocate(&slug, &taken),
    );
    let path = folder.join(&slug);
    if path.exists() {
        return Err(Failure::DestinationExists { path });
    }
    let ports = shared
        .state
        .records()
        .workspaces
        .values()
        .map(|entry| entry.place.port)
        .collect();
    let port = port::allocate(workspace, &shared.config.ports, &ports).ok_or_else(|| {
        tracing::error!("every Workspace port is taken");
        Failure::Internal
    })?;
    Ok(Allocated { path, slug, port })
}

/// What a Workspace that arrived by a Move gets once it is live, as a new
/// one does: its files copied in from the Project's checkout, the
/// watcher told, and its setup script started.
pub(crate) async fn arrived(shared: &Arc<Shared>, workspace: WorkspaceId) {
    let found = shared
        .state
        .records()
        .workspaces
        .get(&workspace)
        .map(|entry| (entry.workspace.project, entry.place.path.clone()));
    let Some((project, path)) = found else {
        return;
    };
    if let Ok((root, _, _)) = project_place(shared, project) {
        let worktree_settings = settings::read(&path);
        match settings::layer_data(shared, project, settings::read(&root).settings) {
            Ok(layers) => {
                let copy_layers = LayerData {
                    committed: worktree_settings.settings,
                    ..layers
                };
                copy_files::copy_in(shared, &root, &path, &copy_layers).await;
            }
            Err(failure) => tracing::warn!(?failure, "couldn't read the layers for an arrival"),
        }
    }
    if let Ok(git) = workspaces::git(shared, workspace) {
        shared.live.worktree_changed(workspace, Some(&git));
    }
    setup::start(shared, workspace);
}

/// `CreateWorkspace`.
pub(crate) async fn create(shared: &Arc<Shared>, new: NewWorkspace) -> Result<Response, Failure> {
    let project = new.project;
    let id = new_id(shared, new.id)?;
    let (root, slug, repository) = project_place(shared, project)?;
    let mut plan = plan(shared, &root, repository.as_deref(), new).await?;
    #[cfg(test)]
    super::pause::pause_for_test(shared, super::pause::PauseAt::BeforeLock).await;
    let made = {
        let git_lock = shared.state.project_lock(project);
        let _held = git_lock.lock().await;
        project_place(shared, project)?;
        make(shared, (id, project), &root, &slug, &mut plan).await?
    };
    #[cfg(test)]
    super::pause::pause_for_test(shared, super::pause::PauseAt::AfterMake).await;
    let from_issue = matches!(plan.resolved.source, Source::Issue { .. });
    let answer = finish(shared, (id, project), &root, plan, made).await;
    if from_issue {
        // Phase 14: the issue leaves the Backlog.
        crate::integrations::trackers::changed(shared);
    }
    answer
}

/// The new Workspace's id: the one the client picked, unless a Workspace
/// has it already, or a fresh one.
fn new_id(shared: &Shared, picked: Option<WorkspaceId>) -> Result<WorkspaceId, Failure> {
    match picked {
        Some(id) if shared.state.records().workspaces.contains_key(&id) => {
            Err(Failure::InvalidRequest {
                field: "id".to_owned(),
            })
        }
        Some(id) => Ok(id),
        None => Ok(WorkspaceId::from_uuid(uuid::Uuid::now_v7())),
    }
}

/// Works out what creating from `new` does: the source, adopt or cut, the
/// Base branch.
async fn plan(
    shared: &Arc<Shared>,
    root: &Path,
    repository: Option<&str>,
    new: NewWorkspace,
) -> Result<Creation, Failure> {
    let explicit = new
        .name
        .map(WorkspaceName::new)
        .transpose()
        .map_err(|problem| Failure::InvalidName { problem })?;
    let layers = settings::layer_data(shared, new.project, settings::read(root).settings)?;
    let remote = layers::remote(&layers.layers());
    let teams = layers.committed.linear_teams.clone();
    let resolved = resolve(shared, (root, repository), (new.project, teams), new.source).await?;
    let default = base::default_branch(&shared.config, root, &remote).await?;
    let branch_plan = branch::plan_for(&resolved.source, default.as_deref());
    let adopted = match &branch_plan {
        BranchPlan::Adopt { branch } => Some(branch.clone()),
        BranchPlan::Cut { .. } => None,
    };
    let named = [new.base, resolved.base.clone()];
    let (base, fork_source) = base_for(&layers, named, default, adopted.as_ref(), &remote);
    let notices = if base.is_none() {
        vec![Notice::NoBaseBranch]
    } else {
        Vec::new()
    };
    Ok(Creation {
        explicit,
        layers,
        remote,
        prompt: new.prompt.or_else(|| resolved.prompt.clone()),
        resolved,
        plan: branch_plan,
        adopted,
        base,
        fork_source,
        notices,
    })
}

/// Under the Project's git lock: refuses a held branch, allocates the
/// folder and branch, and adds the worktree.
async fn make(
    shared: &Shared,
    (id, project): (WorkspaceId, ProjectId),
    root: &Path,
    slug: &str,
    plan: &mut Creation,
) -> Result<Made, Failure> {
    let config = &shared.config;
    let folder = workspaces::project_folder(shared, slug);
    let worktrees = cli::worktree_list(config, root).await?;
    if let Some(branch) = &plan.adopted {
        refuse_held(shared, branch, &worktrees, root)?;
    }
    let taken = workspaces::taken(shared, project, root, Some(&folder))?;
    // A name given here takes the placeholder's place, in the folder and in
    // a cut branch alike.
    let slug = plan
        .explicit
        .as_ref()
        .and_then(|name| naming::slug(name.as_str()))
        .map_or_else(
            || naming::placeholder(id.uuid().as_u64_pair().1, &taken),
            |slug| naming::allocate(&slug, &taken),
        );
    let placing = Placing {
        root,
        remote: &plan.remote,
        worktrees: &worktrees,
        layers: &plan.layers,
        base: plan.base.as_ref(),
        fork_source: plan.fork_source.as_deref(),
        slug: &slug,
    };
    let (branch, placement) = place(
        shared,
        &plan.plan,
        &plan.resolved.source,
        &placing,
        &mut plan.notices,
    )
    .await?;
    let path = folder.join(&slug);
    if path.exists() {
        return Err(Failure::DestinationExists { path });
    }
    std::fs::create_dir_all(&folder).map_err(|error| io_failed(&error, &folder))?;
    let cut = matches!(placement, Placement::Create { .. });
    if let Err(failure) = cli::worktree_add(config, root, &path, &branch, &placement).await {
        roll_back(shared, root, &path, cut.then_some(&branch)).await;
        return Err(failure);
    }
    if let Err(error) = write_context_ignore(&path) {
        tracing::warn!(%error, "couldn't keep .context/ out of git");
    }
    Ok(Made {
        path,
        slug,
        branch,
        cut,
    })
}

/// Copies the files in, records the Workspace, names it from its prompt,
/// and starts its setup script.
///
/// The Workspace is recorded under the Project's lock, which a removal of the
/// Project holds from its last check to its deletion, so a creation that
/// finishes after the removal won is refused with [`Failure::UnknownProject`]
/// and rolled back, never recorded against a Project that is gone.
///
/// # Arguments
///
/// * `shared` - the daemon's state.
/// * `(id, project)` - the new Workspace and its Project.
/// * `root` - the Project's clone.
/// * `plan` - what the creation resolved.
/// * `made` - the worktree git made.
///
/// # Errors
///
/// A [`Failure`] when the Workspace can't be named or recorded, or its
/// Project is gone; the worktree is rolled back then.
async fn finish(
    shared: &Arc<Shared>,
    (id, project): (WorkspaceId, ProjectId),
    root: &Path,
    plan: Creation,
    made: Made,
) -> Result<Response, Failure> {
    let Creation {
        explicit,
        layers,
        resolved,
        adopted,
        base,
        prompt,
        mut notices,
        ..
    } = plan;
    let worktree_settings = settings::read(&made.path);
    let copy_layers = LayerData {
        committed: worktree_settings.settings.clone(),
        ..layers
    };
    copy_files::copy_in(shared, root, &made.path, &copy_layers).await;
    let label = resolved.label.as_deref().filter(|_| adopted.is_some());
    let (name, naming) = name_for(explicit, label, &made.slug)?;
    let ownership = if made.cut {
        Ownership::Cut
    } else {
        Ownership::Adopted
    };
    let event = WorkspaceEvent::Created {
        project,
        name,
        naming,
        branch: made.branch.clone(),
        ownership,
        base,
        source: resolved.source,
        column: BoardColumn::default(),
    };
    let recorded = {
        let git_lock = shared.state.project_lock(project);
        let _held = git_lock.lock().await;
        insert(shared, id, &event, &made, worktree_settings)
    };
    if let Err(failure) = recorded {
        roll_back(shared, root, &made.path, made.cut.then_some(&made.branch)).await;
        return Err(failure);
    }
    if let Some(prompt) = prompt {
        let _named = shared.state.workspace_lock(id)?;
        notices.extend(names::provisional(shared, id, &prompt).await?);
    }
    if let Ok(git) = workspaces::git(shared, id) {
        shared.live.worktree_changed(id, Some(&git));
    }
    setup::start(shared, id);
    workspaces::answer(shared, id, notices)
}

/// The Base branch: the first of the `named` ones, the Project's
/// `branch_from` and its `default` branch that isn't the `adopted` branch,
/// compared bare (ADR 0043 R4); and what a cut forks from.
fn base_for(
    layers: &LayerData,
    named: [Option<String>; 2],
    default: Option<String>,
    adopted: Option<&BranchName>,
    remote: &str,
) -> (Option<BaseBranch>, Option<String>) {
    let fork_source = layers::branch_from(&layers.layers()).or_else(|| default.clone());
    let candidates: Vec<String> = named
        .into_iter()
        .chain([fork_source.clone(), default])
        .flatten()
        .collect();
    let base = branch::resolve_base(candidates.iter().map(String::as_str), adopted, remote);
    (base, fork_source)
}

/// Resolves the `request` in `shared` for the checkout at `root` and its
/// `repository`, using GitHub or the Project's allowed Linear `teams` as
/// needed. Returns the source or a validation or lookup failure. A duplicate
/// uses its source branch as the Base branch so its diff shows only new work.
///
/// # Errors
/// Returns invalid source selectors, repository failures or Tracker lookup refusals.
async fn resolve(
    shared: &Arc<Shared>,
    (root, repository): (&Path, Option<&str>),
    (project, teams): (ProjectId, Option<Vec<String>>),
    request: SourceRequest,
) -> Result<Resolved, Failure> {
    let resolved = unresolved_source;
    Ok(match request {
        SourceRequest::KaneoIssue { account, issue } => {
            resolve_kaneo(shared, project, root, account, &issue).await?
        }
        SourceRequest::DefaultBranch => resolved(Source::DefaultBranch),
        SourceRequest::Branch { name, duplicate } => {
            let branch = BranchName::new(name.clone())
                .map_err(|_| Failure::InvalidBranchName { branch: name })?;
            Resolved {
                base: duplicate.then(|| branch.to_string()),
                label: branch.as_str().rsplit('/').next().map(str::to_owned),
                ..resolved(Source::Branch {
                    name: branch,
                    duplicate,
                })
            }
        }
        SourceRequest::PullRequest { number } => {
            let pull = source_pull_request(shared, root, repository, project, number).await?;
            if pull.is_cross_repository {
                return Err(Failure::PullRequestFromFork { number });
            }
            let head = BranchName::new(pull.head_ref_name.clone()).map_err(|_| {
                Failure::InvalidBranchName {
                    branch: pull.head_ref_name,
                }
            })?;
            Resolved {
                base: Some(pull.base_ref_name),
                label: Some(pull.title.clone()),
                ..resolved(Source::PullRequest {
                    number: pull.number,
                    url: pull.url,
                    title: pull.title,
                    head,
                })
            }
        }
        SourceRequest::Issue { repo, number } => {
            if let Some(forge) = crate::forge::resolve(shared, project)
                && forge.forge == ensemblr_core::forge::Forge::Gitlab
            {
                return resolve_gitlab_issue(shared, project, forge, repo.as_deref(), number).await;
            }

            let selected = match repo.as_deref() {
                Some(asked)
                    if crate::integrations::trackers::has_github_issue(
                        shared, project, asked, number,
                    ) =>
                {
                    Some(asked)
                }
                Some(_) => {
                    return Err(Failure::InvalidRequest {
                        field: "source.repo".to_owned(),
                    });
                }
                None => repository,
            };
            let issue = gh::issue_view(&shared.config, root, selected, number).await?;
            Resolved {
                prompt: Some(issue.title.clone()),
                ..resolved(Source::Issue {
                    title: issue.title,
                    url: issue.url,
                    tracker: Tracker::Github {
                        number: issue.number,
                    },
                })
            }
        }
        SourceRequest::LinearIssue { account, issue } => {
            let linked = crate::integrations::trackers::linear_source(
                shared,
                project,
                teams.as_deref(),
                account,
                &issue,
            )
            .await?;
            Resolved {
                prompt: Some(linked.prompt),
                ..resolved(linked.source)
            }
        }
        SourceRequest::IssueLink { title, url } => Resolved {
            prompt: Some(title.clone()),
            ..resolved(Source::Issue {
                title,
                url,
                tracker: Tracker::Other,
            })
        },
    })
}

/// Reads pull request `number` for `project` through `shared`'s forge CLI,
/// resolving GitHub's repository from `root` and optional `repository`.
/// Returns its branch metadata or a typed CLI/read failure.
async fn source_pull_request(
    shared: &Arc<Shared>,
    root: &Path,
    repository: Option<&str>,
    project: ProjectId,
    number: u64,
) -> Result<gh::PullRequest, Failure> {
    Ok(
        if let Some(repo) = crate::forge::resolve(shared, project)
            && repo.forge == ensemblr_core::forge::Forge::Gitlab
        {
            let row = super::sources::gitlab_rows(
                shared,
                &repo,
                "merge_requests",
                Some(number),
                true,
                "",
            )
            .await?
            .into_iter()
            .find(|row| row.iid == number)
            .ok_or(Failure::InvalidRequest {
                field: "source.number".into(),
            })?;
            gh::PullRequest {
                number: row.iid,
                title: row.title,
                url: row.web_url,
                head_ref_name: row.source_branch,
                base_ref_name: row.target_branch,
                is_cross_repository: row.source_project_id != row.target_project_id
                    || row.source_project_id.is_none(),
            }
        } else {
            gh::pr_view(&shared.config, root, repository, number).await?
        },
    )
}

/// Resolves `number` on `forge` for `project`, authorizing `asked_repo` against
/// `shared`'s Backlog cache. Returns its linked issue or a typed refusal.
async fn resolve_gitlab_issue(
    shared: &Arc<Shared>,
    project: ProjectId,
    forge: ensemblr_core::forge::ForgeRepo,
    asked_repo: Option<&str>,
    number: u64,
) -> Result<Resolved, Failure> {
    let forge = match asked_repo {
        Some(asked)
            if crate::integrations::trackers::has_gitlab_issue(shared, project, asked, number) =>
        {
            let (host, path) = asked.split_once('/').ok_or(Failure::InvalidRequest {
                field: "source.repo".into(),
            })?;
            ensemblr_core::forge::ForgeRepo::new(ensemblr_core::forge::Forge::Gitlab, host, path)
        }
        Some(_) => {
            return Err(Failure::InvalidRequest {
                field: "source.repo".into(),
            });
        }
        None => forge,
    };
    let row = super::sources::gitlab_rows(shared, &forge, "issues", Some(number), true, "")
        .await?
        .into_iter()
        .find(|row| row.iid == number)
        .ok_or(Failure::InvalidRequest {
            field: "source.number".into(),
        })?;
    Ok(Resolved {
        prompt: Some(row.title.clone()),
        source: Source::Issue {
            title: row.title,
            url: row.web_url,
            tracker: Tracker::Gitlab { iid: row.iid },
        },
        base: None,
        label: None,
    })
}

/// Refuses `branch` when another worktree has it checked out, naming who
/// (ADR 0043 R2).
pub(super) fn refuse_held(
    shared: &Shared,
    branch: &BranchName,
    worktrees: &[WorktreeEntry],
    root: &Path,
) -> Result<(), Failure> {
    let ours: Vec<(PathBuf, WorkspaceId)> = shared
        .state
        .records()
        .workspaces
        .values()
        .map(|entry| {
            let path = std::fs::canonicalize(&entry.place.path)
                .unwrap_or_else(|_| entry.place.path.clone());
            (path, entry.workspace.id)
        })
        .collect();
    let find = |path: &Path| {
        ours.iter()
            .find(|(ours, _)| ours == path)
            .map(|(_, id)| *id)
    };
    let root = std::fs::canonicalize(root).unwrap_or_else(|_| root.to_owned());
    match branch::holder(branch, worktrees, &find, &root) {
        Some(holder) => Err(Failure::BranchCheckedOut {
            branch: branch.clone(),
            holder,
        }),
        None => Ok(()),
    }
}

/// What placing a new Workspace's branch depends on.
struct Placing<'a> {
    /// The Project's checkout.
    root: &'a Path,
    /// The remote.
    remote: &'a str,
    /// Every worktree of the repository.
    worktrees: &'a [WorktreeEntry],
    /// The layers, for the branch prefix.
    layers: &'a LayerData,
    /// The Base branch, which an adopted Workspace refreshes.
    base: Option<&'a BaseBranch>,
    /// What a cut forks from unless its source names a branch.
    fork_source: Option<&'a str>,
    /// The new Workspace's folder name, which a cut branch is named after.
    slug: &'a str,
}

/// The new Workspace's branch, and how `git worktree add` places it: an
/// adopted branch as git has it, after refreshing the base; a cut one
/// named after the folder, forked as [`fork_point`] says.
async fn place(
    shared: &Shared,
    plan: &BranchPlan,
    source: &Source,
    placing: &Placing<'_>,
    notices: &mut Vec<Notice>,
) -> Result<(BranchName, Placement), Failure> {
    let config = &shared.config;
    match plan {
        BranchPlan::Adopt { branch } => {
            if let Some(base) = placing.base {
                let base_name = base.bare(placing.remote).to_owned();
                let refreshed = base::refresh(
                    config,
                    placing.root,
                    placing.remote,
                    &base_name,
                    placing.worktrees,
                )
                .await?;
                notices.extend(refreshed.notices);
            }
            let facts = facts(config, placing, branch).await?;
            Ok((branch.clone(), branch::placement(plan, &facts, "")?))
        }
        BranchPlan::Cut { fork_from } => {
            let from = fork_from
                .as_deref()
                .or(placing.fork_source)
                .ok_or(Failure::BaseBranchMissing)?;
            let duplicate = matches!(
                source,
                Source::Branch {
                    duplicate: true,
                    ..
                }
            );
            let fork = fork_point(config, placing, from, duplicate, notices).await?;
            let name = naming::with_prefix(
                &workspaces::prefix(shared, placing.layers).await,
                placing.slug,
            );
            let branch = BranchName::new(name.clone())
                .map_err(|_| Failure::InvalidBranchName { branch: name })?;
            Ok((
                branch,
                branch::placement(plan, &BranchFacts::default(), &fork)?,
            ))
        }
    }
}

/// What git knows of an adopted `branch`, fetched first when only the
/// remote may have it.
async fn facts(
    config: &crate::config::Config,
    placing: &Placing<'_>,
    branch: &BranchName,
) -> Result<BranchFacts, Failure> {
    let (root, remote) = (placing.root, placing.remote);
    let local = base::exists(root, &format!("refs/heads/{branch}"))?;
    if !local {
        base::fetch_quietly(config, root, remote, branch.as_str()).await;
    }
    let tracking = base::exists(root, &format!("refs/remotes/{remote}/{branch}"))?;
    Ok(BranchFacts {
        local,
        remote_ref: tracking.then(|| format!("{remote}/{branch}")),
    })
}

/// Where a cut forks from `branch`: a duplicated branch's own tip;
/// otherwise the branch refreshed first.
async fn fork_point(
    config: &crate::config::Config,
    placing: &Placing<'_>,
    branch: &str,
    duplicate: bool,
    notices: &mut Vec<Notice>,
) -> Result<String, Failure> {
    let (root, remote) = (placing.root, placing.remote);
    let name = BranchName::new(branch).map_err(|_| Failure::InvalidBranchName {
        branch: branch.to_owned(),
    })?;
    let missing = || Failure::BranchNotFound {
        branch: name.clone(),
    };
    if duplicate {
        let tip = match base::resolve(root, &format!("refs/heads/{branch}"))? {
            Some(tip) => Some(tip),
            None => base::resolve(root, &format!("refs/remotes/{remote}/{branch}"))?,
        };
        return tip.ok_or_else(missing);
    }
    let refreshed = base::refresh(config, root, remote, branch, placing.worktrees).await?;
    notices.extend(refreshed.notices);
    refreshed.fork.ok_or_else(missing)
}

/// Returns the display name and its state for a validated explicit name,
/// adopted label, or allocated placeholder slug, in that order.
fn name_for(
    explicit: Option<WorkspaceName>,
    label: Option<&str>,
    placeholder: &str,
) -> Result<(WorkspaceName, NameState), Failure> {
    if let Some(name) = explicit {
        let raw = name.as_str().trim();
        let display = if raw.contains(['-', '_']) && !raw.contains(char::is_whitespace) {
            naming::display_name(raw).unwrap_or(name)
        } else {
            name
        };
        return Ok((display, NameState::default()));
    }
    if let Some(name) = label.and_then(naming::display_name) {
        return Ok((name, NameState::default()));
    }
    let name = naming::placeholder_name(placeholder).ok_or(Failure::Internal)?;
    Ok((
        name,
        NameState {
            placeholder: true,
            provisional: false,
            named: false,
        },
    ))
}

/// Records the new Workspace with its place and port, and adds it to the
/// records.
///
/// It holds [`PORT_CHOICE`] from choosing the port to recording it, so two
/// creations at once can't both choose one free block.
///
/// # Arguments
///
/// * `shared` - the daemon's state.
/// * `id` - the new Workspace.
/// * `event` - its `Created` event.
/// * `made` - the worktree it lives in.
/// * `worktree_settings` - the settings the worktree holds.
///
/// # Errors
///
/// [`Failure::UnknownProject`] when the Project is no longer in the records,
/// [`Failure::Internal`] when every port is taken or the event doesn't fold,
/// and a storage failure. Nothing is recorded then.
fn insert(
    shared: &Shared,
    id: WorkspaceId,
    event: &WorkspaceEvent,
    made: &Made,
    worktree_settings: ensemblr_core::settings::Parsed,
) -> Result<(), Failure> {
    let _choosing = crate::state::lock(&PORT_CHOICE);
    let ports = shared
        .state
        .records()
        .workspaces
        .values()
        .map(|entry| entry.place.port)
        .collect();
    let port = port::allocate(id, &shared.config.ports, &ports).ok_or_else(|| {
        tracing::error!("every Workspace port is taken");
        Failure::Internal
    })?;
    let place = WorkspacePlace {
        path: made.path.clone(),
        slug: made.slug.clone(),
        port,
    };
    let workspace = events::fold_workspace(None, id, event).ok_or(Failure::Internal)?;
    if !shared
        .state
        .records()
        .projects
        .contains_key(&workspace.project)
    {
        return Err(Failure::UnknownProject {
            project: workspace.project,
        });
    }
    shared
        .state
        .store()
        .record(events::WORKSPACE, id.uuid(), event, |sql| {
            store::put_workspace_place(sql, id, &place)
        })
        .map_err(|error| workspaces::internal(&error))?;
    shared.state.records().workspaces.insert(
        id,
        WorkspaceEntry {
            workspace,
            place,
            work: WorkState::Ready,
            setup: SetupState::NotRun,
            settings: worktree_settings,
            mark: None,
            archive: None,
        },
    );
    Ok(())
}

/// Takes [`PORT_CHOICE`] and chooses the port of `workspace`, an arrival by a
/// Move, among those of every other Workspace.
///
/// The caller holds the returned guard until the port is recorded in the
/// store and the records, so a creation or another arrival can't choose its
/// block in between.
///
/// # Errors
///
/// [`Failure::Internal`] when every port is taken.
pub(crate) fn choosing_port(
    shared: &Shared,
    workspace: WorkspaceId,
) -> Result<(MutexGuard<'static, ()>, u16), Failure> {
    let choosing = crate::state::lock(&PORT_CHOICE);
    let ports = shared
        .state
        .records()
        .workspaces
        .iter()
        .filter(|(id, _)| **id != workspace)
        .map(|(_, entry)| entry.place.port)
        .collect();
    let port = port::allocate(workspace, &shared.config.ports, &ports).ok_or_else(|| {
        tracing::error!("every Workspace port is taken");
        Failure::Internal
    })?;
    Ok((choosing, port))
}

/// Held while a new Workspace's port is chosen and recorded: the store
/// keeps ports unique, and with a hundred blocks in the default range two
/// creations at once could otherwise choose the same one, failing the
/// second.
static PORT_CHOICE: Mutex<()> = Mutex::new(());

/// Undoes a creation that failed after git ran: the worktree goes, and the
/// branch with it only if this creation cut it (ADR 0043 §6).
async fn roll_back(shared: &Shared, root: &Path, path: &Path, cut: Option<&BranchName>) {
    let config = &shared.config;
    if path.exists() {
        if let Err(failure) = cli::worktree_remove(config, root, path).await {
            tracing::warn!(%failure, "couldn't remove a half-made worktree");
        }
        workspaces::sweep(shared, path);
    }
    let _pruned = cli::worktree_prune(config, root).await;
    if let Some(branch) = cut
        && base::exists(root, &format!("refs/heads/{branch}")).unwrap_or(false)
        && let Err(failure) = cli::branch_delete(config, root, branch).await
    {
        tracing::warn!(%failure, %branch, "couldn't delete a half-made branch");
    }
}

/// Keeps `.context/` out of git without touching the repository's config:
/// a `.gitignore` inside it that ignores everything.
pub(super) fn write_context_ignore(worktree: &Path) -> std::io::Result<()> {
    use std::io::Write as _;
    // The branch may commit `.context` or its `.gitignore` as a link out of
    // the worktree: neither is followed.
    let context = crate::context_files::dir_inside(worktree, Path::new(".context"), 0o777)?;
    crate::context_files::create_nofollow(&context.join(".gitignore"))?.write_all(b"*\n")
}

fn io_failed(error: &std::io::Error, path: &Path) -> Failure {
    tracing::warn!(%error, path = %path.display(), "couldn't prepare a folder");
    Failure::Internal
}

/// Resolves `issue` as `account` through `shared` for repository `project` at `root`.
/// # Errors
/// Returns Tracker lookup failures or a repository claim refusal.
async fn resolve_kaneo(
    shared: &Arc<Shared>,
    project: ProjectId,
    root: &Path,
    account: ensemblr_core::integrations::KaneoAccountId,
    issue: &ensemblr_core::integrations::KaneoIssueId,
) -> Result<Resolved, Failure> {
    let claims = settings::read(root).settings.kaneo_projects;
    let linked =
        crate::integrations::trackers::kaneo_source(shared, project, &claims, account, issue)
            .await?;
    Ok(Resolved {
        source: linked.source,
        base: None,
        label: None,
        prompt: Some(linked.prompt),
    })
}

/// Wraps `source` without a provisional name, prompt or Base branch, returning the resolution.
fn unresolved_source(source: Source) -> Resolved {
    Resolved {
        source,
        base: None,
        label: None,
        prompt: None,
    }
}
