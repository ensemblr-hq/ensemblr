//! The compute queue's job card as plain data: when a card opens and closes
//! as the pointer moves over a row, over the card and across the gap between
//! them ([`Hover`]); what the daemon's `job_detail` told about the job
//! ([`Detail`]); and what the card shows of a row and those facts ([`Card`]).
//!
//! Nothing here draws or touches the daemon. The state (`state::agent::job_card`)
//! holds these types in an entity and the UI (`ui::agent::modes::queue::card`)
//! renders [`Card`]; the polling that fills [`Detail`] is the state's seam.

use std::time::Duration;

use ensemblr_core::WorkspaceId;
use ensemblr_core::queue::JobId;

use super::modes::{QueueRow, QueuedBy, Waiting};

/// How long the pointer rests on a row before its card opens: GPUI's
/// tooltip delay, so the card comes when a tip would.
pub(crate) const OPEN_DELAY: Duration = Duration::from_millis(500);

/// How long a card stays after the pointer left the row and the card, so it
/// survives the crossing between them.
pub(crate) const CLOSE_GRACE: Duration = Duration::from_millis(160);

/// How long a card waits for the daemon's detail before it stops holding
/// room for it: a daemon that is old, busy or gone shows the card without.
pub(crate) const PENDING_FOR: Duration = Duration::from_millis(2_000);

/// The minimum interval between detail requests for the open card.
pub(crate) const POLL: Duration = Duration::from_millis(1_500);

/// A job a card is about: what the daemon is asked about and which Machine
/// to ask.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Target {
    /// The job.
    pub(crate) job: JobId,
    /// Its Workspace, whose Environment's client reaches the job's daemon.
    pub(crate) workspace: WorkspaceId,
}

/// Where the pointer is, as far as one card is concerned, and which card is
/// open. The pointer's events change the flags; [`Hover::step`] says what
/// the card should do about them.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) struct Hover {
    /// The row the pointer is on, its actions included.
    row: Option<Target>,
    /// The job whose action (Start now, Open log, Cancel) the pointer is on.
    action: Option<JobId>,
    /// Whether the pointer is on the card or the bridge to it.
    card: bool,
    /// The card that is open.
    open: Option<Target>,
    /// Whether the open card sits over the panel, joined to its row by a
    /// corridor of rows the pointer must cross.
    bridged: bool,
}

/// What a card does after the pointer moved.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Step {
    /// Nothing is due: no card is open and none should be, or the open one
    /// stays. A timer still waiting from an earlier step is dropped.
    Keep,
    /// Open the card of this job now: another card is open already.
    OpenNow(Target),
    /// Open the card of this job once the pointer has rested.
    OpenAfter(Target, Duration),
    /// Close the open card after this long, unless the pointer returns.
    CloseAfter(Duration),
}

impl Hover {
    /// The pointer entered or left the row of `target`. A leave of a row
    /// the pointer already left for another changes nothing, whatever order
    /// the two events came in.
    pub(crate) fn row(&mut self, target: Target, on: bool) {
        if on {
            self.row = Some(target);
        } else if self.row == Some(target) {
            self.row = None;
            self.action = None;
        }
    }

    /// The pointer entered or left an action of `job`'s row.
    pub(crate) fn action(&mut self, job: JobId, on: bool) {
        if on {
            self.action = Some(job);
        } else if self.action == Some(job) {
            self.action = None;
        }
    }

    /// The pointer entered or left the card.
    pub(crate) fn card(&mut self, on: bool) {
        self.card = on;
    }

    /// The card that is open.
    pub(crate) const fn open(&self) -> Option<Target> {
        self.open
    }

    /// Records that the card of `open` is showing, or that none is.
    pub(crate) fn set_open(&mut self, open: Option<Target>) {
        self.open = open;
        self.bridged = false;
    }

    /// Says whether the open card is bridged to its row over the panel's
    /// rows, so the pointer crossing them on its way up doesn't move it.
    pub(crate) fn set_bridged(&mut self, bridged: bool) {
        self.bridged = bridged;
    }

    /// Whether the open card is bridged.
    pub(crate) const fn bridged(&self) -> bool {
        self.bridged
    }

    /// Forgets where the pointer is and every card: nothing that could
    /// tell it has left is drawn any more.
    pub(crate) fn reset(&mut self) {
        *self = Self::default();
    }

    /// Forgets every job that `keep` refuses: the pointer can't be on a row
    /// that left the queue or scrolled away, and its card can't stay open.
    /// Whether the open card was forgotten.
    pub(crate) fn retain(&mut self, keep: impl Fn(JobId) -> bool) -> bool {
        if self.row.is_some_and(|target| !keep(target.job)) {
            self.row = None;
        }
        if self.action.is_some_and(|job| !keep(job)) {
            self.action = None;
        }
        let gone = self.open.is_some_and(|target| !keep(target.job));
        if gone {
            self.open = None;
            self.bridged = false;
            self.card = false;
        }
        gone
    }

