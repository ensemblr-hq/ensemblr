//! macOS process counters from `proc_pid_rusage`.

use std::mem::MaybeUninit;
use std::sync::OnceLock;

use super::ProcessSample;

/// One process's counters now.
pub(super) fn read(pid: u32) -> Option<ProcessSample> {
    let usage = usage(pid)?;
    Some(ProcessSample {
        cpu_ns: absolute_to_ns(usage.ri_user_time.saturating_add(usage.ri_system_time))?,
        rss: usage.ri_resident_size,
    })
}

/// macOS does not expose the daemon's PTY worker threads through the
/// process-level API used by the benchmark.
pub(crate) const fn pty_cpu_ns(_pid: u32) -> Option<u64> {
    None
}

#[expect(
    unsafe_code,
    reason = "libproc fills the initialized result buffer after a successful return"
)]
fn usage(pid: u32) -> Option<libc::rusage_info_v2> {
    let pid = i32::try_from(pid).ok()?;
    let mut usage = MaybeUninit::<libc::rusage_info_v2>::uninit();
    // SAFETY: `usage` points to enough aligned storage for RUSAGE_INFO_V2;
    // it is read only after libproc reports success.
    let result =
        unsafe { libc::proc_pid_rusage(pid, libc::RUSAGE_INFO_V2, usage.as_mut_ptr().cast()) };
    (result == 0).then(|| {
        // SAFETY: a successful `proc_pid_rusage` initialized the whole v2 value.
        unsafe { usage.assume_init() }
    })
}

fn absolute_to_ns(value: u64) -> Option<u64> {
    let &(numerator, denominator) = timebase()?;
    let nanos = u128::from(value)
        .checked_mul(u128::from(numerator))?
        .checked_div(u128::from(denominator))?;
    u64::try_from(nanos).ok()
}

#[expect(
    unsafe_code,
    reason = "mach writes one timebase value into the provided result buffer"
)]
#[expect(
    deprecated,
    reason = "ri_user_time and ri_system_time use Mach absolute-time units"
)]
fn timebase() -> Option<&'static (u32, u32)> {
    static TIMEBASE: OnceLock<Option<(u32, u32)>> = OnceLock::new();
    TIMEBASE
        .get_or_init(|| {
            let mut info = MaybeUninit::<libc::mach_timebase_info>::uninit();
            // SAFETY: `info` is valid output storage and is read only on success.
            let result = unsafe { libc::mach_timebase_info(info.as_mut_ptr()) };
            if result != 0 {
                return None;
            }
            // SAFETY: mach initialized `info` after its successful return.
            let info = unsafe { info.assume_init() };
            (info.denom != 0).then_some((info.numer, info.denom))
        })
        .as_ref()
}

#[cfg(test)]
mod tests {
    use std::hint::black_box;
    use std::time::{Duration, Instant};

    use super::{pty_cpu_ns, read};

    #[test]
    fn the_current_process_has_resident_memory_and_monotonic_cpu() {
        let pid = std::process::id();
        let before = read(pid).unwrap();
        let deadline = Instant::now() + Duration::from_secs(60);
        let after = loop {
            for value in 0_u64..100_000 {
                black_box(value.wrapping_mul(value));
            }
            let after = read(pid).unwrap();
            if after.cpu_ns > before.cpu_ns || Instant::now() >= deadline {
                break after;
            }
        };

        assert!(before.rss > 0);
        assert!(after.cpu_ns > before.cpu_ns, "{before:?} -> {after:?}");
    }

    #[test]
    fn a_missing_process_has_no_sample_and_pty_cpu_is_unavailable() {
        assert_eq!(read(u32::MAX), None);
        assert_eq!(pty_cpu_ns(std::process::id()), None);
    }
}
