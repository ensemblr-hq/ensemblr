//! The compute queue (phase 11; GLOSSARY; Ensemblr 0.2 ADR 0082): the
//! app-wide slots every heavy command goes through, from any path. Its
//! jobs live in the daemon's memory; a restart starts with an empty queue.
//! What is pure here: a job's id and the settings config.json's
//! `app.computeQueue` holds, read live.

use serde::{Deserialize, Serialize};

use crate::automation::AutomationName;
use crate::{ProjectId, WorkspaceId};

ensemblr_base::id! {
    /// Identifies a job of the compute queue (phase 12's `run_queued`
    /// answers it, `wait_for_job` and `cancel_job` name it).
    JobId
}

crate::id::as_string!(JobId);

/// Whose a compute queue job is: round-robin keeps one lane per owner and
/// the panel groups by it (ADR 0250). A Workspace owns the jobs its agents
/// and scripts queue; a Project owns each of its automations' runs, so an
/// automation's lane is its Project.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(tag = "owner", rename_all = "snake_case")]
pub enum JobOwner {
    /// A Workspace's job.
    Workspace {
        /// The Workspace.
        workspace: WorkspaceId,
    },
    /// A run of a Project's automation.
    Automation {
        /// The Project that declares it.
        project: ProjectId,
        /// The automation's name.
        automation: AutomationName,
    },
}

impl JobOwner {
    /// The Workspace that owns the job; `None` for an automation's run.
    #[must_use]
    pub const fn workspace(&self) -> Option<WorkspaceId> {
        match self {
            Self::Workspace { workspace } => Some(*workspace),
            Self::Automation { .. } => None,
        }
    }

    /// The round-robin lane the job waits in: one per Workspace, and one per
    /// Project for automations.
    #[must_use]
    pub const fn lane(&self) -> Lane {
        match self {
            Self::Workspace { workspace } => Lane::Workspace(*workspace),
            Self::Automation { project, .. } => Lane::Project(*project),
        }
    }
}

/// A round-robin lane of the compute queue (see [`JobOwner::lane`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Lane {
    /// A Workspace's lane.
    Workspace(WorkspaceId),
    /// A Project's lane for its automations' runs.
    Project(ProjectId),
}

/// The most slots `concurrency` may ask for.
pub const CONCURRENCY_MAX: u8 = 16;

/// The highest `niceness`.
pub const NICENESS_MAX: u8 = 19;

/// `app.computeQueue`, with the schema's defaults. Agents can't change it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct QueueSettings {
    /// `enabled`: heavy commands go through the queue. Off, every gate
    /// passes and queued work starts at once.
    pub enabled: bool,
    /// `concurrency`: how many jobs run at once, 1 to [`CONCURRENCY_MAX`].
    pub concurrency: u8,
    /// `niceness`: the `nice` value jobs run at, 0 to [`NICENESS_MAX`].
    pub niceness: u8,
    /// `extraPatterns`: commands the user counts as heavy too.
    pub extra_patterns: Vec<String>,
    /// `exemptPatterns`: commands never held, which win over every list.
    pub exempt_patterns: Vec<String>,
}

impl Default for QueueSettings {
    /// The schema's defaults: on, one slot, niceness 10, no patterns.
    fn default() -> Self {
        Self {
            enabled: true,
            concurrency: 1,
            niceness: 10,
            extra_patterns: Vec::new(),
            exempt_patterns: Vec::new(),
        }
    }
}
