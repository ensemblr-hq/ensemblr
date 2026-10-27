//! The daemon's process CPU time and RSS, sampled at 10 Hz on a thread of
//! its own and normalized across Linux and macOS.

#[cfg(target_os = "linux")]
mod linux;
#[cfg(target_os = "macos")]
mod macos;

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use crate::BenchError;

#[cfg(target_os = "linux")]
pub(crate) use linux::{kib_field, pty_cpu_ns};
#[cfg(target_os = "macos")]
pub(crate) use macos::pty_cpu_ns;

/// Between two samples.
pub(crate) const PERIOD: Duration = Duration::from_millis(100);

/// One process's cumulative counters now.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct ProcessSample {
    cpu_ns: u64,
    rss: u64,
}

/// One sample.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Sample {
    /// When it was taken.
    pub(crate) at: Instant,
    /// The daemon's cumulative user and system CPU time, in nanoseconds.
    pub(crate) daemon_cpu_ns: u64,
    /// The daemon's RSS, in bytes.
    pub(crate) daemon_rss: u64,
    /// The bench's cumulative user and system CPU time, in nanoseconds.
    pub(crate) bench_cpu_ns: u64,
}

/// The sampling thread.
#[derive(Debug)]
pub(crate) struct Sampler {
    stop: Arc<AtomicBool>,
    thread: JoinHandle<Vec<Sample>>,
}

impl Sampler {
    /// Starts sampling the process `pid` and this one.
    pub(crate) fn start(pid: u32) -> Result<Self, BenchError> {
        let stop = Arc::new(AtomicBool::new(false));
        let thread = thread::Builder::new()
            .name("bench-sampler".to_owned())
            .spawn({
                let stop = Arc::clone(&stop);
                move || sample(pid, &stop)
            })
            .map_err(|error| BenchError::Setup(format!("couldn't start the sampler: {error}")))?;
        Ok(Self { stop, thread })
    }

    /// Stops sampling, and answers every sample, oldest first.
    pub(crate) fn finish(self) -> Vec<Sample> {
        self.stop.store(true, Ordering::Relaxed);
        self.thread.join().unwrap_or_default()
    }
}

/// Samples until `stop`. A sample that can't be read (the daemon is
/// restarting) is skipped.
fn sample(pid: u32, stop: &AtomicBool) -> Vec<Sample> {
    let mut samples = Vec::new();
    let mut next = Instant::now();
    while !stop.load(Ordering::Relaxed) {
        samples.extend(read_sample(pid));
        next += PERIOD;
        let now = Instant::now();
        if next > now {
            thread::sleep(next - now);
        } else {
            // Behind: start again from now rather than burst.
            next = now;
        }
    }
    samples
}

/// A sample now, for the daemon and the bench.
fn read_sample(pid: u32) -> Option<Sample> {
    let at = Instant::now();
    let daemon = platform_sample(pid)?;
    let bench = platform_sample(std::process::id())?;
    Some(Sample {
        at,
        daemon_cpu_ns: daemon.cpu_ns,
        daemon_rss: daemon.rss,
        bench_cpu_ns: bench.cpu_ns,
    })
}

#[cfg(target_os = "linux")]
fn platform_sample(pid: u32) -> Option<ProcessSample> {
    linux::read(pid)
}

#[cfg(target_os = "macos")]
fn platform_sample(pid: u32) -> Option<ProcessSample> {
    macos::read(pid)
}

#[cfg(test)]
mod tests {
    use super::Sampler;

    #[test]
    fn the_sampler_reads_this_process() {
        let sampling = Sampler::start(std::process::id()).unwrap();
        std::thread::sleep(std::time::Duration::from_millis(250));

        let samples = sampling.finish();

        assert!(samples.len() >= 2, "{samples:?}");
        assert!(samples.windows(2).all(|pair| pair[0].at < pair[1].at));
        assert!(samples.iter().all(|sample| sample.daemon_rss > 0));
    }
}
