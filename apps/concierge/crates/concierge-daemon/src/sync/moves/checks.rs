//! What a move checks before it writes anything: that both sides can do
//! their part, that a server takes back what it removed (ADR 0133), and
//! that a Skill moves from where it loads. Refusals name an Account the
//! way the user does.

use concierge_core::AccountChoice;
use concierge_protocol::{Failure, FailureKind};
use concierge_store::{StoreError, Thing};

use crate::registry::{Shared, internal};
use crate::remembered::account::require_signed_in;

/// Refuses a move of `thing` from `from` to `to` that neither server could
/// do its part of, naming the Account: one signed out here or locked, one
/// this Machine isn't signed in to, or one whose server can't take back
/// what it removed.
pub(super) async fn check_sides(
    shared: &Shared,
    thing: &Thing,
    from: AccountChoice,
    to: AccountChoice,
) -> Result<(), Failure> {
    // The move would be dropped.
    refuse_parked(shared, from)?;
    refuse_parked(shared, to)?;
    require_signed_in(shared, to)?;
    if let Some(target) = shared.accounts.of(to)
        && target.keys().is_none()
    {
        // Its server would get nothing, and the first server would keep the
        // only copy (ADR 0098).
        return Err(Failure::new(
            FailureKind::InvalidRequest,
            format!(
                "{} is locked on this Machine. Enter its Recovery key in Settings, then try again.",
                shared.accounts.name_of(to)
            ),
        ));
    }
    refuse_old_server(shared, thing, to).await
}

/// Refuses moving `thing` back into `to`, which removed it for good, when
/// `to`'s server can't take it back (ADR 0133): it would keep the copies as
/// tombstones, and the removal would take this Machine's too. A server
/// that can't be reached can't say, so the move waits for it.
async fn refuse_old_server(
    shared: &Shared,
    thing: &Thing,
    to: AccountChoice,
) -> Result<(), Failure> {
    let AccountChoice::Account(account) = to else {
        return Ok(());
    };
    let probe = thing.clone();
    let removed = shared
        .store
        .read(move |reader| reader.removed_from(&probe, account))
        .await
        .map_err(|error| internal(&error))?;
    let Some(session) = crate::sync::session(shared, account).filter(|_| removed) else {
        return Ok(());
    };
    let name = shared.accounts.name_of(to);
    let address = session.client.address().to_string();
    match session.client.server_info().await {
        Ok(info) if info.takes_back => Ok(()),
        Ok(_) => Err(Failure::new(
            FailureKind::SyncServer,
            format!(
                "Moving this back into {name} needs a newer Sync server. Update the server at \
                 {address}, then try again."
            ),
        )),
        Err(error) => {
            tracing::info!(%error, %account, "couldn't ask a Sync server whether it takes things back");
            Err(Failure::new(
                FailureKind::SyncServer,
                format!(
                    "Couldn't reach the Sync server of {name}, which has to take this back. \
                     Check the connection, then try again."
                ),
            ))
        }
    }
}

/// Refuses a move out of or into `side` while another Machine or the
/// server's operator has this Machine signed out of it (ADR 0097).
fn refuse_parked(shared: &Shared, side: AccountChoice) -> Result<(), Failure> {
    let AccountChoice::Account(account) = side else {
        return Ok(());
    };
    match shared.accounts.away_email(account) {
        Some(_) => Err(Failure::new(
            FailureKind::InvalidRequest,
            format!(
                "Sign in to {} again first, or remove it from this Machine.",
                shared.accounts.name_of(side)
            ),
        )),
        None => Ok(()),
    }
}

/// What the user calls each place a thing can live, as the Accounts here
/// name them, for sentences written where the Accounts can't be asked.
pub(super) struct Names(Vec<(AccountChoice, String)>);

impl Names {
    pub(super) fn of(shared: &Shared) -> Self {
        let mut names = vec![(
            AccountChoice::ThisMachineOnly,
            shared.accounts.name_of(AccountChoice::ThisMachineOnly),
        )];
        for account in shared.accounts.all() {
            let choice = AccountChoice::Account(account.id);
            names.push((choice, shared.accounts.name_of(choice)));
        }
        Self(names)
    }

    fn of_choice(&self, choice: AccountChoice) -> &str {
        self.0
            .iter()
            .find_map(|(known, name)| (*known == choice).then_some(name.as_str()))
            .unwrap_or("that Account")
    }
}

/// Refuses a Skill the request placed in another Account than the one the
/// store holds it in. Skills of one name share a scope, and the one saved
/// last is the one the store moves, so another Account's must not be moved
/// in its place.
pub(super) fn check_lives_in(
    asked: Option<AccountChoice>,
    home: AccountChoice,
    names: &Names,
) -> Result<(), StoreError> {
    match asked {
        Some(asked) if asked != home => Err(StoreError::Unwritable {
            reason: format!(
                "the Skill in {} is not the one that loads: the one in {} was changed last, so \
                 it is the one that moves",
                names.of_choice(asked),
                names.of_choice(home)
            ),
        }),
        _ => Ok(()),
    }
}

#[cfg(test)]
mod tests {
    use concierge_core::{AccountChoice, AccountId};

    use super::{Names, check_lives_in};

    fn account(n: u8) -> AccountChoice {
        let id: AccountId = format!("0190f0e2-6c1e-7b1a-9f00-0000000000a{n}")
            .parse()
            .unwrap();
        AccountChoice::Account(id)
    }

    #[test]
    fn a_skill_moves_only_from_the_account_the_store_holds_it_in() {
        // Two Accounts have a Skill of one name; the store holds the one saved last.
        let names = Names(vec![(account(1), "Work".to_owned())]);
        assert!(check_lives_in(Some(account(1)), account(1), &names).is_ok());
        let refused = check_lives_in(Some(account(2)), account(1), &names).unwrap_err();
        let refused = refused.to_string();
        assert!(refused.contains("not the one that loads"), "{refused}");
        assert!(refused.contains("the one in Work"), "{refused}");
        // Things other than Skills name no Account.
        assert!(check_lives_in(None, account(1), &names).is_ok());
    }
}
