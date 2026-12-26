//! Naming a Workspace: a user rename, which renames only a branch the
//! Workspace cut (ADR 0043 §6), the provisional name from the first prompt
//! (Ensemblr 0.2 ADR 0050) and then from its generated title, both a few
//! words long (ADR 0152), an agent's branch name (phase 6's
//! `SetBranchName`), its pin, and its Base branch. Its Board column is
//! `board`'s.

use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use ensemblr_core::branch::{self, BranchRename};
use ensemblr_core::events::{self, NamedBy, WorkspaceEvent};
use ensemblr_core::{
    BaseBranch, BranchName, Lifecycle, NameState, Ownership, Source, Workspace, WorkspaceId,
    WorkspaceName, layers, naming,
};
use ensemblr_event::Subject;
use ensemblr_protocol::{Failure, Notice, Response};

use super::base;
use crate::git::cli;
use crate::review;
use crate::settings;
use crate::shared::Shared;
use crate::workspaces;

/// Repairs branch-derived names in `shared` before publishing its Workspaces.
pub(crate) fn repair_at_start(shared: &Shared) {
    let repairs: Vec<_> = shared
        .state
        .records()
        .workspaces
        .values()
        .filter_map(|entry| {
            let workspace = &entry.workspace;
            legacy_name_event(workspace).map(|event| (workspace.id, event))
        })
        .collect();
    for (workspace, event) in repairs {
        if let Err(failure) = repair_name(shared, workspace, &event) {
            tracing::warn!(%workspace, %failure, "couldn't repair the Workspace name");
        }
    }
}

/// Returns a name-only event for a live local `workspace` with a legacy
/// slug-style name or an old display name from its adopted source branch.
fn legacy_name_event(workspace: &Workspace) -> Option<WorkspaceEvent> {
    if workspace.lifecycle != Lifecycle::Live
        || workspace.moved_to.is_some()
        || workspace.naming.placeholder
        || naming::is_composer_title(workspace.name.as_str())
    {
        return None;
    }
    let source = repair_source(workspace)?;
    let name = naming::display_name(source).filter(|name| name != &workspace.name)?;
    let by = named_by(workspace.naming)?;
    Some(WorkspaceEvent::Named {
        name: Some(name),
        branch: None,
        by,
    })
}

/// Returns the text to repair `workspace`'s name from, or `None` when its
/// name does not match a legacy branch-derived form.
fn repair_source(workspace: &Workspace) -> Option<&str> {
    let label = workspace.name.as_str();
    let adopted_branch = match (workspace.ownership, &workspace.source) {
        (
            Ownership::Adopted,
            Source::Branch {
                name,
                duplicate: false,
            },
        ) => Some(name.as_str()),
        _ => None,
    };
    let branch = adopted_branch.unwrap_or(workspace.branch.as_str());
    let last = branch.rsplit('/').next()?;
    let has_separator = label.contains(['-', '_']);
    let slug_like = has_separator && !label.contains(char::is_whitespace);
    if adopted_branch.is_some()
        && has_separator
        && branch.contains('/')
        && naming::display_name(&branch.replace('/', " ")).as_ref() == Some(&workspace.name)
    {
        Some(last)
    } else if slug_like && (workspace.ownership == Ownership::Cut || label == last) {
        Some(label)
    } else {
        None
    }
}

/// Returns who named a Workspace from `naming`, or `None` for an invalid state.
const fn named_by(naming: NameState) -> Option<NamedBy> {
    match (naming.named, naming.provisional) {
        (true, false) => Some(NamedBy::Agent),
        (false, true) => Some(NamedBy::Provisional),
        (false, false) => Some(NamedBy::User),
        (true, true) => None,
    }
}

/// Records a name-only `event` for `workspace` in `shared` if its history
/// is readable and contains no user naming event with a name.
fn repair_name(
    shared: &Shared,
    workspace: WorkspaceId,
    event: &WorkspaceEvent,
) -> Result<(), Failure> {
    let history = shared
        .state
        .store()
        .subject_events(Subject {
            kind: events::WORKSPACE,
            id: workspace.uuid(),
        })
        .map_err(|error| workspaces::internal(&error))?;
    for previous in history {
        let previous = serde_json::from_str::<WorkspaceEvent>(&previous.payload)
            .map_err(|error| workspaces::internal(&error))?;
        if matches!(
            previous,
            WorkspaceEvent::Named {
                name: Some(_),
                by: NamedBy::User,
                ..
            }
        ) {
            return Ok(());
        }
    }
    workspaces::record(shared, workspace, event, |_| Ok(()))
}

