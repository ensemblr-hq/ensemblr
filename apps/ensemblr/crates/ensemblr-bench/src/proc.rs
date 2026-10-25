//! The daemon's CPU time and RSS from `/proc`, sampled at 10 Hz on a
//! thread of its own, on an absolute schedule so a slow read doesn't
//! shift the samples after it.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use crate::BenchError;

/// Between two samples.
pub(crate) const PERIOD: Duration = Duration::from_millis(100);

/// The CPU time of every thread of a process, user and system, in clock
/// ticks: fields 14 and 15 of `/proc/<pid>/stat`, counted after the last
/// `)` because the command name may hold spaces and parentheses.
pub(crate) fn cpu_ticks(stat: &str) -> Option<u64> {
    let rest = stat.get(stat.rfind(')')? + 2..)?;
    // `rest` starts at field 3, the state.
    let mut fields = rest.split_ascii_whitespace();
    let user: u64 = fields.nth(11)?.parse().ok()?;
    let system: u64 = fields.next()?.parse().ok()?;
    Some(user + system)
}

/// The prefix of the daemon's PTY threads' names, `ens-pty-r-<id8>` and
/// `ens-pty-w-<id8>` (the kernel keeps 15 bytes of a name).
const PTY_THREADS: &str = "ens-pty-";

/// The CPU time of the process `pid`'s PTY threads, in clock ticks: the
/// terminals' reading, parsing and writing (phase 9). Threads that ended
/// are no longer counted, so read it while the terminals run.
pub(crate) fn pty_ticks(pid: u32) -> u64 {
    let Ok(threads) = std::fs::read_dir(format!("/proc/{pid}/task")) else {
        return 0;
    };
    threads
        .flatten()
        .filter(|thread| {
            std::fs::read_to_string(thread.path().join("comm"))
                .is_ok_and(|name| name.starts_with(PTY_THREADS))
        })
        .filter_map(|thread| cpu_ticks(&std::fs::read_to_string(thread.path().join("stat")).ok()?))
        .sum()
}

/// The line `name` of `/proc`'s `status` or `meminfo` in bytes:
/// `VmRSS:   38212 kB`.
pub(crate) fn kib_field(text: &str, name: &str) -> Option<u64> {
    let kib = text
        .lines()
        .find_map(|line| line.strip_prefix(name)?.strip_prefix(':'))?
        .trim()
        .strip_suffix("kB")?
        .trim();
    kib.parse::<u64>().ok().map(|kib| kib * 1024)
}

/// One sample.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Sample {
    /// When it was taken.
    pub(crate) at: Instant,
    /// The daemon's CPU time, in clock ticks.
    pub(crate) daemon_ticks: u64,
    /// The daemon's RSS, in bytes.
    pub(crate) daemon_rss: u64,
    /// The bench's own CPU time, in clock ticks.
    pub(crate) bench_ticks: u64,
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
    let stat = format!("/proc/{pid}/stat");
    let status = format!("/proc/{pid}/status");
    let mut samples = Vec::new();
    let mut next = Instant::now();
    while !stop.load(Ordering::Relaxed) {
        samples.extend(read_sample(&stat, &status));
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

/// A sample now, from the daemon's `stat` and `status` files.
fn read_sample(stat: &str, status: &str) -> Option<Sample> {
    let read = |path: &str| std::fs::read_to_string(path).ok();
    let at = Instant::now();
    Some(Sample {
        at,
        daemon_ticks: cpu_ticks(&read(stat)?)?,
        daemon_rss: kib_field(&read(status)?, "VmRSS")?,
        bench_ticks: cpu_ticks(&read("/proc/self/stat")?)?,
    })
}

#[cfg(test)]
mod tests {
    use super::{Sampler, cpu_ticks, kib_field, pty_ticks};

    #[test]
    fn cpu_time_is_counted_after_a_command_name_with_spaces_and_parentheses() {
        let stat = "4242 (ens (daemon) x) S 1 4242 4242 0 -1 4194560 2711 0 0 0 \
                    1234 567 0 0 20 0 26 0 98765 2097152000 9876 18446744073709551615";

        assert_eq!(cpu_ticks(stat), Some(1234 + 567));
    }

    #[test]
    fn a_truncated_stat_has_no_cpu_time() {
        assert_eq!(cpu_ticks("4242 (daemon) S 1 2 3"), None);
        assert_eq!(cpu_ticks("4242 daemon S"), None);
    }

    #[test]
    fn rss_is_read_in_bytes() {
        let status =
            "Name:\tensemblr-daemon\nVmPeak:\t  99999 kB\nVmRSS:\t   38212 kB\nThreads:\t26\n";

        assert_eq!(kib_field(status, "VmRSS"), Some(38_212 * 1024));
        assert_eq!(kib_field("Name:\tkthreadd\n", "VmRSS"), None);
        assert_eq!(kib_field("VmRSSx: 1 kB\n", "VmRSS"), None);
    }

    #[test]
    fn only_threads_named_for_a_pty_count() {
        let (ready, readied) = std::sync::mpsc::channel();
        let (stop, stopped) = std::sync::mpsc::channel::<()>();
        let own = || {
            std::fs::read_to_string("/proc/thread-self/stat")
                .ok()
                .and_then(|stat| cpu_ticks(&stat))
                .unwrap_or_default()
        };
        let busy = std::thread::Builder::new()
            .name("ens-pty-r-0192f2a0".to_owned())
            .spawn(move || {
                // Busy until the kernel has counted two ticks of it.
                while own() < 2 {}
                ready.send(()).unwrap();
                let _stopped = stopped.recv();
            })
            .unwrap();
        readied.recv().unwrap();

        let counted = pty_ticks(std::process::id());

        stop.send(()).unwrap();
        busy.join().unwrap();
        assert!(counted >= 2, "{counted}");
        assert_eq!(
            pty_ticks(std::process::id()),
            0,
            "an ended thread counts nothing"
        );
        assert_eq!(pty_ticks(u32::MAX), 0);
    }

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
