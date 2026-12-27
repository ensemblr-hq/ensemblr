//! Removing a repository from every computer the app is connected to
//! (ADR 0286). The app shows every clone of one `origin` as one row, so they
//! go together, each by a request to its own computer.

use ensemblr_client::{Client, ClientError, Failure};
use ensemblr_core::{Lifecycle, ProjectId};
use gpui::{AnyWindowHandle, Context, Task};

use super::{Answer, AppState};
use crate::model::environment::Reach;
use crate::model::environment_picker::environment_name;
use crate::model::project::{self, AppProject, ProjectKey};
use crate::state::environments::list::name_of;
use crate::strings::{create_from as from, failures};

/// A repository about to be removed, as the dialog tells it.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Removal {
    /// What its row is, by which its clones are found again on confirm.
    pub(crate) repository: ProjectKey,
    /// How many clones of it the connected computers hold.
    pub(crate) clones: usize,
    /// Its live Workspaces, over every clone.
    pub(crate) live: usize,
    /// Its archived ones.
    pub(crate) archived: usize,
    /// The archived ones that are locked.
    pub(crate) locked: usize,
    /// The computers with a clone of it.
    pub(crate) machines: Vec<String>,
    /// Those with a live Workspace of it.
    pub(crate) live_on: Vec<String>,
    /// Those with a locked one.
    pub(crate) locked_on: Vec<String>,
    /// Computers that can't be reached now, so a clone there stays. Empty for
    /// a repository with no `origin`, which is only where it is.
    pub(crate) unreachable: Vec<String>,
}

impl AppState {
    /// What removing the repository of `project` takes with it.
    ///
    /// # Arguments
    ///
    /// * `project` - one clone of the repository.
    ///
    /// # Returns
    ///
    /// The counts and the computers' names; `None` when no connected computer
    /// holds `project`.
    pub(crate) fn removal(&self, project: ProjectId) -> Option<Removal> {
        let stores = self.project_stores();
        let AppProject { key, clones, .. } = project::merge(stores.iter().copied())
            .into_iter()
            .find(|held| held.holds(project))?;
        let mut removal = Removal {
            repository: key,
            clones: clones.len(),
            live: 0,
            archived: 0,
            locked: 0,
            machines: Vec::new(),
            live_on: Vec::new(),
            locked_on: Vec::new(),
            unreachable: Vec::new(),
        };
        for clone in clones {
            let name = environment_name(&self.environments, clone.env);
            push_once(&mut removal.machines, &name);
            let workspaces = stores
                .iter()
                .filter(|(env, _)| *env == clone.env)
                .flat_map(|(_, store)| store.workspaces())
                .filter(|workspace| workspace.project == clone.id);
            for workspace in workspaces {
                if workspace.lifecycle == Lifecycle::Live {
                    removal.live += 1;
                    push_once(&mut removal.live_on, &name);
                    continue;
                }
                removal.archived += 1;
                if workspace.locked {
                    removal.locked += 1;
                    push_once(&mut removal.locked_on, &name);
                }
            }
        }
        if matches!(removal.repository, ProjectKey::Origin(_)) {
            removal.unreachable = self
                .environments
                .others
                .iter()
                .filter(|conn| conn.duplicate_of.is_none() && !conn.is_ready())
                .filter(|conn| conn.reach != Reach::Removed)
                .map(name_of)
                .collect();
        }
        Some(removal)
    }

    /// Asks each connected computer to forget its clones of `repository`, as
    /// the Stores hold them now; their files stay. A computer that refuses or
    /// fails keeps its clone, the others still go, and one toast says which
    /// kept it and why.
    ///
    /// # Arguments
    ///
    /// * `repository` - the row being removed.
    /// * `window` - where the toast is said.
    /// * `cx` - the app's context.
    ///
    /// # Returns
    ///
    /// What the toast says, a line for each clone that was kept; empty when
    /// all went.
    pub(crate) fn remove_repository(
        &self,
        repository: &ProjectKey,
        window: Option<AnyWindowHandle>,
        cx: &mut Context<'_, Self>,
    ) -> Task<Vec<String>> {
        let clones = project::merge(self.project_stores())
            .into_iter()
            .find(|held| held.key == *repository)
            .map(|held| held.clones)
            .unwrap_or_default();
        let asked: Vec<_> = clones
            .into_iter()
            .map(|clone| {
                let machine = environment_name(&self.environments, clone.env);
                let answer = self.answer_in(
                    clone.env,
                    move |client| forget(client, clone.id),
                    window,
                    cx,
                );
                (machine, answer)
            })
            .collect();
        cx.spawn(async move |_, cx| {
            let mut kept = Vec::new();
            for (machine, answer) in asked {
                if let Err(error) = answer.await {
                    kept.push(from::delete_kept(&machine, &failures::of(&error)));
                }
            }
            if let Some(window) = window
                && !kept.is_empty()
            {
                let said = kept.join("\n");
                cx.update(|cx| crate::state::toast::error(window, said, cx));
            }
            kept
        })
    }
}

/// Asks `client`'s daemon to forget `project`. One that no longer has it
/// counts as done.
///
/// # Arguments
///
/// * `client` - the computer's daemon.
/// * `project` - its clone's id there.
///
/// # Returns
///
/// An answer that changes no Workspace.
///
/// # Errors
///
/// The daemon's refusal, or why it couldn't be asked.
async fn forget(client: Client, project: ProjectId) -> Result<Answer, ClientError> {
    match client.remove_project(project).await {
        Ok(()) | Err(ClientError::Daemon(Failure::UnknownProject { .. })) => Ok((None, Vec::new())),
        Err(error) => Err(error),
    }
}

/// Adds `name` to `names` unless it is there.
///
/// # Arguments
///
/// * `names` - the names so far.
/// * `name` - the one to add.
fn push_once(names: &mut Vec<String>, name: &str) {
    if !names.iter().any(|held| held == name) {
        names.push(name.to_owned());
    }
}
