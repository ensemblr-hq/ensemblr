//! Reloads Trigger sources and drives schedules, login and wake.

use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use chrono::{DateTime, Local, Utc};
use concierge_core::{AutomationId, Trigger, TriggerKind};
use concierge_store::Reader;
use tokio::time::Instant;

use super::{
    CLOCK_KEY, Engine, LOGIN_KEY, Power, PowerEvent, Resumed, SLACK, Scheduled, WAKE_GAP,
    checkpoint, checkpoint_key, forget_checkpoint, power, resumed, taken_up_elsewhere, unfollowed,
};
use crate::automation::clock::{from_millis, to_millis};
use crate::automation::schedule::{self, Step};

impl Engine {
    /// Reads every Automation this Machine runs and follows the Trigger of
    /// each one turned on. `saved` is the Automation a save just wrote, if
    /// any. Answers the Folders that are still being set up.
    pub(super) async fn reload(&mut self, saved: Option<AutomationId>) -> HashSet<PathBuf> {
        let shared = Arc::clone(&self.registry.shared);
        let automations = match shared.store.read(Reader::automations).await {
            Ok(automations) => automations,
            Err(error) => {
                tracing::error!(%error, "the trigger engine couldn't read the Automations");
                return HashSet::new();
            }
        };
        let now = self.clock.now();
        let mut kinds = HashMap::new();
        let mut schedules = HashMap::new();
        let mut login_or_wake = Vec::new();
        let mut folders = HashMap::new();
        let followed = automations
            .iter()
            .filter(|found| shared.store.runs_here(found) && found.enabled());
        for automation in followed {
            let id = automation.id();
            kinds.insert(id, automation.trigger().kind());
            match automation.trigger() {
                Trigger::Schedule(cron) => {
                    let written = cron.cron().to_owned();
                    let known = self.schedules.get(&id);
                    let checked =
                        if taken_up_elsewhere(known, &written, self.loaded, saved == Some(id)) {
                            self.write(vec![checkpoint(id, now)]).await;
                            Some(now)
                        } else {
                            self.checkpoint(id, now, saved == Some(id)).await
                        };
                    let cron = schedule::parse_cron(&written);
                    schedules.insert(
                        id,
                        Scheduled {
                            cron,
                            checked,
                            written,
                        },
                    );
                }
                Trigger::WatchedFolder(folder) => {
                    folders.insert(id, folder.path().to_owned());
                }
                Trigger::LoginOrWake => login_or_wake.push(id),
                Trigger::LocalWebhook(_) | Trigger::TerminalCommand => {}
            }
        }
        let dropped = unfollowed(self.loaded, &self.schedules, &schedules, &automations);
        if !dropped.is_empty() {
            self.write(dropped.into_iter().map(forget_checkpoint).collect())
                .await;
        }
        self.kinds = kinds;
        self.schedules = schedules;
        self.loaded = true;
        self.login_or_wake = login_or_wake;
        let settling = self.watching.set(folders);
        self.plan();
        self.publish();
        settling
    }

    /// The checkpoint of `automation`'s schedule: the later of the one in
    /// memory, which a Run being started may not have written yet, and the
    /// stored one. A schedule without one starts counting `now`, and one the
    /// store can't be read for, with nothing in memory, answers `None`.
    ///
    /// Just `saved`, the stored one wins: the schedule counts from the save
    /// (ADR 0021), even when the one in memory is later because the clock
    /// jumped ahead and back. A Run of it that is no longer being started
    /// has written its checkpoint, and the store kept the later of that and
    /// the save's, as the save read the clock holding the lock Runs write
    /// under. A Run still being started may not have written yet, so then
    /// the later one wins as for every other schedule.
    async fn checkpoint(
        &self,
        automation: AutomationId,
        now: DateTime<Utc>,
        saved: bool,
    ) -> Option<DateTime<Utc>> {
        let store = &self.registry.shared.store;
        let stored = match store.meta(&checkpoint_key(automation)).await {
            Ok(value) => Some(
                value
                    .and_then(|value| value.parse::<u64>().ok())
                    .and_then(from_millis),
            ),
            Err(error) => {
                tracing::warn!(%error, %automation, "couldn't read a schedule's checkpoint");
                None
            }
        };
        let remembered = self
            .schedules
            .get(&automation)
            .and_then(|scheduled| scheduled.checked);
        let starting = self.firing.values().any(|firing| *firing == automation);
        match resumed(stored, remembered, saved && !starting) {
            Resumed::At(checked) => Some(checked),
            Resumed::New => {
                self.write(vec![checkpoint(automation, now)]).await;
                Some(now)
            }
            Resumed::Unread => None,
        }
    }

    /// Reads again the checkpoint of every schedule whose last read failed.
    async fn reread_checkpoints(&mut self) {
        let unread: Vec<AutomationId> = self
            .schedules
            .iter()
            .filter(|(_, scheduled)| scheduled.checked.is_none())
            .map(|(automation, _)| *automation)
            .collect();
        if unread.is_empty() {
            return;
        }
        let now = self.clock.now();
        for automation in unread {
            let checked = self.checkpoint(automation, now, false).await;
            if let Some(scheduled) = self.schedules.get_mut(&automation) {
                scheduled.checked = checked;
            }
        }
        self.publish();
    }

