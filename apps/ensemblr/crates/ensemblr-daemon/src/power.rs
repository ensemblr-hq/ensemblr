//! The sleep inhibitor (phase 11, Builder B; Q16): while any Session runs
//! a turn and `app.general.caffeinateWhileRunning` is on, or any AFK
//! Session runs a turn, the daemon holds one logind inhibitor,
//! `org.freedesktop.login1.Manager.Inhibit("sleep:idle", "Ensemblr", "An
//! agent is working", "block")` over the system bus with zbus, keeping its
//! file descriptor until it lets go (Concierge's `automation/power.rs`
//! pattern). On macOS it holds one `PreventUserIdleSystemSleep`
//! `IOPMAssertion`. A missing service logs once and degrades.
//!
//! What runs is the gate's snapshot (`sessions::modes::Modes`): a turn's
//! start, its end, an actor's end and a mode change each call [`update`],
//! which tells a task that holds or lets go. A daemon that doesn't look
//! for the user's agents (`Config::harnesses` off: the tests, the bench)
//! never asks logind.

#[cfg(target_os = "linux")]
mod linux;
#[cfg(target_os = "macos")]
mod macos;

use std::future::Future;
use std::pin::Pin;
use std::sync::Arc;

use tokio::sync::watch;

use crate::shared::Shared;

/// What keeps the machine awake: dropping it lets go.
pub(crate) type Held = Box<dyn Send + Sync>;

/// Where the inhibitor comes from: logind, or a test's fake.
pub(crate) trait Bus: Send + Sync {
    /// Takes an inhibitor. Why not, when it can't.
    fn inhibit(&self) -> Pin<Box<dyn Future<Output = Result<Held, String>> + Send + '_>>;
}

/// The inhibitor, held or not.
#[derive(Debug)]
pub(crate) struct Power {
    /// Whether it should be held.
    want: watch::Sender<bool>,
}

impl Default for Power {
    fn default() -> Self {
        Self {
            want: watch::channel(false).0,
        }
    }
}

/// Starts watching what runs.
pub(crate) fn started(shared: &Arc<Shared>) {
    let bus: Option<Arc<dyn Bus>> = if shared.config.harnesses {
        Some(platform_bus())
    } else {
        None
    };
    tokio::spawn(hold(bus, shared.agent.power.want.subscribe()));
}

/// What runs changed: the inhibitor is held while it should be.
pub(crate) fn update(shared: &Shared) {
    let caffeinate = shared.state.user_config().policy.caffeinate_while_running;
    let want = shared.agent.modes.inhibits(caffeinate);
    shared
        .agent
        .power
        .want
        .send_if_modified(|held| std::mem::replace(held, want) != want);
}

#[cfg(target_os = "linux")]
fn platform_bus() -> Arc<dyn Bus> {
    Arc::new(linux::Logind)
}

#[cfg(target_os = "macos")]
fn platform_bus() -> Arc<dyn Bus> {
    Arc::new(macos::IoPm)
}

/// Holds an inhibitor from `bus` while `want` says so, until the daemon
/// goes. A bus that can't give one is said once, then asked again quietly
/// at the next turn.
async fn hold(bus: Option<Arc<dyn Bus>>, mut want: watch::Receiver<bool>) {
    let mut held: Option<Held> = None;
    let mut said = false;
    loop {
        let wanted = *want.borrow_and_update();
        match (&bus, wanted, held.is_some()) {
            (Some(bus), true, false) => match bus.inhibit().await {
                Ok(inhibitor) => {
                    tracing::debug!("holding the sleep inhibitor");
                    held = Some(inhibitor);
                }
                Err(error) => {
                    if !std::mem::replace(&mut said, true) {
                        tracing::warn!(%error, "couldn't keep the machine awake while agents work");
                    }
                }
            },
            (_, false, true) => {
                tracing::debug!("letting the sleep inhibitor go");
                held = None;
            }
            _ => {}
        }
        if want.changed().await.is_err() {
            return;
        }
    }
}

#[cfg(test)]
mod tests {
    use std::future::Future;
    use std::pin::Pin;
    use std::sync::Arc;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::time::Duration;

    use tokio::sync::watch;

    use super::{Bus, Held, hold};

    /// A bus whose inhibitors count themselves while held.
    #[derive(Default)]
    struct Fake {
        held: Arc<AtomicUsize>,
        taken: AtomicUsize,
    }

    struct Token(Arc<AtomicUsize>);

    impl Drop for Token {
        fn drop(&mut self) {
            self.0.fetch_sub(1, Ordering::SeqCst);
        }
    }

    impl Bus for Fake {
        fn inhibit(&self) -> Pin<Box<dyn Future<Output = Result<Held, String>> + Send + '_>> {
            self.taken.fetch_add(1, Ordering::SeqCst);
            self.held.fetch_add(1, Ordering::SeqCst);
            let token: Held = Box::new(Token(Arc::clone(&self.held)));
            Box::pin(std::future::ready(Ok(token)))
        }
    }

    async fn settle() {
        for _ in 0..10 {
            tokio::task::yield_now().await;
        }
        tokio::time::sleep(Duration::from_millis(5)).await;
    }

    #[tokio::test]
    async fn the_inhibitor_is_held_exactly_while_it_should_be() {
        let bus = Arc::new(Fake::default());
        let (want, wanted) = watch::channel(false);
        let task = tokio::spawn(hold(Some(Arc::clone(&bus) as Arc<dyn Bus>), wanted));

        settle().await;
        assert_eq!(bus.held.load(Ordering::SeqCst), 0, "nothing runs");
        want.send_replace(true);
        settle().await;
        assert_eq!(bus.held.load(Ordering::SeqCst), 1, "a turn runs");
        want.send_replace(true);
        settle().await;
        assert_eq!(
            bus.taken.load(Ordering::SeqCst),
            1,
            "held once, not per turn"
        );
        want.send_replace(false);
        settle().await;
        assert_eq!(
            bus.held.load(Ordering::SeqCst),
            0,
            "let go when nothing runs"
        );
        drop(want);
        task.await.unwrap();
        assert_eq!(
            bus.held.load(Ordering::SeqCst),
            0,
            "dropping the owner releases the inhibitor"
        );
    }
}
