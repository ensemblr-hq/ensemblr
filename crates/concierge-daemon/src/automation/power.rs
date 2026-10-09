//! Login and wake, from the operating system (ADR 0021).
//!
//! A login token names the user's login session: on Linux the boot id and
//! the time logind says the user's sessions began, as `<boot id>/<time>`.
//! A daemon that restarts inside the same login reads the same token, so
//! only a new login fires the login-or-wake Trigger. When logind's half is
//! missing from either token, [`same_login`] compares the boot ids alone.
//! Wake comes from logind's `PrepareForSleep` signal on the system bus.

use tokio::sync::broadcast;

use super::clock::PowerEvent;

/// Whether two login tokens name the same login.
///
/// Tokens are `<boot id>/<logind time>`. A token whose logind half is empty
/// (logind didn't answer in time, or isn't there) can't say when the login
/// began, so against it only the boot ids are compared: a restart in the
/// same boot isn't a new login, and a reboot is. Comparing the whole token
/// would call every daemon restart a login whenever logind is slow once.
pub(super) fn same_login(last: &str, now: &str) -> bool {
    let (last_boot, last_since) = last.split_once('/').unwrap_or((last, ""));
    let (boot, since) = now.split_once('/').unwrap_or((now, ""));
    if last_boot != boot {
        return false;
    }
    last_since.is_empty() || since.is_empty() || last_since == since
}

/// The token of the login this daemon runs in, or `None` when nothing
/// says which login it is.
pub(super) async fn login_token() -> Option<String> {
    platform::login_token().await
}

/// Sends a [`PowerEvent`] to `events` each time the machine suspends or
/// wakes, until the bus goes away.
///
/// # Errors
///
/// Why the machine's power management can't be watched, in words a person
/// can read.
pub(super) async fn watch(events: broadcast::Sender<PowerEvent>) -> Result<(), String> {
    platform::watch(events).await
}

#[cfg(target_os = "linux")]
mod platform {
    use std::time::Duration;

    use futures_util::StreamExt as _;
    use tokio::sync::broadcast;
    use tokio::time::timeout;
    use zbus::zvariant::OwnedObjectPath;
    use zbus::{Connection, Proxy};

    use super::PowerEvent;

    const LOGIND: &str = "org.freedesktop.login1";
    const MANAGER_PATH: &str = "/org/freedesktop/login1";
    const MANAGER: &str = "org.freedesktop.login1.Manager";
    const USER: &str = "org.freedesktop.login1.User";
    const BOOT_ID: &str = "/proc/sys/kernel/random/boot_id";
    /// How long logind gets to answer before the token goes without it.
    const PATIENCE: Duration = Duration::from_secs(5);

    pub(super) async fn login_token() -> Option<String> {
        let boot = match tokio::fs::read_to_string(BOOT_ID).await {
            Ok(boot) => Some(boot.trim().to_owned()),
            Err(error) => {
                tracing::warn!(%error, "couldn't read the boot id");
                None
            }
        };
        let login = match timeout(PATIENCE, user_since()).await {
            Ok(Ok(since)) => Some(since),
            Ok(Err(error)) => {
                tracing::warn!(%error, "couldn't ask logind when this login began; a reboot still counts as a login");
                None
            }
            Err(_) => {
                tracing::warn!(
                    "logind didn't say when this login began; a reboot still counts as a login"
                );
                None
            }
        };
        match (boot, login) {
            (None, None) => None,
            (boot, login) => Some(format!(
                "{}/{}",
                boot.unwrap_or_default(),
                login.map(|since| since.to_string()).unwrap_or_default()
            )),
        }
    }

    /// When logind says this user's sessions began, in microseconds.
    async fn user_since() -> zbus::Result<u64> {
        let connection = Connection::system().await?;
        let manager = Proxy::new(&connection, LOGIND, MANAGER_PATH, MANAGER).await?;
        let uid = rustix::process::getuid().as_raw();
        let user: OwnedObjectPath = manager.call("GetUser", &(uid,)).await?;
        let user = Proxy::new(&connection, LOGIND, user, USER).await?;
        user.get_property::<u64>("Timestamp").await
    }

    pub(super) async fn watch(events: broadcast::Sender<PowerEvent>) -> Result<(), String> {
        let describe =
            |error: zbus::Error| format!("Concierge can't hear the machine wake: {error}.");
        let connection = Connection::system().await.map_err(describe)?;
        let manager = Proxy::new(&connection, LOGIND, MANAGER_PATH, MANAGER)
            .await
            .map_err(describe)?;
        let mut signals = manager
            .receive_signal("PrepareForSleep")
            .await
            .map_err(describe)?;
        tracing::info!("listening for suspend and wake");
        while let Some(signal) = signals.next().await {
            match signal.body().deserialize::<bool>() {
                Ok(sleeping) => {
                    let event = if sleeping {
                        PowerEvent::Sleeping
                    } else {
                        PowerEvent::Woke
                    };
                    // Nobody receiving means the engine stopped.
                    if events.send(event).is_err() {
                        return Ok(());
                    }
                }
                Err(error) => {
                    tracing::warn!(%error, "logind sent a PrepareForSleep it couldn't read");
                }
            }
        }
        Err("Concierge stopped hearing the machine wake: the system bus went away.".to_owned())
    }
}

#[cfg(not(target_os = "linux"))]
mod platform {
    use std::future::{Ready, ready};

    use tokio::sync::broadcast;

    use super::PowerEvent;

    pub(super) fn login_token() -> Ready<Option<String>> {
        ready(None)
    }

    pub(super) fn watch(_events: broadcast::Sender<PowerEvent>) -> Ready<Result<(), String>> {
        ready(Err(
            "Concierge can't hear the machine wake on this system yet.".to_owned(),
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::same_login;

    #[test]
    fn the_same_boot_and_login_time_is_the_same_login() {
        assert!(same_login("boot-1/100", "boot-1/100"));
        assert!(!same_login("boot-1/100", "boot-1/200"));
    }

    #[test]
    fn a_new_boot_is_a_new_login_whatever_logind_says() {
        assert!(!same_login("boot-1/100", "boot-2/100"));
        assert!(!same_login("boot-1/", "boot-2/"));
        assert!(!same_login("boot-1/100", "boot-2/"));
    }

    #[test]
    fn without_logind_on_either_side_only_the_boot_counts() {
        assert!(same_login("boot-1/100", "boot-1/"));
        assert!(same_login("boot-1/", "boot-1/100"));
        assert!(same_login("boot-1/", "boot-1/"));
        assert!(same_login("boot-1", "boot-1/100"));
    }
}
