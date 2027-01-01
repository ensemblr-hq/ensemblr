//! Reads of background output: the ones the user's view asks for, and the last
//! one of a task that ended, which its timeline entry waits for (ADR 0329).
//! Neither holds the Session actor.

use std::time::Duration;

use ensemblr_core::timeline::{BackgroundPhase, EntryKind};
use ensemblr_harness::{BackgroundOutput, PendingBackgroundOutput, SessionError};
use ensemblr_protocol::Failure;
use tokio::task::{Id, JoinError, JoinSet};

use super::{Actor, Reply};
use crate::sessions::normalize::{self, Change};

/// Maximum wait for a read, and so for an end that waits for its last one.
const OUTPUT_TIMEOUT: Duration = Duration::from_secs(5);

/// Outstanding reads with their job ids, oldest first, so that ends held
/// together are recorded in the order they came. Readers of the same task
/// share one reply.
#[derive(Default)]
pub(in crate::sessions::actor) struct OutputReads {
    pub(in crate::sessions::actor) jobs: JoinSet<Result<BackgroundOutput, SessionError>>,
    reads: Vec<(Id, Read)>,
}

struct Read {
    task: String,
    run: String,
    replies: Vec<Reply<BackgroundOutput>>,
    /// The Ended entry to record with what the read returns.
    ended: Option<Change>,
}

impl OutputReads {
    /// Lets `pending` run on its own, within [`OUTPUT_TIMEOUT`], for `read`.
    fn start(&mut self, pending: PendingBackgroundOutput, read: Read) {
        let job = self.jobs.spawn(async move {
            tokio::time::timeout(OUTPUT_TIMEOUT, pending)
                .await
                .unwrap_or(Err(SessionError::Timeout(OUTPUT_TIMEOUT)))
        });
        self.reads.push((job.id(), read));
    }

    /// Whether the end of a task still waits for its output.
    pub(in crate::sessions::actor) fn holds_end(&self) -> bool {
        self.reads.iter().any(|(_, read)| read.ended.is_some())
    }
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
        if let Some((_, read)) = output.reads.iter_mut().find(|(_, read)| read.run == run) {
            read.replies.push(done);
            return;
        }
        match self
            .session
            .request_background_output_run(&task, harness_run.as_deref())
        {
            Ok(pending) => output.start(
                pending,
                Read {
                    task,
                    run,
                    replies: vec![done],
                    ended: None,
                },
            ),
            Err(error) => {
                let result = self.activity_failure(&error, supported);
                if self.activity.view.stale {
                    self.publish_activity();
                }
                let _gone = done.send(result);
            }
        }
    }

    /// Holds the entry `ended` of a task whose output is still to be read,
    /// until that read settles. Returns any other change as it came: a
    /// Subagent's end, one whose output came with it, or one whose output the
    /// Harness can't give.
    pub(in crate::sessions::actor) fn hold_end(&mut self, ended: Change) -> Option<Change> {
        let Change::Entry {
            kind:
                EntryKind::Background {
                    id,
                    run: Some(run),
                    phase:
                        BackgroundPhase::Ended {
                            kept: Some(kept), ..
                        },
                    ..
                },
            ..
        } = &ended
        else {
            return Some(ended);
        };
        if kept.output.is_some() {
            return Some(ended);
        }
        let (task, run) = (id.clone(), run.clone());
        let Some(pending) = self.last_output(&task, &run) else {
            return Some(ended);
        };
        self.activity.output.start(
            pending,
            Read {
                task,
                run,
                replies: Vec::new(),
                ended: Some(ended),
            },
        );
        self.update_power();
        None
    }

    /// Asks the Harness for the output of `task`, whose `run` just ended, or
    /// returns `None` when it can't give any.
    fn last_output(&mut self, task: &str, run: &str) -> Option<PendingBackgroundOutput> {
        let row = self.activity.readable_run(task, run)?;
        if !row.task.has_output || !self.session.capabilities().read_output {
            return None;
        }
        let harness_run = row.task.run_id.clone();
        self.session
            .request_background_output_run(task, harness_run.as_deref())
            .inspect_err(|error| {
                tracing::debug!(session = %self.out.id, task, %error, "couldn't ask for a finished task's output");
            })
            .ok()
    }

    /// What the timeline keeps of `output`, with the Workspace's secrets
    /// masked.
    pub(in crate::sessions::actor) fn kept_output(
        &self,
        output: &BackgroundOutput,
    ) -> Option<BackgroundOutput> {
        normalize::kept_output(output, &self.redactor())
    }

    /// Records the held entry `ended` with the `output` its read returned, or
    /// without any when the read failed.
    async fn record_end(&mut self, mut ended: Change, output: Option<&BackgroundOutput>) {
        if let Change::Entry {
            kind:
                EntryKind::Background {
                    phase:
                        BackgroundPhase::Ended {
                            kept: Some(kept), ..
                        },
                    ..
                },
            ..
        } = &mut ended
        {
            kept.output = output.and_then(|output| self.kept_output(output));
        }
        self.apply(ended).await;
    }

    /// Records every end that still waits for its output, before the Harness
    /// goes and its reads with it.
    pub(in crate::sessions::actor) async fn record_held_ends(&mut self) {
        while let Some(finished) = self.activity.output.jobs.try_join_next_with_id() {
            self.output_finished(finished).await;
        }
        let reads = self.activity.output.reads.iter_mut();
        let held: Vec<_> = reads.filter_map(|(_, read)| read.ended.take()).collect();
        for ended in held {
            self.record_end(ended, None).await;
        }
        self.update_power();
    }

    /// Settles a detached read: records the end that waited for it and answers
    /// everyone waiting for that task. What came back for a run that another
    /// one has replaced since may be the other's, so it is kept for neither.
    pub(in crate::sessions::actor) async fn output_finished(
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
        let reads = &mut self.activity.output.reads;
        if let Some(at) = reads.iter().position(|(job, _)| *job == id) {
            let (_, read) = reads.remove(at);
            let result = if self.activity.readable_run(&read.task, &read.run).is_some() {
                result
            } else {
                Err(Failure::BackgroundRunGone)
            };
            if let Some(ended) = read.ended {
                self.record_end(ended, result.as_ref().ok()).await;
                self.update_power();
            }
            for done in read.replies {
                let _gone = done.send(result.clone());
            }
        }
    }
}
