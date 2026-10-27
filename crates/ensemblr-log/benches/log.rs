//! How fast the log takes this Machine's events while many agents stream
//! (ADR 0108), and reads one subject's back, on a real disk with every
//! commit synced, as a user's database is.
//!
//! `nix develop -c cargo bench -p ensemblr-log`

#![expect(
    clippy::unwrap_used,
    reason = "a benchmark that can't set up fails by panicking"
)]

use std::hint::black_box;
use std::path::Path;
use std::time::Duration;

use criterion::{BatchSize, Criterion, Throughput, criterion_group, criterion_main};
use ensemblr_event::{Subject, SubjectKind, SystemClock};
use ensemblr_log::{LOG_V1, Log, Subjects};
use tempfile::TempDir;
use uuid::Uuid;

const KIND: SubjectKind = SubjectKind::new("bench/agent");
/// Events appended in each run.
const EVENTS: usize = 100_000;
/// Agents streaming at once, each its own subject.
const AGENTS: u128 = 50;

/// A directory on the disk the build uses, not `/tmp`, which can be memory
/// and would skip the syncs.
fn directory() -> TempDir {
    tempfile::Builder::new()
        .prefix("ensemblr-log-bench")
        .tempdir_in(env!("CARGO_TARGET_TMPDIR"))
        .unwrap()
}

fn open(path: &Path) -> Log {
    Log::open(
        path,
        &[LOG_V1],
        Subjects::Tagged { known: &[KIND] },
        SystemClock,
    )
    .unwrap()
}

fn agent(n: usize) -> Subject {
    Subject {
        kind: KIND,
        id: Uuid::from_u128(u128::try_from(n).unwrap() % AGENTS),
    }
}

/// About 300 bytes of an agent's streamed text, as an app would write it.
fn payload(n: usize) -> String {
    format!(
        r#"{{"kind":"output","agent":{},"n":{n},"text":"{}"}}"#,
        u128::try_from(n).unwrap() % AGENTS,
        "streamed text from the agent, one delta of many; ".repeat(5)
    )
}

/// Appends `EVENTS` events to `log`, `batch` to a write.
fn append(log: &mut Log, payloads: &[String], batch: usize) {
    for (start, chunk) in (0..).step_by(batch).zip(payloads.chunks(batch)) {
        log.write(|write| {
            for (n, payload) in (start..).zip(chunk) {
                write.append(Some(agent(n)), payload, None)?;
            }
            Ok::<_, ensemblr_log::LogError>(())
        })
        .unwrap();
    }
}

fn appends(c: &mut Criterion) {
    let payloads: Vec<String> = (0..EVENTS).map(payload).collect();
    let mut group = c.benchmark_group("append_100k");
    group.sample_size(10);
    group.measurement_time(Duration::from_secs(30));
    group.throughput(Throughput::Elements(u64::try_from(EVENTS).unwrap()));
    for batch in [100, 1_000] {
        group.bench_function(format!("batches_of_{batch}"), |b| {
            b.iter_batched(
                || {
                    let directory = directory();
                    let log = open(&directory.path().join("log.db"));
                    (directory, log)
                },
                |(directory, mut log)| {
                    append(&mut log, &payloads, batch);
                    (directory, log)
                },
                BatchSize::PerIteration,
            );
        });
    }
    group.finish();
}

fn subject_reads(c: &mut Criterion) {
    let directory = directory();
    let mut log = open(&directory.path().join("log.db"));
    let payloads: Vec<String> = (0..EVENTS).map(payload).collect();
    append(&mut log, &payloads, 1_000);
    let one = agent(7);
    c.bench_function("read_one_subject_of_100k", |b| {
        b.iter(|| {
            let events = log
                .table()
                .subject_events(log.connection(), black_box(one), None, usize::MAX)
                .unwrap();
            assert_eq!(events.len(), EVENTS / usize::try_from(AGENTS).unwrap());
            events
        });
    });
}

criterion_group!(benches, appends, subject_reads);
criterion_main!(benches);
