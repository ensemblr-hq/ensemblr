//! [`Presence`]: whether the files a Task made are still where it left them.
//! The Task view checks every few seconds while it exists, and at once when
//! its history says the Task created or changed a file, off the main
//! thread. A file not checked yet counts as there, so nothing flickers
//! while the first check runs. One check runs at a time, so a folder on a
//! mount that stopped answering holds up one background thread, not one
//! more every few seconds.
//!
//! The UI looks at the files itself: they are on this machine, the daemon
//! named them, and it reads them for their previews already (ADR 0031).

use std::collections::HashSet;
use std::fs;
use std::mem;
use std::path::PathBuf;
use std::time::Duration;

use gpui::{AppContext as _, Context, EventEmitter, Task};

use crate::model::outputs::flipped;

/// How often the files are checked again.
pub(crate) const RECHECK: Duration = Duration::from_secs(3);

/// The files that went, or came back, since the last check.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Flipped(pub(crate) Vec<PathBuf>);

/// Which of one Task's files are gone.
pub(crate) struct Presence {
    /// The files to check.
    watched: HashSet<PathBuf>,
    /// How many times the history said the Task created or changed a file,
    /// as of the last [`Presence::watch`].
    touches: usize,
    flips: u64,
    /// The ones the last check found gone.
    gone: HashSet<PathBuf>,
    /// Whether a check is under way.
    checking: bool,
    /// Whether another check is due once the one under way is done.
    again: bool,
    /// The last check started.
    last_check: Option<Task<()>>,
    _polling: Task<()>,
}

impl EventEmitter<Flipped> for Presence {}

