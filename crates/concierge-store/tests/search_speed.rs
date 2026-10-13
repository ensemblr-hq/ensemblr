//! A search over 100,000 events returns in under 100 ms.

#![expect(
    clippy::unwrap_used,
    reason = "helpers outside #[test] functions fail the test by panicking"
)]

#[allow(
    dead_code,
    reason = "each test binary uses a different part of this module"
)]
mod common;

use std::time::{Duration, Instant};

use common::{Rng, store, task, task_id};
use concierge_event::{Author, Event, TaskActivity, TaskEvent};

const EVENTS: usize = 100_000;
const TASKS: u128 = 500;
const VOCABULARY: usize = 5_000;
const BUDGET: Duration = Duration::from_millis(100);

/// Made-up text whose word counts skew the way real text does: a few words
/// are everywhere and most are rare.
struct Words(Rng);

impl Words {
    fn word(&mut self) -> String {
        let skewed = self.0.below(VOCABULARY) * self.0.below(VOCABULARY) / VOCABULARY;
        spell(skewed)
    }

    fn sentence(&mut self) -> String {
        let length = 8 + self.0.below(50);
        (0..length)
            .map(|_| self.word())
            .collect::<Vec<_>>()
            .join(" ")
    }
}

/// Word `n` of the made-up vocabulary: `ka`, `ke`, `ki`, ...
fn spell(n: usize) -> String {
    const SYLLABLES: [&str; 20] = [
        "ka", "ke", "ki", "ko", "ku", "la", "le", "li", "lo", "lu", "ma", "me", "mi", "mo", "mu",
        "ra", "re", "ri", "ro", "ru",
    ];
    let mut n = n;
    let mut word = String::new();
    loop {
        word.push_str(SYLLABLES[n % SYLLABLES.len()]);
        n /= SYLLABLES.len();
        if n == 0 {
            break word;
        }
    }
}

fn fastest(mut search: impl FnMut() -> usize) -> (Duration, usize) {
    (0..5)
        .map(|_| {
            let started = Instant::now();
            let hits = search();
            (started.elapsed(), hits)
        })
        .min()
        .unwrap()
}

#[test]
fn a_search_over_100_000_events_returns_in_under_100_ms() {
    let (_directory, mut store, _) = store();
    let mut words = Words(Rng::seeded(0x5eed));
    store
        .append_all((0..TASKS).map(|n| Event::Task(TaskEvent::Created(task(n)))))
        .unwrap();
    let mut written = 0;
    while written < EVENTS {
        let batch: Vec<Event> = (0..1_000)
            .map(|i| {
                let task = task_id(
                    u128::try_from(words.0.below(usize::try_from(TASKS).unwrap())).unwrap(),
                );
                if i % 3 == 0 {
                    Event::Activity(TaskActivity::ToolFinished {
                        task,
                        call: format!("call-{i}"),
                        output: words.sentence(),
                        failed: false,
                        refused: false,
                        subagent: None,
                    })
                } else {
                    Event::Activity(TaskActivity::Message {
                        task,
                        author: if i % 2 == 0 {
                            Author::User
                        } else {
                            Author::Claude
                        },
                        text: words.sentence(),
                        attachments: Vec::new(),
                        mentions: Vec::new(),
                        subagent: None,
                    })
                }
            })
            .collect();
        written += batch.len();
        store.append_all(batch).unwrap();
    }

    let queries = [
        spell(0),
        spell(40),
        spell(3_000),
        format!("{} {}", spell(1), spell(25)),
        spell(41)[..3].to_owned(),
    ];
    let reader = store.reader().unwrap();
    for query in queries {
        let (took, hits) = fastest(|| reader.search(&query, 20).unwrap().len());
        eprintln!("search {query:?}: {hits} hits in {took:?}");

        assert!(hits > 0, "{query:?} should match something");
        assert!(took < BUDGET, "{query:?} took {took:?}");
    }
}
