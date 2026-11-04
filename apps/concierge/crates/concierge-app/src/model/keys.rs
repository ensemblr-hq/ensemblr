//! What the app says about the keys end-to-end encryption needs (ADR 0098):
//! the Recovery key shown once and the fields that ask for it in Settings,
//! each Account's fingerprint, and the fingerprints in a shared Task's
//! Collaborator list.

use concierge_client::{CollaboratorKey, Sharing};
use concierge_core::AccountId;

/// What a Recovery key field shows while it is empty.
pub(crate) const KEY_PLACEHOLDER: &str = "XXXX-XXXX-XXXX-…";

/// What the Recovery key row says while signing in to an Account that
/// exists already.
pub(crate) const SIGN_IN_KEY_LINE: &str = "Everything in the Account is encrypted with it. \
     Without it, this Machine signs in but syncs nothing.";

/// What the row that unlocks an Account says. The daemon's own words for
/// why it is needed show above it, as the Account's problem.
pub(crate) const UNLOCK_LINE: &str = "32 letters and digits, as you wrote it down.";

/// What the fingerprint row says.
pub(crate) const FINGERPRINT_LINE: &str = "What Collaborators see for you. If theirs differs, someone may have swapped your key: share nothing until it matches.";

/// What the Recovery key row of an Account that can make a new one says.
pub(crate) const RECOVERY_ROW_LINE: &str = "Opens this Account on a new Machine.";

/// The question before a new Recovery key replaces the old one.
pub(crate) const NEW_KEY_TITLE: &str = "Make a new Recovery key?";

/// What follows a new Recovery key.
pub(crate) const NEW_KEY_NOTE: &str = "The Recovery key you have now stops working. A new \
     Machine can then read the Account only with the new key. Machines signed in already keep \
     syncing.";

/// The title of the screen that shows a Recovery key made with the Account.
pub(crate) const SAVE_TITLE: &str = "Save your Recovery key";

/// The title of the screen that shows a Recovery key that replaced another.
pub(crate) const SAVE_NEW_TITLE: &str = "Save your new Recovery key";

/// What the screen says the key is for.
pub(crate) const SAVE_LINE: &str = "A new Machine needs this key to read anything in the \
     Account. Keep it in a password manager or write it down. This is the only time it's shown.";

/// What the screen says about a key that replaced another.
pub(crate) const OLD_KEY_GONE: &str = "The old Recovery key no longer works.";

/// What the screen warns about losing the key.
pub(crate) const LOSS_WARNING: &str = "If you lose this key and every Machine signed in to the \
     Account, the data is gone for good. Nobody can recover it, the server's operator included.";

/// The box that has to be ticked before the screen closes.
pub(crate) const KEPT_LABEL: &str = "I've stored it somewhere safe";

/// What the Collaborator list says above the fingerprints.
pub(crate) const COMPARE_LINE: &str = "Compare each fingerprint with that person outside \
     Concierge. If they don't match, a key may have been swapped: share nothing until they do.";

/// What a Collaborator's changed key says.
const CHANGED_SINCE_INVITED: &str = "Their key changed since they were invited. Check this fingerprint with them before you \
     share more.";

/// What the starter's changed key says to a Collaborator.
const CHANGED_SINCE_JOINED: &str = "Their key changed since you joined. Check this fingerprint \
     with them before you share more.";

/// The line under the Recovery key screen's title.
pub(crate) fn for_line(email: &str, host: &str) -> String {
    format!("For `{email}` on `{host}`.")
}

/// `key` as groups of four to write down: its letters and digits only, in
/// capitals, whatever separates them.
pub(crate) fn key_groups(key: &str) -> Vec<String> {
    let characters: Vec<char> = key
        .chars()
        .filter(char::is_ascii_alphanumeric)
        .map(|character| character.to_ascii_uppercase())
        .collect();
    characters
        .chunks(4)
        .map(|group| group.iter().collect())
        .collect()
}

/// A fingerprint's groups, so it can wrap between them.
pub(crate) fn fingerprint_groups(fingerprint: &str) -> Vec<String> {
    fingerprint.split_whitespace().map(str::to_owned).collect()
}

/// One person in a shared Task's Collaborator list.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct PersonRow {
    /// The Account.
    pub(crate) account: AccountId,
    pub(crate) email: String,
    /// Whether this Account started the Task: it comes first, and nobody
    /// removes it.
    pub(crate) starter: bool,
    /// Its fingerprint's groups, empty while unknown.
    pub(crate) fingerprint: Vec<String>,
    /// Why its key is worth checking, when it changed.
    pub(crate) warning: Option<&'static str>,
}

