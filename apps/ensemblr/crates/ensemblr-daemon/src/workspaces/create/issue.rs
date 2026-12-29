//! A Workspace made for issues its caller has read already: issue pickup's
//! way in (ADR 0275, 0281). It asks no tracker again and reads no scope from
//! the checkout, and it gives way to a Workspace that holds one of them.

use std::sync::Arc;

use ensemblr_core::review::merge::LinkedIssue;
use ensemblr_core::settings::RepoSettings;
use ensemblr_core::{ProjectId, Source, WorkspaceId, layers, naming};
use ensemblr_protocol::Failure;

use super::{Unheld, finish, make, planned, project_place, resolve};
use crate::settings;
use crate::shared::Shared;
use crate::workspaces::base;

/// A Workspace to make for an issue or a batch of them.
pub(crate) struct PickupWorkspace<'a> {
    /// The automation creating it.
    pub(crate) automation: ensemblr_core::AutomationName,
    /// The id the caller picked.
    pub(crate) id: WorkspaceId,
    /// Its Project.
    pub(crate) project: ProjectId,
    /// The source it records: the issue, or the default branch for a batch.
    pub(crate) source: Source,
    /// The issues of its batch; none when `source` is the issue.
    pub(crate) issues: Vec<LinkedIssue>,
    /// What names it and its branch provisionally. Git quotes a branch it
    /// can't rename to, which is logged, so this holds nothing of the title.
    /// A batch's Workspace adds its folder's name (ADR 0290).
    pub(crate) name_from: String,
    /// The committed settings that name its remote and its Base branch: the
    /// verified ones, never the checkout's.
    pub(crate) committed: &'a RepoSettings,
    /// Whether no Workspace holds one of its issues already.
    pub(crate) unheld: Unheld<'a>,
}

/// Why no Workspace was made.
#[derive(Debug)]
pub(crate) enum Unmade {
    /// Workspaces hold some of its issues: which one holds each, in their
    /// order.
    Taken(Vec<Option<WorkspaceId>>),
    /// Making it failed.
    Failed(Failure),
    /// The caller's admission turned it away as it was to be recorded.
    Refused,
    /// Whether a Workspace holds one of the issues couldn't be told.
    Unsure,
}

impl Unmade {
    /// The failure of a creation that anyone may make, so was never taken.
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

/// Makes `new` as any Workspace is made. Its `unheld` is asked before git runs,
/// under the Project's lock, and again where the Workspace is recorded.
///
/// Every batch of a block starts from the same name, so each adds its folder's,
/// which no other Workspace of the Project has, an archived one included.
///
/// # Arguments
///
/// * `shared` - the daemon's state.
/// * `new` - the Workspace to make.
/// * `admit` - asked once git is done, right before the Workspace is recorded.
///
/// # Errors
///
/// What `unheld` fails with, [`Unmade::Failed`] when the creation fails, else
/// `admit`'s; nothing is left of it then.
pub(crate) async fn create_for_pickup(
    shared: &Arc<Shared>,
    new: PickupWorkspace<'_>,
    admit: impl FnOnce() -> Result<(), Unmade>,
) -> Result<(), Unmade> {
    let PickupWorkspace {
        automation,
        id,
        project,
        source,
        issues,
        name_from,
        committed,
        unheld,
    } = new;
    let (root, slug) = project_place(shared, project)?;
    let layers = settings::layer_data(shared, project, committed.clone())?;
    let configured = layers::remote(&layers.layers());
    let remote = base::remote(&shared.config, &root, configured).await?;
    let batch = !issues.is_empty();
    let resolved = resolve::Resolved {
        pickup: Some(automation),
        ..resolve::found(source, issues, name_from)
    };
    let mut plan = planned(shared, &root, layers, remote, None, (None, None), resolved).await?;
    let made = {
        let git_lock = shared.state.project_lock(project);
        let _held = git_lock.lock().await;
        project_place(shared, project)?;
        unheld(shared)?;
        make(shared, (id, project), &root, &slug, &mut plan).await?
    };
    if batch {
        plan.prompt = plan.prompt.map(|name| naming::beside(&name, &made.slug));
    }
    #[cfg(test)]
    crate::workspaces::pause::pause_for_test(shared, crate::workspaces::pause::PauseAt::AfterMake)
        .await;
    finish(shared, (id, project), &root, plan, made, (unheld, admit)).await?;
    #[cfg(test)]
    crate::workspaces::pause::pause_for_test(
        shared,
        crate::workspaces::pause::PauseAt::AfterRecord,
    )
    .await;
    Ok(())
}