/// The Workspace's record and its Project's checkout.
pub(super) fn current(
    shared: &Shared,
    workspace: WorkspaceId,
) -> Result<(Workspace, PathBuf), Failure> {
    let records = shared.state.records();
    let entry = records
        .workspaces
        .get(&workspace)
        .ok_or(Failure::UnknownWorkspace { workspace })?;
    let root = records
        .projects
        .get(&entry.workspace.project)
        .map(|project| project.place.path.clone())
        .ok_or(Failure::UnknownProject {
            project: entry.workspace.project,
        })?;
    Ok((entry.workspace.clone(), root))
}

/// A branch name for `slug` under the Workspace's prefix, not taken by
/// any other branch; `None` when it comes to the branch the Workspace has,
/// so retyping a name with the same slug (Dvorak as Dvořák) keeps it.
async fn derive_branch(
    shared: &Shared,
    workspace: &Workspace,
    root: &std::path::Path,
    slug: &str,
) -> Result<Option<BranchName>, Failure> {
    let layers = settings::workspace_layers(shared, workspace.id)?;
    let prefix = workspaces::prefix(shared, &layers).await;
    if naming::with_prefix(&prefix, slug) == workspace.branch.as_str() {
        return Ok(None);
    }
    let mut taken = workspaces::taken(shared, workspace.project, root, None)?;
    taken.branches.remove(workspace.branch.as_str());
    let name = naming::with_prefix(&prefix, &naming::allocate(slug, &taken));
    Ok(BranchName::new(name)
        .ok()
        .filter(|name| *name != workspace.branch))
}

/// Renames `current`'s branch in the repository at `root` to `new`, if any,
/// unless a branch of that name exists, and records `event`, both under the
/// Project's lock. A failed write renames the branch back, so git and the
/// record keep agreeing; a rename that can't be undone is logged.
///
/// # Errors
///
/// A taken branch name, a git failure or a failed write.
async fn rename_and_record(
    shared: &Shared,
    current: &Workspace,
    root: &std::path::Path,
    new: Option<&BranchName>,
    event: &WorkspaceEvent,
) -> Result<(), Failure> {
    let git_lock = shared.state.project_lock(current.project);
    let _held = git_lock.lock().await;
    if let Some(new) = new {
        if base::exists(root, &format!("refs/heads/{new}"))? {
            return Err(Failure::BranchExists {
                branch: new.clone(),
            });
        }
        cli::branch_rename(&shared.config, root, &current.branch, new).await?;
        #[cfg(test)]
        workspaces::pause::pause_for_test(shared, workspaces::pause::PauseAt::BranchRenamed).await;
    }
    let recorded = workspaces::record(shared, current.id, event, |_| Ok(()));
    if recorded.is_err()
        && let Some(new) = new
        && let Err(failure) = cli::branch_rename(&shared.config, root, new, &current.branch).await
    {
        tracing::error!(%failure, workspace = %current.id, branch = %new, "couldn't undo the branch rename");
    }
    if new.is_some() {
        branch_moved(shared, current.id);
    }
    recorded
}

/// Tells the watcher the Workspace's branch moved.
pub(super) fn branch_moved(shared: &Shared, workspace: WorkspaceId) {
    if let Ok(git) = workspaces::git(shared, workspace) {
        shared.live.worktree_changed(workspace, Some(&git));
    }
}

/// A rename as asked: the new name and the explicit branch, validated.
fn asked(
    name: Option<String>,
    branch: Option<String>,
) -> Result<(Option<WorkspaceName>, Option<BranchName>), Failure> {
    let name = name
        .map(WorkspaceName::new)
        .transpose()
        .map_err(|problem| Failure::InvalidName { problem })?;
    let branch = branch
        .map(|branch| {
            BranchName::new(branch.clone()).map_err(|_| Failure::InvalidBranchName { branch })
        })
        .transpose()?;
    Ok((name, branch))
}

/// What a user rename does to the branch: an explicit branch as asked, or
/// one derived from the new name; `None` when it stays (ADR 0043 §6).
async fn new_branch(
    shared: &Shared,
    (current, root): (&Workspace, &std::path::Path),
    name: Option<&WorkspaceName>,
    explicit: Option<BranchName>,
) -> Result<Option<BranchName>, Failure> {
    let asked = match (explicit, name) {
        (Some(branch), _) => Some(BranchRename::Explicit(branch)),
        (None, Some(name)) => match naming::slug(name.as_str()) {
            Some(slug) => derive_branch(shared, current, root, &slug)
                .await?
                .map(BranchRename::Derived),
            None => None,
        },
        (None, None) => None,
    };
    let renamed = match asked {
        Some(asked) => branch::rename_branch(current, asked)?,
        None => None,
    };
    Ok(renamed.filter(|branch| *branch != current.branch))
}

