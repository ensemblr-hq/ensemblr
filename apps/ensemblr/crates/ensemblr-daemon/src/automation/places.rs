//! Where a Project's automations keep their files on this Machine (ADR 0250):
//! under the daemon's data directory, never under the user's root, because
//! neither the checkout nor a run's log is the user's to browse.

use std::path::PathBuf;

use ensemblr_core::paths::Places;
use ensemblr_core::{AutomationRunId, ProjectId};

/// The folder every Project's automation files live under.
const FOLDER: &str = "automations";

/// The folder holding one Project's checkout and run logs.
///
/// # Arguments
///
/// * `places` - the daemon's places.
/// * `project` - the Project.
///
/// # Returns
///
/// `<data dir>/automations/<project id>`.
pub(crate) fn project_dir(places: &Places, project: ProjectId) -> PathBuf {
    places.data_dir.join(FOLDER).join(project.to_string())
}

/// The Project's automation checkout: a detached worktree of its clone.
///
/// # Arguments
///
/// * `places` - the daemon's places.
/// * `project` - the Project.
///
/// # Returns
///
/// `<data dir>/automations/<project id>/checkout`.
pub(crate) fn checkout_dir(places: &Places, project: ProjectId) -> PathBuf {
    project_dir(places, project).join("checkout")
}

/// The folder holding the Project's run logs.
///
/// # Arguments
///
/// * `places` - the daemon's places.
/// * `project` - the Project.
///
/// # Returns
///
/// `<data dir>/automations/<project id>/runs`.
pub(crate) fn runs_dir(places: &Places, project: ProjectId) -> PathBuf {
    project_dir(places, project).join("runs")
}

/// One run's log file.
///
/// # Arguments
///
/// * `places` - the daemon's places.
/// * `project` - the Project.
/// * `run` - the run.
///
/// # Returns
///
/// `<data dir>/automations/<project id>/runs/<run id>.log`.
pub(crate) fn run_log(places: &Places, project: ProjectId, run: AutomationRunId) -> PathBuf {
    runs_dir(places, project).join(format!("{run}.log"))
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use super::*;

    /// A Project id and a run id for the tests.
    ///
    /// # Returns
    ///
    /// The two ids.
    fn ids() -> (ProjectId, AutomationRunId) {
        (
            ProjectId::from_uuid(uuid::Uuid::from_u128(1)),
            AutomationRunId::from_uuid(uuid::Uuid::from_u128(2)),
        )
    }

    #[test]
    fn the_checkout_and_the_logs_sit_under_the_projects_automation_folder() {
        let places = Places::under(Path::new("/scratch"));
        let (project, run) = ids();
        let dir = project_dir(&places, project);
        assert!(dir.starts_with("/scratch/data/automations"));
        assert_eq!(checkout_dir(&places, project), dir.join("checkout"));
        assert_eq!(
            run_log(&places, project, run),
            dir.join("runs").join(format!("{run}.log"))
        );
    }
}