    /// What the card does now. On the card, it stays. On a row, it opens
    /// after the pointer rested, or at once when another card is open (the
    /// pointer is going down the list), unless that card is bridged: then
    /// the rows between it and the panel's top are its corridor, and the
    /// pointer must rest on one as long as for a first card; on an action of the open card's row
    /// it closes after the action's own tip would show, so the tip stands
    /// alone; off both, it closes after a short grace.
    pub(crate) fn step(&self) -> Step {
        if self.card {
            return Step::Keep;
        }
        match (self.row, self.open) {
            (Some(row), open) if self.action == Some(row.job) => {
                if open == Some(row) {
                    Step::CloseAfter(OPEN_DELAY)
                } else {
                    Step::Keep
                }
            }
            (Some(row), Some(open)) if open == row => Step::Keep,
            (Some(row), Some(_)) if self.bridged => Step::OpenAfter(row, OPEN_DELAY),
            (Some(row), Some(_)) => Step::OpenNow(row),
            (Some(row), None) => Step::OpenAfter(row, OPEN_DELAY),
            (None, Some(_)) => Step::CloseAfter(CLOSE_GRACE),
            (None, None) => Step::Keep,
        }
    }
}

/// How a job ended before: what the daemon's history says of its last run.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Outcome {
    /// It exited; `None` when a signal ended it.
    Exited(Option<i32>),
    /// It was cancelled.
    Cancelled,
}

/// An earlier run of the same command.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct PastRun {
    /// How it ended.
    pub(crate) outcome: Outcome,
    /// How long it ran, in milliseconds.
    pub(crate) duration_ms: i64,
    /// When it ended, in milliseconds since the Unix epoch.
    pub(crate) ended_at: i64,
}

/// What earlier runs of the command say.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) struct History {
    /// How many earlier runs there are.
    pub(crate) runs: u32,
    /// The median duration of those that exited with 0, in milliseconds.
    pub(crate) typical_ms: Option<i64>,
    /// The latest of them.
    pub(crate) last: Option<PastRun>,
}

/// What a running job's processes use right now.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Usage {
    /// CPU time over the last interval, in percent of one core (so more
    /// than 100 on several cores); `None` on the first read, which has no
    /// interval yet.
    pub(crate) cpu_percent: Option<f32>,
    /// Resident memory of all of them, in bytes.
    pub(crate) rss_bytes: u64,
    /// How many processes the job has.
    pub(crate) processes: u32,
}

/// What the daemon's `job_detail` says of a job, as the card keeps it: the
/// app's own plain mirror of the wire type, folded in by whoever polls.
#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct Detail {
    /// The Child worktree it runs in, by name; `None` in the Workspace's own.
    pub(crate) worktree: Option<String>,
    /// The folder it runs in, relative to that worktree; `None` at its root.
    pub(crate) dir: Option<String>,
    /// What earlier runs say.
    pub(crate) history: History,
    /// What it uses; `None` while it waits.
    pub(crate) usage: Option<Usage>,
}

impl From<ensemblr_client::JobDetail> for Detail {
    /// Folds the daemon's answer into the fields the card displays.
    fn from(detail: ensemblr_client::JobDetail) -> Self {
        Self {
            worktree: detail.worktree,
            dir: detail.dir,
            history: History {
                runs: detail.history.runs,
                typical_ms: detail.history.typical_ms,
                last: detail.history.last.map(|run| PastRun {
                    outcome: match run.outcome {
                        ensemblr_client::PastOutcome::Exited { code } => Outcome::Exited(code),
                        ensemblr_client::PastOutcome::Cancelled => Outcome::Cancelled,
                    },
                    duration_ms: run.duration_ms,
                    ended_at: run.ended_at,
                }),
            },
            usage: detail.usage.map(|usage| Usage {
                cpu_percent: usage.cpu_percent,
                rss_bytes: usage.rss_bytes,
                processes: usage.processes,
            }),
        }
    }
}

/// Where a card stands with its detail.
#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) enum Fetch {
    /// Asked for and not here yet: the card holds room for it.
    #[default]
    Pending,
    /// Here, as of the last answer.
    Ready(Detail),
    /// Not coming: the card shows what the row knows, no more.
    Missing,
}

/// Where a job stands in time, as its card says it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Timing {
    /// It waits at this place in line.
    Queued {
        /// Its place in line, from 1.
        position: u32,
        /// How long it has waited so far, in milliseconds.
        waiting_ms: i64,
    },
    /// It runs.
    Running {
        /// How long it waited for its slot, in milliseconds.
        waited_ms: i64,
        /// How long it has run, in milliseconds.
        running_ms: i64,
    },
}

/// A running job's time against the typical one of its earlier runs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Typical {
    /// The typical duration, in milliseconds; above 0.
    pub(crate) typical_ms: i64,
    /// How long it has run, in milliseconds; `None` while it waits.
    pub(crate) running_ms: Option<i64>,
}

