//! Background output is a display request and never holds the Session actor.

use std::collections::HashMap;
use std::time::Duration;

use ensemblr_harness::{BackgroundOutput, Session, SessionError};
use ensemblr_protocol::Failure;
use tokio::task::{Id, JoinError, JoinSet};

use super::{Actor, Reply};

/// Maximum wait for a display-only read.
const OUTPUT_TIMEOUT: Duration = Duration::from_secs(5);

/// Outstanding reads keyed by job id. Readers of the same task share one reply.
#[derive(Default)]
pub(in crate::sessions::actor) struct OutputReads {
    pub(in crate::sessions::actor) jobs: JoinSet<Result<BackgroundOutput, SessionError>>,
    reads: HashMap<Id, Read>,
}

struct Read {
    task: String,
    run: String,
    replies: Vec<Reply<BackgroundOutput>>,
}

impl Actor {
    /// Starts or joins the read for `task` and its visible `run`. The actor is free while it runs.
    pub(super) fn request_output(
        &mut self,
        task: String,
        run: String,
        done: Reply<BackgroundOutput>,
    ) {
        let Some(row) = self.activity.readable_run(&task, &run) else {
            let _gone = done.send(Err(Failure::BackgroundRunGone));
            return;
        };
        let supported = self.session.capabilities().read_output;
        if !supported || !row.task.has_output {
            let _gone = done.send(Err(Failure::Unsupported));
            return;
        }
        let harness_run = row.task.run_id.clone();
        let output = &mut self.activity.output;
        if let Some(read) = output.reads.values_mut().find(|read| read.run == run) {
            read.replies.push(done);
            return;
        }
        match self
            .session
            .request_background_output_run(&task, harness_run.as_deref())
        {
            Ok(pending) => {
                let job = output.jobs.spawn(async move {
                    tokio::time::timeout(OUTPUT_TIMEOUT, pending)
                        .await
                        .unwrap_or(Err(SessionError::Timeout(OUTPUT_TIMEOUT)))
                });
                output.reads.insert(
                    job.id(),
                    Read {
                        task,
                        run,
                        replies: vec![done],
                    },
                );
            }
            Err(error) => {
                let result = self.activity_failure(&error, supported);
                if self.activity.view.stale {
                    self.publish_activity();
                }
                let _gone = done.send(result);
            }
        }
    }

    /// Settles a detached read and answers everyone waiting for that task.
    pub(in crate::sessions::actor) fn output_finished(
        &mut self,
        finished: Result<(Id, Result<BackgroundOutput, SessionError>), JoinError>,
    ) {
        let (id, result) = match finished {
            Ok((id, result)) => {
                let supported = self.session.capabilities().read_output;
                (
                    id,
                    result.or_else(|error| self.activity_failure(&error, supported)),
                )
            }
            Err(error) => {
                tracing::error!(session = %self.out.id, %error, "a background output read failed");
                (error.id(), Err(Failure::Internal))
            }
        };
        if self.activity.view.stale {
            self.publish_activity();
        }
        if let Some(read) = self.activity.output.reads.remove(&id) {
            let result = if self.activity.readable_run(&read.task, &read.run).is_some() {
                result
            } else {
                Err(Failure::BackgroundRunGone)
            };
            for done in read.replies {
                let _gone = done.send(result.clone());
            }
        }
    }
}
