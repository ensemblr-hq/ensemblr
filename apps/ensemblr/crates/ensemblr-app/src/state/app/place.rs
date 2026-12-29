//! Where a new Workspace goes in a Fleet (ADR 0263): the repository's clone
//! on an Environment, cloned there first when it has none. The composer's
//! Environment picker and both New Workspace dialogs share it.

use std::collections::BTreeMap;
use std::sync::Arc;

use ensemblr_client::across::{self, AcrossError};
use ensemblr_client::{
    Client, ClientError, Failure, GhCommand, GlabCommand, ProjectInfo, SourceRequest,
    WorkspacesEvent,
};
use ensemblr_core::integrations::TrackerIssue;
use ensemblr_core::{EnvironmentId, ProjectId};
use gpui::{AppContext as _, Context, Task};
use tokio::sync::Mutex;

use super::{AppState, Feed};
use crate::model::environment_picker::{self, PickerFacts, environment_name};
use crate::model::project;
use crate::strings::{failures, integrations::trackers, picker as words};

/// A lock per destination and `origin`, so one repository is cloned to one
/// Environment once at a time and whoever comes second finds it there.
pub(super) type CloneLocks = BTreeMap<(EnvironmentId, String), Arc<Mutex<()>>>;

/// A repository as one Environment is asked for it, on the I/O runtime.
pub(super) struct Place {
    to: Client,
    /// The repository's clone there, when it has one.
    present: Option<ProjectId>,
    /// The repository's `origin` and the URL to clone it from.
    origin: Option<(String, String)>,
    lock: Arc<Mutex<()>>,
}

impl Place {
    /// Whether asking for the Project clones it.
    pub(super) const fn clones(&self) -> bool {
        self.present.is_none()
    }

    /// The Project's id there, cloning it first when it has none, with what
    /// the Environment said of it then, which its Store may not hold yet.
    /// The clone's lines go nowhere; the caller shows a spinner.
    ///
    /// # Errors
    ///
    /// [`AcrossError::NoRemote`] with no `origin` to clone from, else as
    /// [`across::ensure_project`].
    pub(super) async fn project(self) -> Result<(ProjectId, Option<ProjectInfo>), AcrossError> {
        if let Some(id) = self.present {
            return Ok((id, None));
        }
        let (origin, url) = self.origin.ok_or(AcrossError::NoRemote)?;
        let _one = self.lock.lock().await;
        let info = across::ensure_project(&self.to, &origin, &url, |_| {}).await?;
        Ok((info.id, Some(info)))
    }
}

/// Whether `error` is a clone that failed in git or the forge's CLI.
const fn unreachable_repository(error: &AcrossError) -> bool {
    matches!(
        error,
        AcrossError::Client(ClientError::Daemon(
            Failure::GitFailed { .. }
                | Failure::GhFailed {
                    command: GhCommand::RepoClone,
                    ..
                }
                | Failure::GlabFailed {
                    command: GlabCommand::RepoClone,
                    ..
                }
        ))
    )
}

/// What an [`AcrossError`] met on the way to `machine` says to the user.
pub(super) fn why(error: &AcrossError, machine: &str) -> String {
    match error {
        AcrossError::Touched => words::TOUCHED.get().to_owned(),
        AcrossError::NoRemote => words::NO_REMOTE.get().to_owned(),
        AcrossError::NotSignedIn => trackers::issue_not_signed_in(machine),
        AcrossError::Client(error) => failures::of(error),
    }
}

impl AppState {
    /// The name of `env`'s Machine, as a sentence says it.
    pub(crate) fn machine_name(&self, env: EnvironmentId) -> String {
        environment_name(&self.environments, env)
    }

    /// What `to` makes a Workspace from for `issue`
    /// ([`across::issue_source`]), asked before anything is cloned there.
    ///
    /// # Errors
    ///
    /// The task's: the words of why `to` gives none, among them that it isn't
    /// signed in to the issue's account.
    pub(crate) fn issue_source_on(
        &self,
        to: EnvironmentId,
        issue: &TrackerIssue,
        cx: &mut Context<'_, Self>,
    ) -> Task<Result<SourceRequest, String>> {
        let machine = self.machine_name(to);
        let lost = || AcrossError::Client(ClientError::Disconnected);
        let (Some(client), Some(io)) = (self.client_for(to).cloned(), self.io.clone()) else {
            return Task::ready(Err(why(&lost(), &machine)));
        };
        let issue = issue.clone();
        let asked = io.run(async move { across::issue_source(&client, &issue, false, None).await });
        cx.background_spawn(async move {
            asked
                .await
                .unwrap_or(Err(ClientError::Disconnected))
                .map_err(AcrossError::Client)
                .and_then(|source| source.ok_or(AcrossError::NotSignedIn))
                .map_err(|error| why(&error, &machine))
        })
    }

    /// Why the repository couldn't be cloned to `env`, for a New Workspace
    /// dialog to say in place. A clone git or a forge CLI gave up on says to
    /// check `env` can reach the repository; its own output is in no log the
    /// user sees.
    pub(crate) fn clone_failed(&self, env: EnvironmentId, error: &AcrossError) -> String {
        let machine = self.machine_name(env);
        if unreachable_repository(error) {
            return words::clone_unreachable(&machine);
        }
        ensemblr_lang::join_sentences(&[words::CLONE_FAILED.get(), &why(error, &machine)])
    }