    /// Fires every login-or-wake Automation if this is a new login.
    /// `token` is the login's, or `None` when nothing says which it is.
    pub(super) async fn login(&mut self, token: Option<String>) {
        let Some(token) = token else {
            tracing::warn!("couldn't tell which login this is, so login won't fire Automations");
            return;
        };
        match self.registry.shared.store.meta(LOGIN_KEY).await {
            Ok(Some(last)) if power::same_login(&last, &token) => {
                tracing::debug!("the same login as before: the daemon restarted");
                return;
            }
            Ok(_) => {}
            Err(error) => {
                tracing::warn!(%error, "couldn't read the last login, so login won't fire Automations");
                return;
            }
        }
        tracing::info!(automations = self.login_or_wake.len(), "a new login");
        let meta = vec![(LOGIN_KEY.to_owned(), token)];
        if self.login_or_wake.is_empty() {
            self.write(meta).await;
            return;
        }
        for automation in self.login_or_wake.clone() {
            self.fire(automation, TriggerKind::LoginOrWake, meta.clone());
        }
    }

    /// Handles a power notification. A missed notification only rechecks schedules
    /// because it does not establish that the Machine woke.
    pub(super) async fn power(&mut self, power: Power) {
        match power {
            Power::Event(PowerEvent::Woke) => {
                let now = self.clock.now();
                let recent = self
                    .last_wake
                    .is_some_and(|last| now >= last && now - last < WAKE_GAP);
                if recent {
                    tracing::debug!(
                        "woke again within moments; login-or-wake Automations don't fire twice"
                    );
                } else {
                    tracing::info!("the machine woke");
                    self.last_wake = Some(now);
                    for automation in self.login_or_wake.clone() {
                        self.fire(automation, TriggerKind::LoginOrWake, Vec::new());
                    }
                }
                self.evaluate(now).await;
            }
            Power::Event(PowerEvent::Sleeping) => tracing::debug!("the machine is suspending"),
            Power::Missed => self.evaluate(self.clock.now()).await,
            Power::Gone => {
                if self.detecting_power {
                    self.wake_problem = Some(
                        "Only logging in starts a Run on this computer. Concierge can't \
                         detect waking from sleep."
                            .to_owned(),
                    );
                    self.publish();
                }
            }
        }
    }

    /// The regular check: schedules against the wall clock, and Folders
    /// that couldn't be watched.
    pub(super) async fn tick(&mut self) {
        let now = Instant::now();
        if now >= self.next_tick {
            self.next_tick = now + self.tick;
            if self.watching.retry(now) {
                self.publish();
            }
        }
        self.reread_checkpoints().await;
        self.evaluate(self.clock.now()).await;
    }

    /// Fires every schedule that is due at `now`, once, unless the clock
    /// can't be trusted.
    async fn evaluate(&mut self, now: DateTime<Utc>) {
        if self.clock_is_synced(now).await {
            self.fire_due(now).await;
        }
        self.plan();
    }

    /// Starts a Run for every schedule due at `now` and moves its checkpoint
    /// there; one the clock went back before counts from `now` instead.
    async fn fire_due(&mut self, now: DateTime<Utc>) {
        let mut due = Vec::new();
        let mut rewound = Vec::new();
        for (automation, scheduled) in &mut self.schedules {
            let (Ok(cron), Some(checked)) = (&scheduled.cron, scheduled.checked) else {
                continue;
            };
            match schedule::evaluate(cron, checked, now, &Local) {
                Step::Wait => {}
                Step::Fire => {
                    scheduled.checked = Some(now);
                    due.push(*automation);
                }
                Step::Rewind => {
                    tracing::info!(automation = %automation, "the clock went back; the schedule counts from now");
                    scheduled.checked = Some(now);
                    rewound.push(checkpoint(*automation, now));
                }
            }
        }
        if due.is_empty() && rewound.is_empty() {
            return;
        }
        self.write(rewound).await;
        for automation in due {
            self.fire(
                automation,
                TriggerKind::Schedule,
                vec![checkpoint(automation, now)],
            );
        }
        self.publish();
    }

    /// Whether the wall clock can be trusted. One far below the latest time
    /// seen is an unsynced clock, such as a dead battery's reset: it fires
    /// nothing and moves no checkpoint, so that when it is right again the
    /// schedules go on from where they were instead of from a time that
    /// never was. Times seen are kept to the hour.
    async fn clock_is_synced(&mut self, now: DateTime<Utc>) -> bool {
        let look = self.trust.look(now, Instant::now());
        if look.changed {
            if look.trusted {
                tracing::info!(%now, "the clock is trusted again; schedules go on");
            } else {
                tracing::warn!(
                    %now,
                    seen = ?self.trust.seen(),
                    "the clock is far behind the latest time seen; schedules wait for it"
                );
            }
            self.publish();
        }
        if let Some(seen) = look.store {
            self.write(vec![(CLOCK_KEY.to_owned(), to_millis(seen).to_string())])
                .await;
        }
        look.trusted
    }

    /// The latest time seen, as the store has it.
    pub(super) async fn read_seen(&self) -> Option<DateTime<Utc>> {
        match self.registry.shared.store.meta(CLOCK_KEY).await {
            Ok(value) => value
                .and_then(|value| value.parse::<u64>().ok())
                .and_then(from_millis),
            Err(error) => {
                tracing::warn!(%error, "couldn't read the latest time seen");
                None
            }
        }
    }

    /// Works out when the engine next has to look at the clock: the next
    /// tick, or the next schedule due before it.
    fn plan(&mut self) {
        if self.trust.is_unsynced() {
            self.evaluation = self.next_tick;
            return;
        }
        let now = self.clock.now();
        let due = self
            .schedules
            .values()
            .filter_map(|scheduled| {
                let cron = scheduled.cron.as_ref().ok()?;
                schedule::next_after(cron, scheduled.checked?, &Local)
            })
            .min();
        self.evaluation = due.map_or(self.next_tick, |due| {
            let wait = (due - now).to_std().unwrap_or(Duration::ZERO);
            self.next_tick.min(Instant::now() + wait + SLACK)
        });
    }
}
