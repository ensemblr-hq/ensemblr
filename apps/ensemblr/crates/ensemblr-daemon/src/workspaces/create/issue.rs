//! A Workspace made from an issue its caller has read already: issue pickup's
//! way in (ADR 0275). It asks no tracker again and reads no scope from the
//! checkout, and it gives way to a Workspace that holds the issue.

use std::sync::Arc;

use ensemblr_core::settings::RepoSettings;
use ensemblr_core::{ProjectId, Source, WorkspaceId, layers};
use ensemblr_protocol::Failure;

use super::{Holder, finish, make, planned, project_place, resolve};
use crate::settings;
use crate::shared::Shared;
use crate::workspaces::base;

/// A Workspace to make from an issue.
pub(crate) struct IssueWorkspace<'a> {
    /// The id the caller picked.
    pub(crate) id: WorkspaceId,
    /// Its Project.
    pub(crate) project: ProjectId,
    /// The `Source::Issue` it records.
    pub(crate) source: Source,
    /// What names it and its branch provisionally. Git quotes a branch it
    /// can't rename to, which is logged, so this holds nothing of the title.
    pub(crate) name_from: String,
    /// The committed settings that name its remote and its Base branch: the
    /// verified ones, never the checkout's.
    pub(crate) committed: &'a RepoSettings,
    /// The Workspace that holds the issue already, if one does.
    pub(crate) holder: Holder<'a>,
}

/// Why no Workspace was made.
#[derive(Debug)]
pub(crate) enum Unmade {
    /// This Workspace holds the issue.
    Taken(WorkspaceId),
    /// Making it failed.
    Failed(Failure),
    /// The caller's admission turned it away as it was to be recorded.
    Refused,
    /// Whether a Workspace holds the issue couldn't be told.
    Unsure,
}

impl Unmade {
    /// The failure of a creation that asked no holder, so was never taken.
    pub(super) fn failure(self) -> Failure {
        match self {
            Self::Failed(failure) => failure,
            Self::Taken(_) | Self::Refused | Self::Unsure => Failure::Internal,
        }
    }
}

impl From<Failure> for Unmade {
    /// A failure met while making it.
    fn from(failure: Failure) -> Self {
        Self::Failed(failure)
    }
}

/// Makes `new` as any Workspace is made. Its holder is asked before git runs,
/// under the Project's lock, and again where the Workspace is recorded.
///
/// # Arguments
///
/// * `shared` - the daemon's state.
/// * `new` - the Workspace to make.
/// * `admit` - awaited once git is done and before the Workspace is recorded;
///   what it answers is held until the record is written.
///
/// # Errors
///
/// [`Unmade::Taken`] when a Workspace holds the issue, [`Unmade::Unsure`] when
/// `holder` can't tell, [`Unmade::Failed`] when the creation fails, else
/// `admit`'s; nothing is left of it then.
pub(crate) async fn create_for_issue<G>(
    shared: &Arc<Shared>,
    new: IssueWorkspace<'_>,
    admit: impl Future<Output = Result<G, Unmade>>,
) -> Result<(), Unmade> {
    let IssueWorkspace {
        id,
        project,
        source,
        name_from,
        committed,
        holder,
    } = new;
    let (root, slug) = project_place(shared, project)?;
    let layers = settings::layer_data(shared, project, committed.clone())?;
    let configured = layers::remote(&layers.layers());
    let remote = base::remote(&shared.config, &root, configured).await?;
    let resolved = resolve::found(source, name_from);
    let mut plan = planned(shared, &root, layers, remote, None, (None, None), resolved).await?;
    let made = {
        let git_lock = shared.state.project_lock(project);
        let _held = git_lock.lock().await;
        project_place(shared, project)?;
        if let Some(held) = holder(shared)? {
            return Err(Unmade::Taken(held));
        }
        make(shared, (id, project), &root, &slug, &mut plan).await?
    };
    #[cfg(test)]
    crate::workspaces::pause::pause_for_test(shared, crate::workspaces::pause::PauseAt::AfterMake)
        .await;
    finish(shared, (id, project), &root, plan, made, (holder, admit)).await?;
    #[cfg(test)]
    crate::workspaces::pause::pause_for_test(
        shared,
        crate::workspaces::pause::PauseAt::AfterRecord,
    )
    .await;
    Ok(())
}