/// `RenameWorkspace`: a user rename. It makes the name the user's, so
/// nothing renames the Workspace automatically again. In `shared`, rename
/// `workspace` using the typed `name` verbatim. An explicit `branch` alone
/// can supply a readable name if the user enabled that setting. Returns
/// the Workspace response or a validation, Git or store failure.
pub(crate) async fn rename(
    shared: &Arc<Shared>,
    workspace: WorkspaceId,
    name: Option<String>,
    branch: Option<String>,
) -> Result<Response, Failure> {
    let _held = shared.state.workspace_lock(workspace)?;
    let (current, root) = current(shared, workspace)?;
    let (mut name, explicit) = asked(name, branch)?;
    if name.is_none() && explicit.is_none() {
        return workspaces::answer(shared, workspace, Vec::new());
    }
    let explicitly = explicit.is_some();
    let new_branch = new_branch(shared, (&current, &root), name.as_ref(), explicit).await?;
    if let Some(new_branch) = &new_branch {
        let follows = shared.state.user_config().git.rename_workspace_on_branch;
        if name.is_none() && explicitly && follows {
            name = new_branch
                .as_str()
                .rsplit('/')
                .next()
                .and_then(naming::display_name);
        }
    }
    let event = WorkspaceEvent::Named {
        name,
        branch: new_branch.clone(),
        by: NamedBy::User,
    };
    rename_and_record(shared, &current, &root, new_branch.as_ref(), &event).await?;
    workspaces::answer(shared, workspace, Vec::new())
}

/// `ProposeName`.
pub(crate) async fn propose_name(
    shared: &Arc<Shared>,
    workspace: WorkspaceId,
    prompt: &str,
) -> Result<Response, Failure> {
    let _held = shared.state.workspace_lock(workspace)?;
    let notices = provisional(shared, workspace, prompt).await?;
    workspaces::answer(shared, workspace, notices)
}

/// Names `workspace` from `prompt`, with no model involved, while it still
/// carries its placeholder and cut its branch: its name and its branch
/// both take a few words of the prompt (ADR 0152), and an agent may still
/// name it. Otherwise it keeps its name, with [`Notice::NameKept`]. The
/// caller holds the Workspace's lock, so two namers can't race.
pub(super) async fn provisional(
    shared: &Shared,
    workspace: WorkspaceId,
    prompt: &str,
) -> Result<Vec<Notice>, Failure> {
    let (current, root) = current(shared, workspace)?;
    if !naming::may_name_provisionally(&current) {
        return Ok(vec![Notice::NameKept]);
    }
    let Some(brief) = naming::brief(prompt) else {
        return Ok(vec![Notice::NameKept]);
    };
    name_briefly(shared, &current, &root, brief).await?;
    Ok(Vec::new())
}

/// How often [`retitle`] tries a Workspace another operation holds, and
/// how long it waits between tries.
const RETITLE_TRIES: u32 = 30;
const RETITLE_PAUSE: Duration = Duration::from_millis(100);

/// Names `workspace` again from `title`, its first Session's generated
/// title (ADR 0152), unless the user or an agent named it meanwhile, or
/// its branch was pushed: the title can come a minute or two late. The
/// title can land while the first message's naming holds the Workspace,
/// so a busy Workspace is tried again for a few seconds.
pub(crate) async fn retitle(
    shared: &Arc<Shared>,
    workspace: WorkspaceId,
    title: &str,
) -> Result<(), Failure> {
    let mut tries = 1;
    let _held = loop {
        match shared.state.workspace_lock(workspace) {
            Err(Failure::WorkspaceBusy { .. }) if tries < RETITLE_TRIES => {
                tries += 1;
                tokio::time::sleep(RETITLE_PAUSE).await;
            }
            held => break held?,
        }
    };
    let (current, root) = current(shared, workspace)?;
    if !naming::may_name(&current)
        || cli::has_upstream(&shared.config, &root, current.branch.as_str()).await?
    {
        return Ok(());
    }
    if let Some(brief) = naming::brief(title) {
        name_briefly(shared, &current, &root, brief).await?;
    }
    Ok(())
}

/// Gives `current` the automatic name `brief`, and its cut branch the
/// same words; an agent may still name it after.
async fn name_briefly(
    shared: &Shared,
    current: &Workspace,
    root: &std::path::Path,
    brief: naming::Brief,
) -> Result<(), Failure> {
    let new_branch = match derive_branch(shared, current, root, &brief.slug).await? {
        Some(derived) => branch::rename_branch(current, BranchRename::Derived(derived))?,
        None => None,
    };
    if new_branch.is_none() && brief.name == current.name {
        return Ok(());
    }
    let event = WorkspaceEvent::Named {
        name: Some(brief.name),
        branch: new_branch.clone(),
        by: NamedBy::Provisional,
    };
    rename_and_record(shared, current, root, new_branch.as_ref(), &event).await
}