impl Presence {
    pub(crate) fn new(cx: &mut Context<'_, Self>) -> Self {
        let polling = cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor().timer(RECHECK).await;
                if this.update(cx, Self::check).is_err() {
                    break;
                }
            }
        });
        Self {
            watched: HashSet::new(),
            touches: 0,
            flips: 0,
            gone: HashSet::new(),
            checking: false,
            again: false,
            last_check: None,
            _polling: polling,
        }
    }

    /// Number of presence changes found by checks.
    pub(crate) const fn flips(&self) -> u64 {
        self.flips
    }

    /// The files found gone.
    pub(crate) const fn gone(&self) -> &HashSet<PathBuf> {
        &self.gone
    }

    /// Checks `paths` from now on, instead of the files it checked before.
    /// `touches` is how many times the history says the Task created or
    /// changed a file: when it grew, or a path is new, the files are
    /// checked at once, since a file found gone may have been written again.
    pub(crate) fn watch(
        &mut self,
        paths: HashSet<PathBuf>,
        touches: usize,
        cx: &mut Context<'_, Self>,
    ) {
        let due = touches > self.touches || paths.iter().any(|path| !self.watched.contains(path));
        self.touches = touches;
        if paths != self.watched {
            self.watched = paths;
            let watched = &self.watched;
            self.gone.retain(|path| watched.contains(path));
        }
        if due {
            self.check(cx);
        }
    }

    /// Looks for each file off the main thread, and says which flipped once
    /// it knows. While a check is under way, another follows it.
    pub(crate) fn check(&mut self, cx: &mut Context<'_, Self>) {
        if self.watched.is_empty() {
            return;
        }
        if self.checking {
            self.again = true;
            return;
        }
        self.checking = true;
        let paths: Vec<PathBuf> = self.watched.iter().cloned().collect();
        // A link counts as there, as the daemon counts it (ADR 0057).
        let looked = cx.background_spawn(async move {
            paths
                .into_iter()
                .filter(|path| fs::symlink_metadata(path).is_err())
                .collect::<HashSet<PathBuf>>()
        });
        self.last_check = Some(cx.spawn(async move |this, cx| {
            let missing = looked.await;
            let _closed = this.update(cx, |this, cx| {
                this.checking = false;
                this.found(missing, cx);
                if mem::take(&mut this.again) {
                    this.check(cx);
                }
            });
        }));
    }

    /// Takes `missing` as the files gone, but for those no longer checked.
    fn found(&mut self, missing: HashSet<PathBuf>, cx: &mut Context<'_, Self>) {
        let missing: HashSet<PathBuf> = missing
            .into_iter()
            .filter(|path| self.watched.contains(path))
            .collect();
        let flipped = flipped(&self.gone, &missing);
        if flipped.is_empty() {
            return;
        }
        self.gone = missing;
        self.flips += 1;
        cx.emit(Flipped(flipped));
        cx.notify();
    }
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;
    use std::collections::HashSet;
    use std::fs;
    use std::rc::Rc;

    use gpui::{AppContext as _, TestAppContext};

    use super::{Flipped, Presence, RECHECK};

    #[gpui::test]
    fn a_file_found_gone_flips_and_flips_back_when_it_returns(cx: &mut TestAppContext) {
        let directory = tempfile::tempdir().unwrap();
        let report = directory.path().join("report.md");
        fs::write(&report, "# Report").unwrap();
        let presence = cx.new(Presence::new);
        let heard = Rc::new(RefCell::new(Vec::new()));
        let kept = Rc::clone(&heard);
        let _subscription = cx.update(|cx| {
            cx.subscribe(&presence, move |_, flipped: &Flipped, _| {
                kept.borrow_mut().push(flipped.clone());
            })
        });

        presence.update(cx, |presence, cx| {
            presence.watch(HashSet::from([report.clone()]), 1, cx);
        });
        cx.run_until_parked();
        assert!(presence.read_with(cx, |presence, _| presence.gone().is_empty()));

        fs::remove_file(&report).unwrap();
        cx.executor().advance_clock(RECHECK);
        cx.run_until_parked();
        assert!(presence.read_with(cx, |presence, _| presence.gone().contains(&report)));

        fs::write(&report, "# Report, restored").unwrap();
        cx.executor().advance_clock(RECHECK);
        cx.run_until_parked();
        assert!(presence.read_with(cx, |presence, _| presence.gone().is_empty()));
        assert_eq!(
            *heard.borrow(),
            [Flipped(vec![report.clone()]), Flipped(vec![report])]
        );
    }

    #[gpui::test]
    fn a_new_file_is_checked_at_once_and_counts_as_there_until_then(cx: &mut TestAppContext) {
        let directory = tempfile::tempdir().unwrap();
        let never = directory.path().join("never-made.png");
        let presence = cx.new(Presence::new);

        presence.update(cx, |presence, cx| {
            presence.watch(HashSet::from([never.clone()]), 1, cx);
            assert!(presence.gone().is_empty());
        });
        cx.run_until_parked();

        assert!(presence.read_with(cx, |presence, _| presence.gone().contains(&never)));
        presence.update(cx, |presence, cx| presence.watch(HashSet::new(), 1, cx));
        assert!(presence.read_with(cx, |presence, _| presence.gone().is_empty()));
    }

    #[gpui::test]
    fn a_file_written_again_after_it_was_found_gone_is_back_at_once(cx: &mut TestAppContext) {
        let directory = tempfile::tempdir().unwrap();
        let report = directory.path().join("report.md");
        let presence = cx.new(Presence::new);
        let watched = HashSet::from([report.clone()]);
        presence.update(cx, |presence, cx| presence.watch(watched.clone(), 1, cx));
        cx.run_until_parked();
        assert!(presence.read_with(cx, |presence, _| presence.gone().contains(&report)));

        // A later turn writes it again: the same path, one more touch, and
        // no tick of the clock.
        fs::write(&report, "# Report").unwrap();
        presence.update(cx, |presence, cx| presence.watch(watched, 2, cx));
        cx.run_until_parked();

        assert!(presence.read_with(cx, |presence, _| presence.gone().is_empty()));
    }

    #[gpui::test]
    fn a_check_asked_for_while_one_runs_follows_it(cx: &mut TestAppContext) {
        let directory = tempfile::tempdir().unwrap();
        let report = directory.path().join("report.md");
        fs::write(&report, "# Report").unwrap();
        let presence = cx.new(Presence::new);

        presence.update(cx, |presence, cx| {
            presence.watch(HashSet::from([report.clone()]), 1, cx);
            assert!(presence.checking);
            presence.check(cx);
            assert!(presence.again);
        });
        fs::remove_file(&report).unwrap();
        cx.run_until_parked();

        presence.read_with(cx, |presence, _| {
            assert!(!presence.checking && !presence.again);
            assert!(presence.gone().contains(&report));
        });
    }
}
