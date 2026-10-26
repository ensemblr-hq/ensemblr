//! Every key below the Account key, derived with HKDF-SHA256 so a Machine
//! needs to store nothing but the Account key.
//!
//! The info strings are fixed and versioned; ids go in as their 16 raw
//! bytes and epochs as `u32` big-endian. Changing any of this changes every
//! key, so the known-answer tests below pin it.

use hkdf::Hkdf;
use sha2::Sha256;
use uuid::Uuid;
use zeroize::Zeroizing;

use crate::blob::BlobKey;
use crate::event::EventKey;
use crate::published::PublishedKey;
use crate::secret::AccountKey;

pub(crate) const COLLABORATOR_INFO: &[u8] = b"concierge collaborator key v1";

/// HKDF-SHA256 with no salt: `N` bytes from `ikm` under the pieces of `info`,
/// joined.
#[expect(
    clippy::expect_used,
    reason = "N is at most 32, far under HKDF-SHA256's limit of 8160"
)]
pub(crate) fn expand<const N: usize>(ikm: &[u8], info: &[&[u8]]) -> Zeroizing<[u8; N]> {
    let mut okm = Zeroizing::new([0u8; N]);
    Hkdf::<Sha256>::new(None, ikm)
        .expand_multi_info(info, okm.as_mut())
        .expect("HKDF-SHA256 yields up to 8160 bytes");
    okm
}

/// The key a Task's events are sealed under in `epoch`. A new epoch (after a
/// Collaborator is removed) is a new key.
#[must_use]
pub fn task_key(account: &AccountKey, task: Uuid, epoch: u32) -> EventKey {
    let key = expand::<32>(
        account.as_bytes(),
        &[
            b"concierge task key v1",
            task.as_bytes(),
            &epoch.to_be_bytes(),
        ],
    );
    EventKey::from_bytes(*key)
}

/// The key the events of one of Ensemblr's Subjects are sealed under in
/// `epoch` (phase 16): `kind` is the Subject's kind, such as
/// `ensemblr/workspace`, and `id` its id. A new epoch, after a Collaborator
/// is removed, is a new key. The kind is length-prefixed, so no two kinds
/// and ids give the same input.
#[must_use]
pub fn subject_key(account: &AccountKey, kind: &str, id: Uuid, epoch: u32) -> EventKey {
    let kind_len = u32::try_from(kind.len()).unwrap_or(u32::MAX).to_be_bytes();
    let key = expand::<32>(
        account.as_bytes(),
        &[
            b"ensemblr subject key v1",
            &kind_len,
            kind.as_bytes(),
            id.as_bytes(),
            &epoch.to_be_bytes(),
        ],
    );
    EventKey::from_bytes(*key)
}

/// The key a Project's events are sealed under.
#[must_use]
pub fn project_key(account: &AccountKey, project: Uuid) -> EventKey {
    let key = expand::<32>(
        account.as_bytes(),
        &[b"concierge project key v1", project.as_bytes()],
    );
    EventKey::from_bytes(*key)
}

/// The key for the Account's Automations, Runs and Skills outside a Project.
#[must_use]
pub fn account_events_key(account: &AccountKey) -> EventKey {
    let key = expand::<32>(account.as_bytes(), &[b"concierge account events key v1"]);
    EventKey::from_bytes(*key)
}

/// An id the server may see for something it must not be able to name, such
/// as a Skill by its name: the same `kind` and `name` give the same id within
/// an Account, and nothing outside it can tell what they were.
///
/// It is HMAC-SHA256 (HKDF-Expand's single block) cut to 16 bytes, and its
/// bits are not forced into a UUID version.
#[must_use]
pub fn scope_id(account: &AccountKey, kind: &str, name: &[u8]) -> Uuid {
    let kind_len = u32::try_from(kind.len()).unwrap_or(u32::MAX).to_be_bytes();
    let id = expand::<16>(
        account.as_bytes(),
        &[b"concierge scope id v1", &kind_len, kind.as_bytes(), name],
    );
    Uuid::from_bytes(*id)
}

/// The key a blob is sealed under. Convergent: the same Account and the same
/// content (by its SHA-256) give the same key, so identical files still
/// deduplicate on the server.
#[must_use]
pub fn blob_key(account: &AccountKey, content_hash: &[u8; 32]) -> BlobKey {
    let key = expand::<32>(
        account.as_bytes(),
        &[b"concierge blob key v1", content_hash],
    );
    BlobKey::from_bytes(*key)
}

