//! Percentiles, window means and growth. CPU is judged on window means
//! from cumulative nanosecond counters on every supported platform.

use std::time::Instant;

use crate::proc::{PERIOD, Sample};

/// `value` as a float, for a report.
#[expect(clippy::cast_precision_loss, reason = "a measurement, not money")]
pub(crate) const fn float(value: u64) -> f64 {
    value as f64
}

/// The nearest-rank percentile of `sorted`, `sorted[⌈p·n⌉ − 1]`, with `p`
/// in thousandths. `None` when it is empty.
pub(crate) fn percentile<T: Copy>(sorted: &[T], per_mille: usize) -> Option<T> {
    let rank = (per_mille * sorted.len()).div_ceil(1000);
    sorted.get(rank.max(1) - 1).copied()
}

/// The samples taken from `start` to `end`, both included.
pub(crate) fn window(samples: &[Sample], start: Instant, end: Instant) -> &[Sample] {
    let from = samples.partition_point(|sample| sample.at < start);
    let to = samples.partition_point(|sample| sample.at <= end);
    samples.get(from..to).unwrap_or_default()
}

/// A process's CPU from one sample to a later one, in % of one core.
fn cpu(from: &Sample, to: &Sample, cpu_ns: fn(&Sample) -> u64) -> Option<f64> {
    let wall = to.at.checked_duration_since(from.at)?.as_secs_f64();
    if wall <= 0.0 {
        return None;
    }
    let used = float(cpu_ns(to).saturating_sub(cpu_ns(from))) / 1e9;
    Some(used / wall * 100.0)
}

/// A process's mean CPU over `window`, its first sample to its last, in %
/// of one core.
pub(crate) fn mean_cpu(window: &[Sample], cpu_ns: fn(&Sample) -> u64) -> Option<f64> {
    cpu(window.first()?, window.last()?, cpu_ns)
}

/// The p95 of the daemon's CPU over the 1-second spans of `window`.
pub(crate) fn daemon_cpu_p95_of_seconds(window: &[Sample]) -> Option<f64> {
    let per_span = usize::try_from(1000 / PERIOD.as_millis()).unwrap_or(1);
    let starts: Vec<_> = window.iter().step_by(per_span).collect();
    let mut spans: Vec<f64> = starts
        .windows(2)
        .filter_map(|pair| match pair {
            [from, to] => cpu(from, to, |sample| sample.daemon_cpu_ns),
            _ => None,
        })
        .collect();
    spans.sort_by(f64::total_cmp);
    percentile(&spans, 950)
}

/// The daemon's largest RSS in `window`, in bytes.
pub(crate) fn max_rss(window: &[Sample]) -> Option<u64> {
    window.iter().map(|sample| sample.daemon_rss).max()
}

/// The daemon's RSS at `at`: the last sample taken by then, in bytes.
pub(crate) fn rss_at(samples: &[Sample], at: Instant) -> Option<u64> {
    let taken = samples.partition_point(|sample| sample.at <= at);
    taken
        .checked_sub(1)
        .and_then(|last| samples.get(last))
        .map(|sample| sample.daemon_rss)
}

/// The daemon's median RSS in `window`, in bytes.
fn median_rss(window: &[Sample]) -> Option<u64> {
    let mut rss: Vec<_> = window.iter().map(|sample| sample.daemon_rss).collect();
    rss.sort_unstable();
    percentile(&rss, 500)
}

/// How much the median RSS of `last` exceeds that of `baseline`, in %.
pub(crate) fn rss_growth(baseline: &[Sample], last: &[Sample]) -> Option<f64> {
    let base = median_rss(baseline)?;
    let end = median_rss(last)?;
    (base > 0).then(|| (float(end) / float(base) - 1.0) * 100.0)
}

/// The daemon's RSS once a second: the first sample of each second since
/// `epoch`, and its bytes.
pub(crate) fn rss_series(samples: &[Sample], epoch: Instant) -> Vec<(u64, u64)> {
    let mut series: Vec<(u64, u64)> = Vec::new();
    for sample in samples {
        let second = sample.at.saturating_duration_since(epoch).as_secs();
        if series.last().is_none_or(|(last, _)| *last < second) {
            series.push((second, sample.daemon_rss));
        }
    }
    series
}

#[cfg(test)]
mod tests {
    use std::time::{Duration, Instant};

    use super::{
        daemon_cpu_p95_of_seconds, max_rss, mean_cpu, percentile, rss_at, rss_growth, rss_series,
        window,
    };
    use crate::proc::Sample;

    fn daemon(sample: &Sample) -> u64 {
        sample.daemon_cpu_ns
    }