    /// The clone of `project`'s repository on the Environment `env`:
    /// `project` itself when it is there, `None` when `env` has none.
    pub(crate) fn clone_on(&self, project: ProjectId, env: EnvironmentId) -> Option<ProjectId> {
        if self.project_key(project).env == env {
            return Some(project);
        }
        let copy = self.connected_copy(project)?;
        project::merge(self.project_stores())
            .into_iter()
            .find(|held| held.holds(copy))?
            .clone_in(env)
            .map(|clone| clone.id)
    }

    /// The clone a New Workspace dialog that lists `project` and makes on
    /// `machine` moves to once the Machine that listed it has dropped out:
    /// `machine`'s own, else a connected copy. `None` while `project` is
    /// listed, and when no copy is connected.
    pub(crate) fn listing_after_drop(
        &self,
        project: ProjectId,
        machine: EnvironmentId,
    ) -> Option<ProjectId> {
        let copy = self
            .connected_copy(project)
            .filter(|copy| *copy != project)?;
        Some(self.clone_on(copy, machine).unwrap_or(copy))
    }

    /// The `origin` of `project`'s repository and the URL to clone it from,
    /// `None` when it has no remote.
    fn origin_of(&self, project: ProjectId) -> Option<(String, String)> {
        let copy = self.connected_copy(project).unwrap_or(project);
        let info = self.retained_project(copy)?;
        info.origin
            .clone()
            .zip(info.origin_url.clone())
            .filter(|(origin, url)| !origin.is_empty() && !url.is_empty())
    }

    /// The Machines a New Workspace of `project`'s repository can be made
    /// on, `chosen` marked, in the composer's picker's states. `None` while
    /// the app has only one Environment or no connected one holds the
    /// repository.
    pub(crate) fn machines(
        &self,
        project: ProjectId,
        chosen: EnvironmentId,
    ) -> Option<PickerFacts> {
        let copy = self.connected_copy(project)?;
        let held = project::merge(self.project_stores())
            .into_iter()
            .find(|held| held.holds(copy))?;
        environment_picker::picker(
            &self.environments,
            &held,
            chosen,
            self.origin_of(project).is_some(),
            false,
            None,
        )
    }

    /// The clone a New Workspace dialog lists from once the repository of
    /// `project` is chosen, and whether the chosen `machine` stays: it does
    /// when it holds the repository or can clone it. Without one the dialog
    /// lists `default`'s clone when it holds one, else the first.
    pub(crate) fn listing_for(
        &self,
        project: ProjectId,
        machine: Option<EnvironmentId>,
        default: EnvironmentId,
    ) -> (ProjectId, Option<EnvironmentId>) {
        let Some(held) = project::merge(self.project_stores())
            .into_iter()
            .find(|held| held.holds(project))
        else {
            return (project, machine);
        };
        if let Some(clone) = machine.and_then(|env| held.clone_in(env)) {
            return (clone.id, machine);
        }
        let listing = held
            .clone_in(default)
            .map_or_else(|| held.rep(), |clone| clone.id);
        (
            listing,
            machine.filter(|_| self.origin_of(listing).is_some()),
        )
    }

    /// What asking the Environment `to` for `project`'s repository takes,
    /// `None` while it or the I/O runtime can't be reached.
    pub(super) fn place(&mut self, project: ProjectId, to: EnvironmentId) -> Option<Place> {
        let client = self.client_for(to)?.clone();
        let present = self.clone_on(project, to);
        let origin = self.origin_of(project);
        let repository = origin.as_ref().map(|(origin, _)| origin.clone());
        let lock = Arc::clone(
            self.clone_locks
                .entry((to, repository.unwrap_or_default()))
                .or_default(),
        );
        Some(Place {
            to: client,
            present,
            origin,
            lock,
        })
    }

    /// The Project of `project`'s repository on `to`, cloned there first
    /// when it has none. A clone's Project is folded into that Environment's
    /// Store, so what is asked about it next reaches that Environment.
    ///
    /// # Errors
    ///
    /// The task's: as [`Place::project`], or that `to` can't be reached.
    pub(crate) fn project_on(
        &mut self,
        project: ProjectId,
        to: EnvironmentId,
        cx: &mut Context<'_, Self>,
    ) -> Task<Result<ProjectId, AcrossError>> {
        let lost = || AcrossError::Client(ClientError::Disconnected);
        let (Some(place), Some(io)) = (self.place(project, to), self.io.clone()) else {
            return Task::ready(Err(lost()));
        };
        let asked = io.run(place.project());
        cx.spawn(async move |this, cx| {
            let (id, cloned) = asked.await.unwrap_or_else(|| Err(lost()))?;
            if let Some(info) = cloned {
                let _gone = this.update(cx, |app, cx| {
                    if let Some(slot) = app.environments.slot_of(to) {
                        let event = WorkspacesEvent::ProjectChanged(info);
                        app.receive_from(slot, Feed::Event(event), cx);
                    }
                });
            }
            Ok(id)
        })
    }
}

#[cfg(test)]
mod tests {
    use ensemblr_client::{ClientError, Failure, GitCommand};

    use super::AcrossError;
    use crate::state::app::AppState;

    #[test]
    fn a_clone_git_gave_up_on_says_what_to_check_on_the_machine() {
        let app = AppState::two_environments();
        let env = ensemblr_core::EnvironmentId::from_uuid(uuid::Uuid::from_u128(2));
        let error = AcrossError::Client(ClientError::Daemon(Failure::GitFailed {
            command: GitCommand::Fetch,
            status: Some(128),
        }));

        assert_eq!(
            app.clone_failed(env, &error),
            crate::strings::picker::clone_unreachable("Studio")
        );
    }
}
