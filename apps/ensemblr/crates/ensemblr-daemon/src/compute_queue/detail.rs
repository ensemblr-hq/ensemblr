//! Working directory, history and on-demand process-group samples for job cards.

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use ensemblr_core::queue::JobId;
use ensemblr_protocol::{AgentFailure, Failure, JobDetail, JobUsage};

use super::history;
use crate::shared::Shared;
use crate::state::lock;

/// The folder of `cwd` relative to `root`, resolving aliases when both paths exist.
pub(super) fn relative_folder(root: &Path, cwd: &Path) -> Option<PathBuf> {
    if cwd == root {
        return Some(PathBuf::new());
    }
    if let (Ok(root), Ok(cwd)) = (root.canonicalize(), cwd.canonicalize()) {
        return cwd.strip_prefix(root).ok().map(Path::to_path_buf);
    }
    cwd.strip_prefix(root).ok().map(Path::to_path_buf)
}

/// The card for `job` in `shared`, sampling processes off the async runtime.
///
/// # Errors
///
/// Returns `unknown_job` if the queue forgot it, or `internal` if the blocking task fails.
pub(crate) async fn detail(shared: &Arc<Shared>, job: JobId) -> Result<JobDetail, Failure> {
    loop {
        let snapshot = snapshot(shared, job).await?;
        let reading = Arc::clone(shared);
        let card = tokio::task::spawn_blocking(move || read_detail(&reading, job, snapshot))
            .await
            .map_err(|error| {
                tracing::warn!(%job, %error, "couldn't read a queue job's details");
                Failure::Internal
            })??;
        if let Some(card) = card {
            return Ok(card);
        }
    }
}

/// What a detail read needs from the queue before using the blocking pool.
struct Snapshot {
    key: Option<history::Key>,
    worktree: Option<String>,
    dir: Option<String>,
    group: Option<Arc<Group>>,
    ended_at: Option<i64>,
    before: Option<(i64, i64)>,
}

/// Copies `job`'s card data from `shared` after any pending history write is published.
/// Ended jobs without a row show runs from strictly earlier milliseconds.
///
/// # Errors
///
/// Returns `unknown_job` if the queue forgot this job.
async fn snapshot(shared: &Shared, job: JobId) -> Result<Snapshot, Failure> {
    let unknown = || Failure::Agent(AgentFailure::UnknownJob { job });
    loop {
        let mut published = {
            let inner = lock(&shared.agent.queue.inner);
            let known = inner
                .jobs
                .iter()
                .find(|known| known.view.id == job)
                .ok_or_else(unknown)?;
            if known.ended_at.is_none() || known.progress.borrow().is_finished() {
                return Ok(Snapshot {
                    key: history::key(known),
                    worktree: known.child.clone(),
                    dir: (!known.folder.as_os_str().is_empty())
                        .then(|| known.folder.to_string_lossy().into_owned()),
                    group: known.group.clone(),
                    ended_at: known.ended_at,
                    before: known
                        .ended_at
                        .map(|ended_at| (ended_at, known.history_row.unwrap_or(i64::MIN))),
                });
            }
            known.progress.subscribe()
        };
        published
            .wait_for(super::Progress::is_finished)
            .await
            .map_err(|_| unknown())?;
    }
}

/// Reads `job`'s history and usage for `snapshot` in `shared` without holding the queue lock.
/// Returns `None` to retry if the job ended during the read and may have added its own row.
///
/// # Errors
///
/// Returns `unknown_job` if the queue forgot this job, or `internal` if its history cannot be read.
fn read_detail(
    shared: &Shared,
    job: JobId,
    snapshot: Snapshot,
) -> Result<Option<JobDetail>, Failure> {
    let history = match &snapshot.key {
        Some(key) => {
            history::read(&shared.state.store(), key, snapshot.before).map_err(|error| {
                tracing::warn!(%job, %error, "couldn't read a queue job's history");
                Failure::Internal
            })?
        }
        None => ensemblr_protocol::JobHistory::default(),
    };
    let usage = snapshot.group.as_ref().and_then(|group| group.read());
    let inner = lock(&shared.agent.queue.inner);
    let known = inner
        .jobs
        .iter()
        .find(|known| known.view.id == job)
        .ok_or(Failure::Agent(AgentFailure::UnknownJob { job }))?;
    Ok((known.ended_at == snapshot.ended_at).then_some(JobDetail {
        job,
        worktree: snapshot.worktree,
        dir: snapshot.dir,
        history,
        usage: known.group.as_ref().and(usage),
    }))
}

