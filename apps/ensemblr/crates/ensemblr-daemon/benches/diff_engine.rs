//! Regression guards for the diff engine (phase 10 plan §4): the
//! histogram diff of a 12,000-line file with 400 changed hunks, the word
//! diff of those hunks, the unified and split rows the app and the patch
//! text build from them, and relocating a comment across the edit.
//!
//! The diff and word steps are the gix calls `stats::side::hunks` and
//! `review::changes::engine` make, which are private to the daemon; the
//! rows and relocation are core's own functions.
//!
//! `nix develop -c cargo bench -p ensemblr-daemon --bench diff_engine`

#![expect(
    clippy::unwrap_used,
    reason = "a benchmark that can't set up fails by panicking"
)]

use std::fmt::Write as _;
use std::hint::black_box;

use criterion::{Criterion, criterion_group, criterion_main};
use ensemblr_core::review::ContentHash;
use ensemblr_core::review::anchor::{Side, anchor, relocate};
use ensemblr_core::review::hunks::{HunkSpan, LineMap};
use ensemblr_core::review::rows::{CONTEXT, Expanded, split, unified};
use gix::diff::blob::{Algorithm, Diff, Hunk, InternedInput, diff_with_slider_heuristics};

/// Lines in the file.
const LINES: usize = 12_000;
/// Hunks the edit makes.
const HUNKS: usize = 400;
/// Lines each hunk changes: 5,000 across the file.
const CHANGED: usize = 12;

/// The file before and after: Rust-like lines, every 30th line opening a
/// run of [`CHANGED`] edited ones.
fn texts() -> (String, String) {
    let (mut old, mut new) = (String::new(), String::new());
    for line in 0..LINES {
        let _ = writeln!(old, "    let value_{line} = compute(input, {line});");
        if line % (LINES / HUNKS) < CHANGED {
            let _ = writeln!(
                new,
                "    let value_{line} = compute_again(input, {line}, true);"
            );
        } else {
            let _ = writeln!(new, "    let value_{line} = compute(input, {line});");
        }
    }
    (old, new)
}

fn hunks(old: &str, new: &str) -> Vec<HunkSpan> {
    let input = InternedInput::new(old.as_bytes(), new.as_bytes());
    diff_with_slider_heuristics(Algorithm::Histogram, &input)
        .hunks()
        .map(|hunk| HunkSpan {
            old: hunk.before,
            new: hunk.after,
        })
        .collect()
}

fn words(hunks: &[HunkSpan], old: &[&str], new: &[&str]) -> u32 {
    let mut changed = 0;
    for hunk in hunks {
        let range = |range: &std::ops::Range<u32>| range.start as usize..range.end as usize;
        let (before, after) = (
            old[range(&hunk.old)].concat(),
            new[range(&hunk.new)].concat(),
        );
        let input = InternedInput::new(before.as_str(), after.as_str());
        let (mut tokens, mut diff) = (InternedInput::default(), Diff::default());
        let whole = Hunk {
            before: 0..u32::try_from(input.before.len()).unwrap(),
            after: 0..u32::try_from(input.after.len()).unwrap(),
        };
        whole.latin_word_diff(&input, &mut tokens, &mut diff);
        changed += diff.count_additions();
    }
    changed
}

fn engine(criterion: &mut Criterion) {
    let (old, new) = texts();
    let spans = hunks(&old, &new);
    assert_eq!(spans.len(), HUNKS);
    let (old_lines, new_lines): (Vec<&str>, Vec<&str>) = (
        old.split_inclusive('\n').collect(),
        new.split_inclusive('\n').collect(),
    );
    let len = u32::try_from(LINES).unwrap();

    criterion.bench_function("histogram_12k_lines_400_hunks", |bench| {
        bench.iter(|| hunks(black_box(&old), black_box(&new)));
    });
    criterion.bench_function("word_diff_400_hunks", |bench| {
        bench.iter(|| words(black_box(&spans), &old_lines, &new_lines));
    });
    criterion.bench_function("rows_unified_and_split", |bench| {
        bench.iter(|| {
            split(&unified(
                black_box(&spans),
                len,
                len,
                CONTEXT,
                &Expanded::default(),
            ))
        });
    });

    let trimmed: Vec<&str> = old.lines().collect();
    let edited: Vec<&str> = new.lines().collect();
    let at = anchor(
        Side::New,
        Some(11_990),
        ContentHash::from_bytes([1; 20]),
        &trimmed,
    );
    let map = LineMap::from_hunks(&spans);
    criterion.bench_function("relocate_through_the_map", |bench| {
        bench.iter(|| relocate(black_box(&at), Some(11_990), Some(&map), &edited));
    });
    criterion.bench_function("relocate_by_whole_file_search", |bench| {
        bench.iter(|| relocate(black_box(&at), Some(11_990), None, &edited));
    });
}

criterion_group!(benches, engine);
criterion_main!(benches);