/// The people in a shared Task: whoever started it, then the Collaborators
/// in the order they were invited, each with its fingerprint from `keys`
/// when the daemon gave one. The starter is the Account in `keys` that
/// isn't a Collaborator, so it shows only once the keys are read.
pub(crate) fn people(sharing: &Sharing, keys: &[CollaboratorKey]) -> Vec<PersonRow> {
    let is_collaborator = |account: AccountId| {
        sharing
            .collaborators
            .iter()
            .any(|collaborator| collaborator.account == account)
    };
    let starter = keys
        .iter()
        .find(|key| !is_collaborator(key.account))
        .map(|key| row(key.account, &key.email, true, Some(key)));
    let collaborators = sharing.collaborators.iter().map(|collaborator| {
        let key = keys.iter().find(|key| key.account == collaborator.account);
        row(collaborator.account, &collaborator.email, false, key)
    });
    starter.into_iter().chain(collaborators).collect()
}

fn row(account: AccountId, email: &str, starter: bool, key: Option<&CollaboratorKey>) -> PersonRow {
    let changed = key.is_some_and(|key| key.changed);
    PersonRow {
        account,
        email: email.to_owned(),
        starter,
        fingerprint: key
            .map(|key| fingerprint_groups(&key.fingerprint))
            .unwrap_or_default(),
        warning: changed.then_some(if starter {
            CHANGED_SINCE_JOINED
        } else {
            CHANGED_SINCE_INVITED
        }),
    }
}

#[cfg(test)]
mod tests {
    use concierge_client::Collaborator;

    use super::*;

    fn account(n: u8) -> AccountId {
        format!("0190f0e2-6c1e-7b1a-9f00-0000000000a{n}")
            .parse()
            .unwrap()
    }

    fn key(n: u8, email: &str, changed: bool) -> CollaboratorKey {
        CollaboratorKey {
            account: account(n),
            email: email.to_owned(),
            fingerprint: "3f9a 1c07 b2e4 88d1 0a5e 77c2 e910 4b6d".to_owned(),
            changed,
        }
    }

    fn shared_with(collaborators: &[(u8, &str)]) -> Sharing {
        Sharing {
            collaborators: collaborators
                .iter()
                .map(|&(n, email)| Collaborator {
                    account: account(n),
                    email: email.to_owned(),
                })
                .collect(),
            ..Sharing::default()
        }
    }

    #[test]
    fn a_recovery_key_is_written_in_capital_groups_of_four() {
        assert_eq!(
            key_groups("abcd-EFGH 2345\n6789"),
            ["ABCD", "EFGH", "2345", "6789"]
        );
        assert_eq!(key_groups("ABCDEF"), ["ABCD", "EF"]);
        assert_eq!(key_groups(""), Vec::<String>::new());
    }

    #[test]
    fn a_fingerprint_wraps_between_its_groups() {
        assert_eq!(
            fingerprint_groups("3f9a 1c07  b2e4"),
            ["3f9a", "1c07", "b2e4"]
        );
    }

    #[test]
    fn the_starter_comes_first_with_every_fingerprint() {
        let sharing = shared_with(&[(2, "bo@example.com"), (3, "cy@example.com")]);
        let keys = [
            key(3, "cy@example.com", true),
            key(1, "ada@example.com", false),
            key(2, "bo@example.com", false),
        ];
        let rows = people(&sharing, &keys);
        let shown: Vec<_> = rows
            .iter()
            .map(|row| (row.email.as_str(), row.starter, row.warning.is_some()))
            .collect();
        assert_eq!(
            shown,
            [
                ("ada@example.com", true, false),
                ("bo@example.com", false, false),
                ("cy@example.com", false, true),
            ]
        );
        assert_eq!(rows[0].fingerprint.len(), 8);
        assert_eq!(rows[2].warning, Some(CHANGED_SINCE_INVITED));
    }

    #[test]
    fn a_changed_starter_key_says_since_you_joined() {
        let sharing = shared_with(&[(2, "bo@example.com")]);
        let rows = people(&sharing, &[key(1, "ada@example.com", true)]);
        assert_eq!(rows[0].warning, Some(CHANGED_SINCE_JOINED));
        // No key known for the Collaborator yet: no fingerprint, no warning.
        assert_eq!(rows[1].fingerprint, Vec::<String>::new());
        assert_eq!(rows[1].warning, None);
    }

    #[test]
    fn without_keys_the_list_is_the_collaborators() {
        let sharing = shared_with(&[(2, "bo@example.com")]);
        let rows = people(&sharing, &[]);
        assert_eq!(rows.len(), 1);
        assert!(!rows[0].starter);
    }
}