/// The key a Published copy is sealed under; it travels in the link's
/// fragment, never to the server.
#[must_use]
pub fn published_key(account: &AccountKey, copy_id: &[u8]) -> PublishedKey {
    let key = expand::<32>(
        account.as_bytes(),
        &[b"concierge published key v1", copy_id],
    );
    PublishedKey::from_bytes(*key)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_util::hex;

    fn account(byte: u8) -> AccountKey {
        AccountKey::from_bytes([byte; 32])
    }

    const TASK: Uuid = Uuid::from_u128(0x0123_4567_89ab_cdef_0123_4567_89ab_cdef);
    const OTHER: Uuid = Uuid::from_u128(0xfedc_ba98_7654_3210_fedc_ba98_7654_3210);

    #[test]
    fn derivation_is_deterministic() {
        assert_eq!(
            task_key(&account(1), TASK, 0),
            task_key(&account(1), TASK, 0)
        );
        assert_eq!(
            project_key(&account(1), TASK),
            project_key(&account(1), TASK)
        );
        assert_eq!(
            scope_id(&account(1), "skill", b"a"),
            scope_id(&account(1), "skill", b"a")
        );
    }

    #[test]
    fn task_keys_differ_by_task_epoch_and_account() {
        let base = task_key(&account(1), TASK, 0);
        assert_ne!(base, task_key(&account(1), OTHER, 0));
        assert_ne!(base, task_key(&account(1), TASK, 1));
        assert_ne!(base, task_key(&account(2), TASK, 0));
    }

    #[test]
    fn keys_of_different_purposes_differ_for_the_same_id() {
        let task = task_key(&account(1), TASK, 0);
        let project = project_key(&account(1), TASK);
        assert_ne!(task, project);
        assert_ne!(project, project_key(&account(1), OTHER));
        assert_ne!(project, project_key(&account(2), TASK));
        assert_ne!(
            account_events_key(&account(1)),
            account_events_key(&account(2))
        );
        assert_ne!(account_events_key(&account(1)), project);
    }

    #[test]
    fn subject_keys_differ_by_kind_id_epoch_and_account_and_from_task_keys() {
        let base = subject_key(&account(1), "ensemblr/workspace", TASK, 0);
        assert_eq!(
            base,
            subject_key(&account(1), "ensemblr/workspace", TASK, 0)
        );
        assert_ne!(base, subject_key(&account(1), "ensemblr/project", TASK, 0));
        assert_ne!(
            base,
            subject_key(&account(1), "ensemblr/workspace", OTHER, 0)
        );
        assert_ne!(
            base,
            subject_key(&account(1), "ensemblr/workspace", TASK, 1)
        );
        assert_ne!(
            base,
            subject_key(&account(2), "ensemblr/workspace", TASK, 0)
        );
        assert_ne!(base, task_key(&account(1), TASK, 0));
    }

    #[test]
    fn blob_keys_are_convergent_per_account() {
        let hash = [9u8; 32];
        assert_eq!(blob_key(&account(1), &hash), blob_key(&account(1), &hash));
        assert_ne!(blob_key(&account(1), &hash), blob_key(&account(2), &hash));
        assert_ne!(
            blob_key(&account(1), &hash),
            blob_key(&account(1), &[8u8; 32])
        );
    }

    #[test]
    fn published_keys_differ_by_copy_and_account() {
        let base = published_key(&account(1), b"copy-1");
        assert_eq!(base, published_key(&account(1), b"copy-1"));
        assert_ne!(base, published_key(&account(1), b"copy-2"));
        assert_ne!(base, published_key(&account(2), b"copy-1"));
    }

    #[test]
    fn scope_ids_differ_by_kind_name_and_account() {
        let base = scope_id(&account(1), "skill", b"summarise");
        assert_ne!(base, scope_id(&account(1), "skill", b"summarize"));
        assert_ne!(base, scope_id(&account(1), "folder", b"summarise"));
        assert_ne!(base, scope_id(&account(2), "skill", b"summarise"));
        // The kind is length-prefixed, so moving a byte across the boundary
        // changes the id.
        assert_ne!(
            scope_id(&account(1), "ab", b"c"),
            scope_id(&account(1), "a", b"bc")
        );
    }

    // Known answers for the Account key `[0x42; 32]`, computed with Python's
    // `hmac` and `hashlib` (a from-scratch HKDF-SHA256), so a change to an
    // info string or a field's encoding cannot pass unnoticed.
    fn kat_account() -> AccountKey {
        account(0x42)
    }

    #[test]
    fn known_answers() {
        assert_eq!(
            hex(task_key(&kat_account(), TASK, 7).as_bytes()),
            "21c8829619cb502fd6065567c1496c0cd981ce96b34a04121afb4b5a43ae73fc"
        );
        assert_eq!(
            hex(project_key(&kat_account(), TASK).as_bytes()),
            "993e7f1184dc9c921007aa95938f5b575cf49a33c2a367756ef935d737e93942"
        );
        assert_eq!(
            hex(account_events_key(&kat_account()).as_bytes()),
            "fa1e5b22b43f490c88bb7bc59f5afeb02df9dc3a4c5f5ba4b58d07b6f7d3c9cd"
        );
        assert_eq!(
            hex(blob_key(&kat_account(), &[0xAB; 32]).as_bytes()),
            "e166437fcb76a67eb950ed819ce039d00f4e55da32aa775b6ece6cb5f5931ec7"
        );
        assert_eq!(
            hex(published_key(&kat_account(), b"copy-1").as_bytes()),
            "c8b04fb5028f0f58d1df85c921e6481bac28edfd4b9d5c11285e8f4d6d7bfa75"
        );
        assert_eq!(
            hex(scope_id(&kat_account(), "skill", b"summarise").as_bytes()),
            "d6ae54130498d80bb8a443371e5c1ae1"
        );
        assert_eq!(
            hex(subject_key(&kat_account(), "ensemblr/workspace", TASK, 7).as_bytes()),
            "cf70c624aaf86afbafc83cf18410702eccfc6a0a734ab273b22ee899ad977259"
        );
        assert_eq!(
            hex(subject_key(&kat_account(), "ensemblr/project", TASK, 0).as_bytes()),
            "9a74a309fcc67076ef0ff280d0521c9d126ddd650cf8d12e3a68f01f6ead6f0a"
        );
    }
}
