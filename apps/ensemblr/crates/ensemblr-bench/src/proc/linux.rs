//! Linux process counters from `/proc`.

use std::fs;

use super::ProcessSample;

/// The CPU time of every thread of a process, user and system, in clock
/// ticks: fields 14 and 15 of `/proc/<pid>/stat`, counted after the last
/// `)` because the command name may hold spaces and parentheses.
fn cpu_ticks(stat: &str) -> Option<u64> {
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

/// The CPU time of process `pid`'s PTY threads, in nanoseconds.
#[expect(
    clippy::unnecessary_wraps,
    reason = "the shared macOS signature returns None when PTY CPU is unavailable"
)]
pub(crate) fn pty_cpu_ns(pid: u32) -> Option<u64> {
    let ticks: u64 = fs::read_dir(format!("/proc/{pid}/task"))
        .ok()
        .into_iter()
        .flatten()
        .flatten()
        .filter(|thread| {
            fs::read_to_string(thread.path().join("comm"))
                .is_ok_and(|name| name.starts_with(PTY_THREADS))
        })
        .filter_map(|thread| cpu_ticks(&fs::read_to_string(thread.path().join("stat")).ok()?))
        .sum();
    Some(ticks_to_ns(ticks))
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

/// One process's counters now.
pub(super) fn read(pid: u32) -> Option<ProcessSample> {
    let stat = fs::read_to_string(format!("/proc/{pid}/stat")).ok()?;
    let status = fs::read_to_string(format!("/proc/{pid}/status")).ok()?;
    Some(ProcessSample {
        cpu_ns: ticks_to_ns(cpu_ticks(&stat)?),
        rss: kib_field(&status, "VmRSS")?,
    })
}

fn ticks_to_ns(ticks: u64) -> u64 {
    let per_second = rustix::param::clock_ticks_per_second().max(1);
    let nanos = u128::from(ticks) * 1_000_000_000 / u128::from(per_second);
    u64::try_from(nanos).unwrap_or(u64::MAX)
}

#[cfg(test)]
mod tests {
    use super::{cpu_ticks, kib_field, pty_cpu_ns};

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

        let counted = pty_cpu_ns(std::process::id()).unwrap();

        stop.send(()).unwrap();
        busy.join().unwrap();
        assert!(counted > 0, "{counted}");
        let left = (0..200).any(|_| {
            std::thread::sleep(std::time::Duration::from_millis(10));
            pty_cpu_ns(std::process::id()) == Some(0)
        });
        assert!(left, "a joined PTY thread is still counted after 2 s");
        assert_eq!(pty_cpu_ns(u32::MAX), Some(0));
    }
}
