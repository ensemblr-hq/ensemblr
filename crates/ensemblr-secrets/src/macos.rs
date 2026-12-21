//! Generic passwords in the macOS login Keychain. The Product channel's
//! service name scopes every item; a [`Key`](crate::Key) is its account.

use std::fmt;
use std::io::ErrorKind;
use std::sync::{PoisonError, RwLock, TryLockError};
use std::time::{Duration, Instant};

use core_foundation::data::CFData;
use security_framework::base::Error;
use security_framework::item::{
    ItemAddOptions, ItemAddValue, ItemClass, ItemSearchOptions, ItemUpdateOptions, ItemUpdateValue,
    Limit, update_item,
};
use security_framework::os::macos::keychain::SecKeychain;
use security_framework::passwords::{delete_generic_password, get_generic_password};

use crate::{Key, Secret, StoreError};

/// Security.framework's stable `OSStatus` values from `SecBase.h`.
const ERR_SEC_IO: i32 = -36;
const ERR_SEC_AUTH_FAILED: i32 = -25_293;
const ERR_SEC_DUPLICATE_ITEM: i32 = -25_299;
const ERR_SEC_ITEM_NOT_FOUND: i32 = -25_300;
const ERR_SEC_INTERACTION_NOT_ALLOWED: i32 = -25_308;

/// Shared by every Keychain call that may prompt, and held alone while prompts
/// are off: macOS switches them off for the whole process.
static PROMPTS: RwLock<()> = RwLock::new(());

/// How long [`is_locked`] waits for the calls under way before it answers
/// that the Keychain is locked.
const LOCK_CHECK_WAIT: Duration = Duration::from_secs(1);

/// How often [`is_locked`] looks again while it waits.
const LOCK_CHECK_PAUSE: Duration = Duration::from_millis(10);

/// Whether the default keychain is locked, or whether that can't be told
/// within [`LOCK_CHECK_WAIT`]. Puts up no prompt and unlocks nothing.
///
/// It never queues for [`PROMPTS`], so a call that waits on a prompt holds up
/// no other call because of this question.
pub(crate) async fn is_locked() -> bool {
    tokio::task::spawn_blocking(|| {
        let asked = Instant::now();
        loop {
            match PROMPTS.try_write() {
                Err(TryLockError::WouldBlock) if asked.elapsed() < LOCK_CHECK_WAIT => {
                    std::thread::sleep(LOCK_CHECK_PAUSE);
                }
                Err(TryLockError::WouldBlock) => return true,
                _alone => return !unlocks_silently(),
            }
        }
    })
    .await
    .unwrap_or(true)
}

/// Whether unlocking the default keychain succeeds with prompts off, which it
/// does only when it is unlocked already. The caller holds [`PROMPTS`] alone.
fn unlocks_silently() -> bool {
    let Ok(_quiet) = SecKeychain::disable_user_interaction() else {
        return false;
    };
    SecKeychain::default()
        .and_then(|mut keychain| keychain.unlock(None))
        .is_ok()
}

/// One Product channel's generic passwords.
#[derive(Clone, Copy)]
pub(crate) struct Service {
    service: &'static str,
}

impl fmt::Debug for Service {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Service")
            .field("service", &self.service)
            .finish_non_exhaustive()
    }
}

impl Service {
    pub(crate) const fn new(service: &'static str) -> Self {
        Self { service }
    }

    pub(crate) async fn get(&self, key: &Key) -> Result<Option<Secret>, StoreError> {
        let service = self.service;
        let account = key.as_str().to_owned();
        blocking(move || get_exact(service, &account)).await
    }

    pub(crate) async fn set(
        &self,
        key: &Key,
        label: &str,
        value: &Secret,
    ) -> Result<(), StoreError> {
        let service = self.service;
        let account = key.as_str().to_owned();
        let label = label.to_owned();
        let value = value.clone();
        unbounded(move || set_exact(service, &account, &label, value.as_bytes()).map_err(failed))
            .await
    }

    pub(crate) async fn delete(&self, key: &Key) -> Result<(), StoreError> {
        let service = self.service;
        let account = key.as_str().to_owned();
        unbounded(move || delete_exact(service, &account).map(drop)).await
    }

    pub(crate) async fn delete_prefix(&self, prefix: &Key) -> Result<u32, StoreError> {
        let service = self.service;
        let prefix = prefix.as_str().to_owned();
        unbounded(move || {
            let mut deleted = 0_u32;
            for account in accounts(service)?
                .into_iter()
                .filter(|account| account.starts_with(&prefix))
            {
                if delete_exact(service, &account)? {
                    deleted = deleted.saturating_add(1);
                }
            }
            Ok(deleted)
        })
        .await
    }

    pub(crate) async fn entries_prefix(
        &self,
        prefix: &Key,
    ) -> Result<Vec<(Key, Secret)>, StoreError> {
        let service = self.service;
        let prefix = prefix.as_str().to_owned();
        blocking(move || {
            let mut entries = Vec::new();
            for account in accounts(service)?
                .into_iter()
                .filter(|account| account.starts_with(&prefix))
            {
                if let Some(secret) = get_exact(service, &account)? {
                    entries.push((Key::new(account), secret));
                }
            }
            Ok(entries)
        })
        .await
    }
}