impl Typical {
    /// How far through the typical duration the job is, from 0 to 1;
    /// `None` while it waits. A run past the typical one stays at 1.
    pub(crate) fn progress(self) -> Option<f32> {
        let running = self.running_ms?;
        #[expect(
            clippy::cast_precision_loss,
            reason = "milliseconds of a run, drawn as a share of a bar"
        )]
        let share = running.max(0) as f32 / self.typical_ms as f32;
        Some(share.clamp(0., 1.))
    }

    /// How much longer than the typical duration it has run, in
    /// milliseconds; `None` while it is within it.
    pub(crate) fn over_ms(self) -> Option<i64> {
        self.running_ms
            .map(|running| running - self.typical_ms)
            .filter(|over| *over > 0)
    }
}

/// Which details the card holds room for while they are on their way.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) struct Room {
    /// The typical duration and the last run.
    pub(crate) history: bool,
    /// What a running job uses.
    pub(crate) usage: bool,
}

/// What a job's card shows: the row's facts, then what the detail adds.
/// What is unknown or doesn't apply is `None`, and the card leaves it out.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Card {
    /// The job.
    pub(crate) target: Target,
    /// The command line, whole and trimmed, as the card shows it.
    pub(crate) command: String,
    /// The command line exactly as queued, which Copy puts on the clipboard.
    pub(crate) command_line: String,
    /// Who queued it.
    pub(crate) queued_by: QueuedBy,
    /// When it was queued, in milliseconds since the Unix epoch.
    pub(crate) queued_at: i64,
    /// Where it stands in time.
    pub(crate) timing: Timing,
    /// Its Workspace, with its Machine where the app has several.
    pub(crate) place: String,
    /// The Child worktree it runs in, when it isn't the Workspace's own.
    pub(crate) worktree: Option<String>,
    /// The folder it runs in, when it isn't the worktree's root.
    pub(crate) folder: Option<String>,
    /// Its log, relative to the worktree; only a running job has one.
    pub(crate) log: Option<String>,
    /// The typical duration of earlier runs, against this run's.
    pub(crate) typical: Option<Typical>,
    /// The latest earlier run.
    pub(crate) last: Option<PastRun>,
    /// What it uses; running jobs only.
    pub(crate) usage: Option<Usage>,
    /// Whether the daemon answered and reports no earlier run of the command.
    pub(crate) first_run: bool,
    /// What the card holds room for while the detail is on its way.
    pub(crate) room: Room,
    /// The moment it was worked out at, in milliseconds since the Unix
    /// epoch: what "ago" counts from.
    pub(crate) now: i64,
}

impl Card {
    /// The card of `row` at `now` (milliseconds since the Unix epoch), with
    /// the daemon's answer as `fetch` has it.
    pub(crate) fn of(row: &QueueRow, fetch: &Fetch, now: i64) -> Self {
        let (timing, running_ms) = match row.waiting {
            Waiting::Queued(position) => (
                Timing::Queued {
                    position,
                    waiting_ms: (now - row.queued_at).max(0),
                },
                None,
            ),
            Waiting::Running(since) => (
                Timing::Running {
                    waited_ms: (since - row.queued_at).max(0),
                    running_ms: (now - since).max(0),
                },
                Some((now - since).max(0)),
            ),
        };
        let running = running_ms.is_some();
        let detail = match fetch {
            Fetch::Ready(detail) => Some(detail),
            Fetch::Pending | Fetch::Missing => None,
        };
        let pending = matches!(fetch, Fetch::Pending);
        let nonblank = |text: &Option<String>| {
            text.as_deref()
                .map(str::trim)
                .filter(|text| !text.is_empty())
                .map(str::to_owned)
        };
        Self {
            target: Target {
                job: row.id,
                workspace: row.workspace,
            },
            command: row.command.clone(),
            command_line: row.command_line.clone(),
            queued_by: row.queued_by.clone(),
            queued_at: row.queued_at,
            timing,
            place: row.place.clone(),
            worktree: detail.and_then(|detail| nonblank(&detail.worktree)),
            folder: detail.and_then(|detail| nonblank(&detail.dir)),
            log: running
                .then(|| row.log.clone())
                .filter(|log| !log.is_empty()),
            typical: detail
                .and_then(|detail| detail.history.typical_ms)
                .filter(|typical| *typical > 0)
                .map(|typical_ms| Typical {
                    typical_ms,
                    running_ms,
                }),
            last: detail.and_then(|detail| detail.history.last),
            usage: detail.and_then(|detail| detail.usage).filter(|_| running),
            first_run: detail.is_some_and(|detail| detail.history.runs == 0),
            room: Room {
                history: pending,
                usage: pending && running,
            },
            now,
        }
    }
}

#[cfg(test)]
mod tests;
