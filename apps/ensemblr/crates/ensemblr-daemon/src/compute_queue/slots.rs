//! Which queued job gets the next slot: round-robin across lanes (a
//! Workspace's, or a Project's for its automations), so one lane's long
//! queue can't starve another's; within a lane, first come, first served.
//! Pure, over the jobs as the queue keeps them.

use ensemblr_core::queue::Lane;
use ensemblr_protocol::JobState;

/// What the grant reads of a job.
pub(super) trait Slotted {
    /// The lane it waits in.
    fn lane(&self) -> Lane;
    /// Where it stands.
    fn state(&self) -> JobState;
}

/// The queued job to start next after `last` was granted, if any: the
/// oldest of the first lane after `last`'s, in the order lanes first
/// queued, that has a job waiting.
pub(super) fn next<J: Slotted>(jobs: &[J], last: Option<Lane>) -> Option<usize> {
    let mut order: Vec<Lane> = Vec::new();
    for job in jobs {
        if !order.contains(&job.lane()) {
            order.push(job.lane());
        }
    }
    let after = last
        .and_then(|last| order.iter().position(|lane| *lane == last))
        .map_or(0, |at| at + 1);
    let turns = order.iter().skip(after).chain(order.iter().take(after));
    turns.copied().find_map(|lane| {
        jobs.iter()
            .position(|job| is_queued(job.state()) && job.lane() == lane)
    })
}

/// How many jobs may start now: `concurrency` slots, less the running jobs
/// and the user's own heavy scripts holding one (`held`). A queue that is
/// off holds nothing back.
pub(super) fn free<J: Slotted>(jobs: &[J], held: usize, concurrency: u8, enabled: bool) -> usize {
    if !enabled {
        return usize::MAX;
    }
    let running = jobs
        .iter()
        .filter(|job| matches!(job.state(), JobState::Running { .. }))
        .count();
    usize::from(concurrency).saturating_sub(running + held)
}

/// Whether a job in `state` waits for a slot.
pub(super) const fn is_queued(state: JobState) -> bool {
    matches!(state, JobState::Queued { .. })
}

#[cfg(test)]
mod tests {
    use ensemblr_core::queue::Lane;
    use ensemblr_core::{ProjectId, WorkspaceId};
    use ensemblr_protocol::JobState;

    use super::{Slotted, free, next};

    #[derive(Clone, Copy)]
    struct Job(Lane, JobState);

    impl Slotted for Job {
        /// The lane this test job waits in.
        ///
        /// # Returns
        ///
        /// The lane it was built with.
        fn lane(&self) -> Lane {
            self.0
        }
        /// The state this test job is in.
        ///
        /// # Returns
        ///
        /// The state it was built with.
        fn state(&self) -> JobState {
            self.1
        }
    }

    /// A Workspace lane named by `n`.
    ///
    /// # Arguments
    ///
    /// * `n` - the number its id is made from.
    ///
    /// # Returns
    ///
    /// The lane.
    fn workspace(n: u128) -> Lane {
        Lane::Workspace(WorkspaceId::from_uuid(uuid::Uuid::from_u128(n)))
    }

    /// A Project lane named by `n`.
    ///
    /// # Arguments
    ///
    /// * `n` - the number its id is made from.
    ///
    /// # Returns
    ///
    /// The lane.
    fn project(n: u128) -> Lane {
        Lane::Project(ProjectId::from_uuid(uuid::Uuid::from_u128(n)))
    }

    const QUEUED: JobState = JobState::Queued { position: 0 };
    const RUNNING: JobState = JobState::Running { started_at: 0 };

    #[test]
    fn slots_go_round_robin_across_workspaces() {
        let (a, b, c) = (workspace(1), workspace(2), workspace(3));
        let mut jobs = vec![
            Job(a, QUEUED),
            Job(a, QUEUED),
            Job(a, QUEUED),
            Job(b, QUEUED),
            Job(c, QUEUED),
        ];

        let mut granted = Vec::new();
        let mut last = None;
        while let Some(at) = next(&jobs, last) {
            granted.push(at);
            last = Some(jobs[at].0);
            jobs[at].1 = RUNNING;
        }

        assert_eq!(granted, [0, 3, 4, 1, 2]);
    }

    #[test]
    fn a_projects_automation_lane_takes_its_turn_beside_the_workspaces() {
        let (a, runs) = (workspace(1), project(2));
        let mut jobs = vec![
            Job(a, QUEUED),
            Job(a, QUEUED),
            Job(runs, QUEUED),
            Job(runs, QUEUED),
        ];

        let mut granted = Vec::new();
        let mut last = None;
        while let Some(at) = next(&jobs, last) {
            granted.push(at);
            last = Some(jobs[at].0);
            jobs[at].1 = RUNNING;
        }

        assert_eq!(granted, [0, 2, 1, 3]);
    }

    #[test]
    fn a_slot_is_free_while_fewer_run_than_the_concurrency_allows() {
        let a = workspace(1);
        let jobs = [Job(a, RUNNING), Job(a, QUEUED), Job(a, JobState::Cancelled)];

        assert_eq!(free(&jobs, 0, 2, true), 1);
        assert_eq!(free(&jobs, 1, 2, true), 0, "a user's script holds one");
        assert_eq!(free(&jobs, 3, 2, true), 0);
        assert_eq!(
            free(&jobs, 0, 1, false),
            usize::MAX,
            "an off queue holds nothing"
        );
    }
}