/// Creates or replaces exactly one generic password. The replacement query
/// contains only the item's identity; its label and bytes are new attributes,
/// not part of the match.
fn set_exact(service: &str, account: &str, label: &str, value: &[u8]) -> Result<(), Error> {
    match update_exact(service, account, label, value) {
        Ok(()) => Ok(()),
        Err(error) if error.code() == ERR_SEC_ITEM_NOT_FOUND => {
            let mut add = ItemAddOptions::new(ItemAddValue::Data {
                class: ItemClass::generic_password(),
                data: CFData::from_buffer(value),
            });
            add.set_service(service)
                .set_account_name(account)
                .set_label(label);
            match add.add() {
                Err(error) if error.code() == ERR_SEC_DUPLICATE_ITEM => {
                    update_exact(service, account, label, value)
                }
                result => result,
            }
        }
        Err(error) => Err(error),
    }
}

fn update_exact(service: &str, account: &str, label: &str, value: &[u8]) -> Result<(), Error> {
    let mut query = ItemSearchOptions::new();
    query
        .class(ItemClass::generic_password())
        .service(service)
        .account(account);
    let mut update = ItemUpdateOptions::new();
    update
        .set_value(ItemUpdateValue::Data(CFData::from_buffer(value)))
        .set_label(label);
    update_item(&query, &update)
}

/// Every account under `service`, sorted for deterministic family reads.
fn accounts(service: &str) -> Result<Vec<String>, StoreError> {
    let mut query = ItemSearchOptions::new();
    query
        .class(ItemClass::generic_password())
        .service(service)
        .load_attributes(true)
        .limit(Limit::All);
    let found = match query.search() {
        Ok(found) => found,
        Err(error) if error.code() == ERR_SEC_ITEM_NOT_FOUND => return Ok(Vec::new()),
        Err(error) => return Err(failed(error)),
    };
    let mut accounts: Vec<String> = found
        .iter()
        .filter_map(security_framework::item::SearchResult::simplify_dict)
        .filter_map(|mut attributes| attributes.remove("acct"))
        .collect();
    accounts.sort();
    accounts.dedup();
    Ok(accounts)
}

fn get_exact(service: &str, account: &str) -> Result<Option<Secret>, StoreError> {
    match get_generic_password(service, account) {
        Ok(value) => Ok(Some(Secret::from(value))),
        Err(error) if error.code() == ERR_SEC_ITEM_NOT_FOUND => Ok(None),
        Err(error) => Err(failed(error)),
    }
}

/// Deletes one account, and says whether it existed.
fn delete_exact(service: &str, account: &str) -> Result<bool, StoreError> {
    match delete_generic_password(service, account) {
        Ok(()) => Ok(true),
        Err(error) if error.code() == ERR_SEC_ITEM_NOT_FOUND => Ok(false),
        Err(error) => Err(failed(error)),
    }
}

/// How long a caller waits for the Keychain. An item the app may not read
/// silently, or a locked Keychain, puts up a prompt and holds the call until
/// a person answers; with the display off nobody does, and a caller (a
/// token refresh behind a control call's deadline) would wait for hours.
const KEYCHAIN_WAIT: Duration = Duration::from_secs(20);

/// Keychain reads may wait for macOS or for the user's unlock response, for
/// [`KEYCHAIN_WAIT`].
async fn blocking<T>(
    work: impl FnOnce() -> Result<T, StoreError> + Send + 'static,
) -> Result<T, StoreError>
where
    T: Send + 'static,
{
    within(KEYCHAIN_WAIT, work).await
}

/// A write or a delete: never cut short. Dropping the caller's wait would
/// leave the user not knowing whether the change landed, so it waits as long
/// as macOS does.
async fn unbounded<T>(
    work: impl FnOnce() -> Result<T, StoreError> + Send + 'static,
) -> Result<T, StoreError>
where
    T: Send + 'static,
{
    tokio::task::spawn_blocking(move || prompting(work))
        .await
        .unwrap_or(Err(StoreError::Io(ErrorKind::Other)))
}

/// Runs `work`, a Keychain call that may prompt, while no [`is_locked`] has
/// prompts off. Returns what `work` returns.
fn prompting<T>(work: impl FnOnce() -> T) -> T {
    let _shared = PROMPTS.read().unwrap_or_else(PoisonError::into_inner);
    work()
}

/// `work` on a blocking thread, [`StoreError::Locked`] if it hasn't ended
/// within `wait`. The thread isn't cancelled (Security.framework can't be):
/// it ends when the prompt is answered, and its result is dropped.
pub(crate) async fn within<T>(
    wait: Duration,
    work: impl FnOnce() -> Result<T, StoreError> + Send + 'static,
) -> Result<T, StoreError>
where
    T: Send + 'static,
{
    match tokio::time::timeout(wait, tokio::task::spawn_blocking(move || prompting(work))).await {
        Ok(ended) => ended.unwrap_or(Err(StoreError::Io(ErrorKind::Other))),
        Err(_) => Err(StoreError::Locked),
    }
}

/// Reduces Security.framework's error to a public kind. It never carries
/// the operation's bytes, account or label.
fn failed(error: Error) -> StoreError {
    match error.code() {
        ERR_SEC_AUTH_FAILED | ERR_SEC_INTERACTION_NOT_ALLOWED => StoreError::Locked,
        ERR_SEC_IO => StoreError::Io(ErrorKind::Other),
        _ => StoreError::Denied,
    }
}
