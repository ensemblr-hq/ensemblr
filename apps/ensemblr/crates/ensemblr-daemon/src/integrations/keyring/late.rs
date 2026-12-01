//! Opens the keyring again once the Secret Service comes up after the
//! daemon, as it does when the daemon starts before the desktop.

#[cfg(test)]
use ensemblr_secrets::StoreError;

use super::{Keyring, RETRY_AFTER};

/// How many times a Secret Service that just came up is asked: it can take
/// its name on the bus a moment before it answers.
const APPEARED_ATTEMPTS: u32 = 5;

/// Follows the Secret Service in the background while the daemon lives, if
/// `shared`'s keyring is the OS one.
#[cfg(target_os = "linux")]
pub(crate) fn started(shared: &crate::shared::Shared) {
    let keyring = &shared.integrations.keyring;
    let os = matches!(
        *crate::state::lock(&keyring.inner.opener),
        Some(super::Opener::Os(_))
    );
    if let (true, Ok(runtime)) = (os, tokio::runtime::Handle::try_current()) {
        let task = runtime.spawn(linux::follow(keyring.clone()));
        shared.state.keep_task(task.abort_handle());
    }
}

impl Keyring {
    /// Opens the store again, if it isn't open, now that the Secret Service
    /// is up: at most [`APPEARED_ATTEMPTS`] times, [`RETRY_AFTER`] apart. An
    /// attempt already running counts as one, since it may have asked too
    /// early. None skips the wait since the last attempt, whoever made it,
    /// so an unlock prompt the user dismissed doesn't come straight back.
    async fn service_appeared(&self) {
        let mut opened = self.inner.opened.subscribe();
        drop(opened.wait_for(|opened| *opened).await);
        for _ in 0..APPEARED_ATTEMPTS {
            tokio::time::sleep(RETRY_AFTER).await;
            let Some(Err(error)) = self.inner.current() else {
                return;
            };
            if let Some(mut settled) = self.attempt(error, false) {
                drop(settled.wait_for(|settled| *settled).await);
            }
        }
    }

    /// Has no store answer, for `error`: tests of a keyring that is late.
    #[cfg(test)]
    pub(crate) fn fail_for_tests(&self, error: StoreError) {
        self.inner.settle(Err(error));
    }
}

/// The Secret Service's name on the session bus.
#[cfg(target_os = "linux")]
mod linux {
    use futures_util::StreamExt as _;
    use zbus::Connection;
    use zbus::fdo::DBusProxy;

    use super::Keyring;

    /// The name gnome-keyring, `KWallet` and every other Secret Service take.
    const SECRET_SERVICE: &str = "org.freedesktop.secrets";

    /// Opens `keyring` again each time the Secret Service comes up, until
    /// the session bus goes; without a bus there is no Secret Service.
    pub(super) async fn follow(keyring: Keyring) {
        if let Err(error) = watch(&keyring).await {
            tracing::info!(%error, "couldn't follow the Secret Service on the session bus");
        }
    }

    /// Tells `keyring` when the Secret Service's name gets an owner. Looks
    /// for one only after subscribing, so one that comes up in between
    /// isn't missed.
    ///
    /// # Errors
    ///
    /// When the session bus can't be reached or refuses a call.
    async fn watch(keyring: &Keyring) -> zbus::Result<()> {
        let connection = Connection::session().await?;
        let bus = DBusProxy::new(&connection).await?;
        let mut owners = bus
            .receive_name_owner_changed_with_args(&[(0, SECRET_SERVICE)])
            .await?;
        if bus.name_has_owner(SECRET_SERVICE.try_into()?).await? {
            keyring.service_appeared().await;
        }
        while let Some(change) = owners.next().await {
            let owned = change
                .args()
                .is_ok_and(|args| args.new_owner().as_ref().is_some());
            if owned {
                keyring.service_appeared().await;
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use ensemblr_protocol::KeyringState;
    use ensemblr_secrets::StoreError;

    use crate::integrations::keyring::RETRY_LOCKED_AFTER;
    use crate::integrations::keyring::tests::{filled, scripted};
    use crate::state::lock;

    #[tokio::test(start_paused = true)]
    async fn a_secret_service_that_comes_up_late_opens_the_keyring_with_no_call() {
        let (keyring, attempts) = scripted(vec![
            Some(Err(StoreError::NoKeyring)),
            Some(Err(StoreError::Denied)),
            Some(Ok(filled().await)),
        ])
        .await;

        keyring.service_appeared().await;

        assert_eq!(keyring.state(), KeyringState::Memory);
        assert!(lock(&attempts).is_empty());
    }

    #[tokio::test(start_paused = true)]
    async fn a_prompt_dismissed_late_at_the_first_open_doesnt_come_straight_back() {
        let (keyring, attempts) = scripted(vec![
            Some(Err(StoreError::Locked)),
            Some(Ok(filled().await)),
        ])
        .await;
        tokio::time::advance(RETRY_LOCKED_AFTER).await;
        keyring.fail_for_tests(StoreError::Locked);

        keyring.service_appeared().await;

        assert_eq!(lock(&attempts).len(), 1);
    }

    #[tokio::test(start_paused = true)]
    async fn a_prompt_dismissed_late_after_the_service_comes_up_doesnt_come_straight_back() {
        let (keyring, attempts) = scripted(vec![
            Some(Err(StoreError::NoKeyring)),
            None,
            Some(Ok(filled().await)),
        ])
        .await;

        keyring.service_appeared().await;

        assert_eq!(lock(&attempts).len(), 1);
    }
}