/// Minimum time between process-group probes, including unsuccessful probes.
const SAMPLE_INTERVAL: Duration = Duration::from_secs(1);

/// Maximum age for a CPU baseline before the next probe starts a fresh one.
const BASELINE_MAX_AGE: Duration = Duration::from_secs(5);

/// A running group and its last attempted sample, if a card read it.
#[derive(Debug)]
pub(super) struct Group {
    leader: u32,
    previous: Mutex<Option<Sample>>,
}

/// A process's sampled cumulative CPU time and resident memory.
struct Process {
    cpu: Duration,
    rss: Option<u64>,
}

/// The cached probe result and the last successful cumulative CPU reading.
#[derive(Debug)]
struct Sample {
    at: Instant,
    usage: Option<JobUsage>,
    baseline: Option<(Instant, Duration)>,
}

impl Group {
    /// Creates a baseline-free sampler for the group with leader PID `leader`.
    pub(super) const fn new(leader: u32) -> Self {
        Self {
            leader,
            previous: Mutex::new(None),
        }
    }

    /// Reads resident memory and, after the first sample, CPU use for this group.
    /// The group total includes CPU time of reaped children reported by their parents,
    /// so workers that start and finish between reads can still count.
    pub(super) fn read(&self) -> Option<JobUsage> {
        self.sample(Instant::now, || platform::processes(self.leader))
    }

    /// Reads usage using `now` for sample times and `processes` for the group's counters.
    fn sample(
        &self,
        now: impl Fn() -> Instant,
        processes: impl FnOnce() -> Option<Vec<Process>>,
    ) -> Option<JobUsage> {
        let mut previous = lock(&self.previous);
        if let Some(prior) = previous.as_ref()
            && now().duration_since(prior.at) < SAMPLE_INTERVAL
        {
            return prior.usage;
        }
        let processes = processes();
        let at = now();
        let baseline = previous
            .as_ref()
            .and_then(|prior| prior.baseline)
            .filter(|(sampled_at, _)| at.duration_since(*sampled_at) <= BASELINE_MAX_AGE);
        let measurement = processes.and_then(|processes| {
            measure(
                &processes,
                baseline.map(|(sampled_at, cpu)| (cpu, at.duration_since(sampled_at))),
            )
        });
        let usage = measurement.map(|(_, usage)| usage);
        let baseline = measurement.map(|(cpu, _)| (at, cpu)).or(baseline);
        *previous = Some(Sample {
            at,
            usage,
            baseline,
        });
        usage
    }
}

/// Returns cumulative CPU and usage for live `processes`, using `baseline` for the CPU rate.
fn measure(
    processes: &[Process],
    baseline: Option<(Duration, Duration)>,
) -> Option<(Duration, JobUsage)> {
    let count = u32::try_from(
        processes
            .iter()
            .filter(|process| process.rss.is_some())
            .count(),
    )
    .ok()
    .filter(|count| *count > 0)?;
    let rss_bytes = processes.iter().filter_map(|process| process.rss).sum();
    let cpu: Duration = processes.iter().map(|process| process.cpu).sum();
    let cpu_percent = baseline.map(|(prior_cpu, elapsed)| {
        let used = cpu.saturating_sub(prior_cpu);
        100.0 * used.as_secs_f32() / elapsed.as_secs_f32()
    });
    Some((
        cpu,
        JobUsage {
            cpu_percent,
            rss_bytes,
            processes: count,
        },
    ))
}

#[cfg(target_os = "macos")]
mod platform {
    use std::process::Command;

    use super::{Duration, Process};

    /// Collects live members of process group `leader` using macOS ps's group selector.
    pub(super) fn processes(leader: u32) -> Option<Vec<Process>> {
        let output = Command::new("/bin/ps")
            .env("LC_ALL", "C")
            .args(["-S", "-g", &leader.to_string(), "-o", "state=,time=,rss="])
            .output()
            .ok()?;
        output.status.success().then_some(())?;
        let output = std::str::from_utf8(&output.stdout).ok()?;
        Some(output.lines().filter_map(process).collect())
    }

    /// Parses one ps `line` into CPU time and RSS for a live process.
    fn process(line: &str) -> Option<Process> {
        let mut fields = line.split_ascii_whitespace();
        let state = fields.next()?;
        let (minutes, seconds) = fields.next()?.split_once(':')?;
        let (seconds, hundredths) = seconds.split_once('.')?;
        let seconds = minutes
            .parse::<u64>()
            .ok()?
            .checked_mul(60)?
            .checked_add(seconds.parse().ok()?)?;
        let cpu = Duration::from_secs(seconds).checked_add(Duration::from_millis(
            hundredths.parse::<u64>().ok()?.checked_mul(10)?,
        ))?;
        let rss = if state.starts_with('Z') {
            None
        } else {
            Some(fields.next()?.parse::<u64>().ok()?.checked_mul(1024)?)
        };
        Some(Process { cpu, rss })
    }
}

