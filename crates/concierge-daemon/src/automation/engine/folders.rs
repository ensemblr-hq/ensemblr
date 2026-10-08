//! The part of the engine that follows watched Folders: which changes are a
//! Run's own, and the Folders still being set up.

use std::collections::HashMap;
use std::time::Duration;

use concierge_core::{AutomationId, TriggerKind};
use concierge_protocol::TaskStatus;
use tokio::task;
use tokio::time::Instant;

use super::{Change, Engine, Setup};
use crate::registry::Shared;

/// How often a Run that was at work lately is looked at, to tell when it
/// stops.
const SAMPLE: Duration = Duration::from_millis(200);

impl Engine {
    /// Notes that `automation`'s Run is at work at `now`.
    pub(super) fn note_at_work(&mut self, automation: AutomationId, now: Instant) {
        if self.busy.is_empty() {
            self.next_sample = now + SAMPLE;
        }
        self.busy.at_work(automation, now);
    }

    /// Takes in how setting a Folder up went, and answers the saves that
    /// were waiting for it.
    pub(super) fn setup(&mut self, setup: Setup) {
        let folder = setup.folder().to_owned();
        if self.watching.finished(setup, Instant::now(), self.tick) {
            self.publish();
        }
        for mut waiting in std::mem::take(&mut self.waiting) {
            waiting.folders.remove(&folder);
            if waiting.folders.is_empty() {
                // The saver may have given up waiting.
                let _gone = waiting.answer.send(());
            } else {
                self.waiting.push(waiting);
            }
        }
    }

    pub(super) fn change(&mut self, change: Change) {
        let now = Instant::now();
        let was_quiet = self.busy.is_empty();
        let (watching, busy) = (&mut self.watching, &mut self.busy);
        let (firing, shared) = (&self.firing, &self.registry.shared);
        watching.observe(change, now, |automation| {
            busy.is_busy(automation, now, at_work(firing, shared, automation))
        });
        if was_quiet && !self.busy.is_empty() {
            self.next_sample = now + SAMPLE;
        }
    }

    /// Looks at the Runs that were at work lately: one still at work keeps
    /// its changes its own, one that stopped lets them count again after the
    /// quiet spell.
    pub(super) fn sample(&mut self) {
        let now = Instant::now();
        for automation in self.busy.automations() {
            if at_work(&self.firing, &self.registry.shared, automation) {
                self.busy.at_work(automation, now);
            }
        }
        self.busy.expire(now);
        self.next_sample = now + SAMPLE;
    }

    /// Fires every watched Folder whose changes have settled.
    pub(super) fn settle(&mut self) {
        let now = Instant::now();
        for automation in self.watching.debounce.settled(now) {
            let working = at_work(&self.firing, &self.registry.shared, automation);
            if self.busy.is_busy(automation, now, working) {
                tracing::debug!(%automation, "a watched Folder changed while its Run works");
                continue;
            }
            self.fire(automation, TriggerKind::WatchedFolder, Vec::new());
        }
    }
}

/// Whether `automation` has a Run starting or at work, whatever started it
/// (a Trigger, Run now or the terminal command).
fn at_work(
    firing: &HashMap<task::Id, AutomationId>,
    shared: &Shared,
    automation: AutomationId,
) -> bool {
    firing.values().any(|starting| *starting == automation)
        || shared.triggers.newest_task(automation).is_some_and(|task| {
            matches!(
                shared.status(task),
                TaskStatus::Working | TaskStatus::AwaitingApproval
            )
        })
}