/// Records the event `change` makes of the Workspace's record, if any,
/// and answers.
pub(super) fn change(
    shared: &Shared,
    workspace: WorkspaceId,
    change: impl FnOnce(&Workspace) -> Option<WorkspaceEvent>,
) -> Result<Response, Failure> {
    let _held = shared.state.workspace_lock(workspace)?;
    let (current, _) = current(shared, workspace)?;
    if let Some(event) = change(&current) {
        workspaces::record(shared, workspace, &event, |_| Ok(()))?;
    }
    workspaces::answer(shared, workspace, Vec::new())
}

/// `SetBranchName`: names the branch as an agent would, through
/// `ensemblr_core::branch::rename_branch` gated by its `may_name`;
/// `not_nameable` once the user renamed the Workspace (phase 6, spec 11).
///
/// In `shared`, the branch of `workspace` takes `name` under its configured
/// prefix. The Workspace shows the last segment of the proposal as words.
/// Returns the Workspace response or a naming, Git or store failure.
pub(crate) async fn set_branch_name(
    shared: &Arc<Shared>,
    workspace: WorkspaceId,
    name: String,
) -> Result<Response, Failure> {
    let _held = shared.state.workspace_lock(workspace)?;
    let (current, root) = current(shared, workspace)?;
    if !naming::may_name(&current) {
        return Err(Failure::NotNameable);
    }
    let asked =
        BranchName::new(name.trim()).map_err(|_| Failure::InvalidBranchName { branch: name })?;
    let layers = settings::workspace_layers(shared, workspace)?;
    let prefix = workspaces::prefix(shared, &layers).await;
    let prefixed = if asked.as_str().starts_with(&prefix) {
        asked.clone()
    } else {
        let name = naming::with_prefix(&prefix, asked.as_str());
        BranchName::new(name.clone()).map_err(|_| Failure::InvalidBranchName { branch: name })?
    };
    let new_branch = branch::rename_branch(&current, BranchRename::Explicit(prefixed))?;
    let event = WorkspaceEvent::Named {
        name: asked
            .as_str()
            .rsplit('/')
            .next()
            .and_then(naming::display_name),
        branch: new_branch.clone(),
        by: NamedBy::Agent,
    };
    rename_and_record(shared, &current, &root, new_branch.as_ref(), &event).await?;
    workspaces::answer(shared, workspace, Vec::new())
}

/// `SetPinned`.
pub(crate) fn set_pinned(
    shared: &Arc<Shared>,
    workspace: WorkspaceId,
    pinned: bool,
) -> Result<Response, Failure> {
    change(shared, workspace, |current| {
        (current.pinned != pinned).then_some(WorkspaceEvent::PinChanged { pinned })
    })
}

/// `SetBase`: the Workspace's Base branch, as given, once it is there
/// locally or on the remote. The worktree stays as it is; the watcher
/// reopens on the new base, so the diff and the change stats follow it.
/// An open pull request is retargeted first, so it merges where the
/// Workspace says; when GitHub refuses, the base stays as it was.
pub(crate) async fn set_base(
    shared: &Arc<Shared>,
    workspace: WorkspaceId,
    asked: &str,
) -> Result<Response, Failure> {
    let invalid = || Failure::InvalidBranchName {
        branch: asked.to_owned(),
    };
    let base = BaseBranch::new(asked.trim()).map_err(|_| invalid())?;
    let _held = shared.state.workspace_lock(workspace)?;
    let (current, root) = current(shared, workspace)?;
    let remote = layers::remote(&settings::workspace_layers(shared, workspace)?.layers());
    let short = base.bare(&remote);
    if short == branch::bare(current.branch.as_str(), &remote) {
        return Err(invalid());
    }
    let found = base::exists(&root, &format!("refs/heads/{short}"))?
        || base::exists(&root, &format!("refs/remotes/{remote}/{short}"))?;
    if !found {
        return Err(BranchName::new(short)
            .map_or_else(|_| invalid(), |branch| Failure::BranchNotFound { branch }));
    }
    if current.base.as_ref().map(|known| known.bare(&remote)) != Some(short) {
        review::retarget(shared, workspace, short).await?;
        let event = WorkspaceEvent::BaseChanged { base: Some(base) };
        workspaces::record(shared, workspace, &event, |_| Ok(()))?;
        branch_moved(shared, workspace);
    }
    workspaces::answer(shared, workspace, Vec::new())
}