    /// Samples every 100 ms from `epoch`: the daemon uses `cpu_ns(i)`
    /// nanoseconds in all by sample `i`, at `rss(i)` bytes.
    fn samples(
        epoch: Instant,
        count: u32,
        cpu_ns: impl Fn(u64) -> u64,
        rss: impl Fn(u64) -> u64,
    ) -> Vec<Sample> {
        (0..count)
            .map(|i| Sample {
                at: epoch + Duration::from_millis(100) * i,
                daemon_cpu_ns: cpu_ns(i.into()),
                daemon_rss: rss(i.into()),
                bench_cpu_ns: 0,
            })
            .collect()
    }

    #[test]
    fn the_rss_at_an_instant_is_the_last_sample_by_then() {
        let epoch = Instant::now();
        let taken = samples(epoch, 5, |_| 0, |i| 1000 + i);

        assert_eq!(
            rss_at(&taken, epoch + Duration::from_millis(250)),
            Some(1002)
        );
        assert_eq!(rss_at(&taken, epoch + Duration::from_secs(9)), Some(1004));
        assert_eq!(rss_at(&taken, epoch), Some(1000));
        assert_eq!(rss_at(&taken[1..], epoch), None);
    }

    #[test]
    fn percentiles_take_the_nearest_rank() {
        let hundred: Vec<u64> = (1..=100).collect();

        assert_eq!(percentile(&hundred, 990), Some(99));
        assert_eq!(percentile(&hundred, 500), Some(50));
        assert_eq!(percentile(&hundred, 1000), Some(100));
        assert_eq!(percentile(&[7_u64], 990), Some(7));
        assert_eq!(percentile(&[1_u64, 2, 3], 0), Some(1));
        assert_eq!(percentile::<u64>(&[], 990), None);
        // ⌈0.99 · 10⌉ = 10: with few samples p99 is the slowest.
        let ten: Vec<u64> = (1..=10).collect();
        assert_eq!(percentile(&ten, 990), Some(10));
    }

    #[test]
    fn cpu_is_the_mean_over_the_window_not_one_sample() {
        let epoch = Instant::now();
        // 50 ms of CPU per 100 ms: half a core; then idle.
        let all = samples(epoch, 31, |i| i.min(20) * 50_000_000, |_| 1);

        let busy = window(&all, epoch, epoch + Duration::from_secs(2));
        let idle = window(
            &all,
            epoch + Duration::from_secs(2),
            epoch + Duration::from_secs(3),
        );

        assert_eq!(busy.len(), 21);
        assert!((mean_cpu(busy, daemon).unwrap() - 50.0).abs() < 1e-9);
        assert!(mean_cpu(idle, daemon).unwrap().abs() < 1e-9);
        assert!(mean_cpu(&busy[..1], daemon).is_none());
    }

    #[test]
    fn cpu_nanoseconds_are_compared_to_wall_nanoseconds() {
        let epoch = Instant::now();
        let samples = [
            Sample {
                at: epoch,
                daemon_cpu_ns: 1_000_000_000,
                daemon_rss: 1,
                bench_cpu_ns: 0,
            },
            Sample {
                at: epoch + Duration::from_secs(1),
                daemon_cpu_ns: 1_500_000_000,
                daemon_rss: 1,
                bench_cpu_ns: 0,
            },
        ];

        assert_eq!(
            mean_cpu(&samples, |sample| sample.daemon_cpu_ns),
            Some(50.0)
        );
    }

    #[test]
    fn two_busy_seconds_in_twenty_show_in_the_p95_of_seconds() {
        let epoch = Instant::now();
        // Idle for 18 seconds, then a whole core for 2.
        let all = samples(epoch, 201, |i| i.saturating_sub(180) * 100_000_000, |_| 1);

        let p95 = daemon_cpu_p95_of_seconds(&all).unwrap();

        assert!((p95 - 100.0).abs() < 1e-9, "{p95}");
    }

    #[test]
    fn rss_growth_compares_medians() {
        let epoch = Instant::now();
        // 100 bytes for a minute, one spike, then 105.
        let all = samples(
            epoch,
            1200,
            |_| 0,
            |i| match i {
                300 => 1_000,
                i if i < 600 => 100,
                _ => 105,
            },
        );

        let baseline = window(&all, epoch, epoch + Duration::from_secs(60));
        let last = window(
            &all,
            epoch + Duration::from_secs(60),
            epoch + Duration::from_secs(120),
        );

        assert!((rss_growth(baseline, last).unwrap() - 5.0).abs() < 1e-9);
        assert_eq!(max_rss(baseline), Some(1_000));
    }

    #[test]
    fn the_rss_series_keeps_one_sample_a_second() {
        let epoch = Instant::now();
        let all = samples(epoch, 25, |_| 0, |i| i);

        assert_eq!(rss_series(&all, epoch), [(0, 0), (1, 10), (2, 20)]);
    }
}
