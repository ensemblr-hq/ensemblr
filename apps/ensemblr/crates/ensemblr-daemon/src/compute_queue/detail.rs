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
    let shared = Arc::clone(shared);
    tokio::task::spawn_blocking(move || read_detail(&shared, job))
        .await
        .map_err(|error| {
            tracing::warn!(%job, %error, "couldn't read a queue job's details");
            Failure::Internal
        })?
}

/// Reads history and working directory for `job` in `shared`, then samples its group.
/// The queue lock is released before any process inspection.
///
/// # Errors
///
/// Returns `unknown_job` if the queue forgot this job, or `internal` if its history cannot be read.
fn read_detail(shared: &Shared, job: JobId) -> Result<JobDetail, Failure> {
    let unknown = || Failure::Agent(AgentFailure::UnknownJob { job });
    let (mut detail, group) = {
        let inner = lock(&shared.agent.queue.inner);
        let known = inner
            .jobs
            .iter()
            .find(|known| known.view.id == job)
            .ok_or_else(unknown)?;
        let history = history::read(
            &shared.state.store(),
            history::key(known),
            known
                .ended_at
                .map(|ended_at| (ended_at, known.history_row.unwrap_or(i64::MAX))),
        )
        .map_err(|error| {
            tracing::warn!(%job, %error, "couldn't read a queue job's history");
            Failure::Internal
        })?;
        let dir = (!known.folder.as_os_str().is_empty())
            .then(|| known.folder.to_string_lossy().into_owned());
        (
            JobDetail {
                job,
                worktree: known.child.clone(),
                dir,
                history,
                usage: None,
            },
            known.group.clone(),
        )
    };
    if let Some(group) = group {
        let sample = group.read();
        let inner = lock(&shared.agent.queue.inner);
        let known = inner
            .jobs
            .iter()
            .find(|known| known.view.id == job)
            .ok_or_else(unknown)?;
        if known.group.is_some() {
            detail.usage = sample;
        }
    }
    Ok(detail)
}

/// A running group and its previous successful sample, if a card read it.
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

/// A group snapshot used to compute CPU deltas on the next read.
#[derive(Debug)]
struct Sample {
    at: Instant,
    cpu: Duration,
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
        let mut previous = lock(&self.previous);
        let processes = platform::processes(self.leader)?;
        let count = u32::try_from(
            processes
                .iter()
                .filter(|process| process.rss.is_some())
                .count(),
        )
        .ok()
        .filter(|count| *count > 0)?;
        let rss_bytes = processes.iter().filter_map(|process| process.rss).sum();
        let at = Instant::now();
        let cpu: Duration = processes.iter().map(|process| process.cpu).sum();
        let cpu_percent = previous.as_ref().and_then(|prior| {
            let elapsed = at.duration_since(prior.at);
            if elapsed.is_zero() {
                return None;
            }
            let used = cpu.saturating_sub(prior.cpu);
            Some(100.0 * used.as_secs_f32() / elapsed.as_secs_f32())
        });
        *previous = Some(Sample { at, cpu });
        Some(JobUsage {
            cpu_percent,
            rss_bytes,
            processes: count,
        })
    }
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
    use rustix::process::{Pid, getpgid};

    use super::{Duration, Process};

    /// Enumerates process group `leader`, then reads counters only for its members.
    pub(super) fn processes(leader: u32) -> Option<Vec<Process>> {
        let group = Pid::from_raw(i32::try_from(leader).ok()?)?;
        let entries = std::fs::read_dir("/proc").ok()?;
        Some(
            entries
                .filter_map(Result::ok)
                .filter_map(|entry| {
                    let pid = Pid::from_raw(entry.file_name().to_str()?.parse().ok()?)?;
                    (getpgid(Some(pid)).ok()? == group).then_some(())?;
                    process(u32::try_from(pid.as_raw_pid()).ok()?, leader)
                })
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