#[cfg(target_os = "linux")]
mod platform {
    use super::{Duration, Process};

    /// Reads the counters of every process in the group of `leader`, or
    /// `None` when `/proc` can't be read. The group comes from each stat
    /// line and never from rustix's `getpgid`, which asserts that a group
    /// is above zero, while a kernel thread's is zero.
    pub(super) fn processes(leader: u32) -> Option<Vec<Process>> {
        let entries = std::fs::read_dir("/proc").ok()?;
        Some(
            entries
                .filter_map(Result::ok)
                .filter_map(|entry| process(entry.file_name().to_str()?.parse().ok()?, leader))
                .collect(),
        )
    }

    /// Returns live counters for `pid` if it still belongs to `leader`'s group.
    fn process(pid: u32, leader: u32) -> Option<Process> {
        let stat = std::fs::read(format!("/proc/{pid}/stat")).ok()?;
        let stat = String::from_utf8_lossy(&stat);
        let (_, fields) = stat.rsplit_once(')')?;
        let mut fields = fields.split_ascii_whitespace();
        let state = fields.next()?;
        if fields.nth(1)?.parse::<u32>().ok()? != leader {
            return None;
        }
        let cpu = cpu(&mut fields)?;
        let rss = rss(state, &mut fields)?;
        Some(Process { cpu, rss })
    }

    /// Parses CPU time from `fields`, advancing past the four tick counters.
    fn cpu(fields: &mut std::str::SplitAsciiWhitespace<'_>) -> Option<Duration> {
        let user = fields.nth(8)?.parse::<u64>().ok()?;
        let system = fields.next()?.parse::<u64>().ok()?;
        let child_user = fields.next()?.parse::<u64>().ok()?;
        let child_system = fields.next()?.parse::<u64>().ok()?;
        let ticks = user
            .checked_add(system)?
            .checked_add(child_user)?
            .checked_add(child_system)?;
        let hz = rustix::param::clock_ticks_per_second();
        Some(
            Duration::from_secs(ticks / hz) + Duration::from_nanos(ticks % hz * 1_000_000_000 / hz),
        )
    }

    /// Parses RSS from `fields` for `state`, returning no RSS for dead processes.
    #[expect(
        clippy::option_option,
        reason = "None is an unreadable stat line, Some(None) a dead process with no RSS"
    )]
    fn rss(state: &str, fields: &mut std::str::SplitAsciiWhitespace<'_>) -> Option<Option<u64>> {
        if matches!(state, "Z" | "X") {
            Some(None)
        } else {
            let pages = fields.nth(6)?.parse::<u64>().ok()?;
            Some(Some(pages.checked_mul(
                u64::try_from(rustix::param::page_size()).ok()?,
            )?))
        }
    }
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;

    use super::{Duration, Group, Instant, Process};

    /// Returns one process with the given cumulative CPU seconds and a fixed RSS.
    fn counters(seconds: u64) -> Vec<Process> {
        vec![Process {
            cpu: Duration::from_secs(seconds),
            rss: Some(1024),
        }]
    }

    /// A second reader within one second shares the first group's sample.
    #[test]
    fn job_detail_reuses_recent_group_samples() {
        let group = Group::new(0);
        let at = Instant::now();
        let reads = Cell::new(0);
        let read = || {
            reads.set(reads.get() + 1);
            Some(counters(1))
        };
        let first = group.sample(|| at, read).unwrap();
        let second = group
            .sample(|| at + Duration::from_millis(500), read)
            .unwrap();
        assert_eq!(reads.get(), 1);
        assert_eq!(first, second);
    }

    /// The first sample after a long gap reports memory and resets the CPU baseline.
    #[test]
    fn job_detail_resets_stale_group_baselines() {
        let group = Group::new(0);
        let first = Instant::now();
        let later = first + Duration::from_secs(6);
        group.sample(|| first, || Some(counters(1))).unwrap();
        let reset = group.sample(|| later, || Some(counters(4))).unwrap();
        assert_eq!(reset.cpu_percent, None);
        assert_eq!(reset.rss_bytes, 1024);
        let next = group
            .sample(|| later + Duration::from_secs(2), || Some(counters(5)))
            .unwrap();
        assert_eq!(next.cpu_percent, Some(50.0));
    }
}
