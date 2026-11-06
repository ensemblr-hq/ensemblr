//! The Default Account: where new Chats and Tasks outside a Project start,
//! and where a new Project, Automation or Skill goes when its request names
//! no Account (ADR 0097).
//!
//! Like the other defaults it lives in the store's meta, under
//! [`ACCOUNT_KEY`], as `this-machine` or the Account's id. Until the user
//! picks one, it is the first Account this Machine signed in to, or This
//! Machine only with none. One that names an Account this Machine has left
//! sends new things to This Machine only.

use concierge_core::{AccountChoice, ProjectId};
use concierge_protocol::{Failure, FailureKind, account_choice_word, parse_account_choice};
use concierge_store::Thing;

use crate::registry::{Shared, internal};

/// The meta key of the Default Account.
const ACCOUNT_KEY: &str = "new_task_account";

/// Why a Task in a Project can't go to another Account than its Project's.
pub(crate) const TASK_IN_PROJECT: &str = "A Task in a Project lives where its Project does.";

/// Why an Automation in a Project can't go to another Account than its
/// Project's.
pub(crate) const AUTOMATION_IN_PROJECT: &str =
    "An Automation in a Project lives where its Project does.";

/// Refuses, with `why`, a `requested` Account other than `home`, where a
/// thing in a Project lives.
pub(crate) fn refuse_other(
    requested: Option<AccountChoice>,
    home: AccountChoice,
    why: &str,
) -> Result<(), Failure> {
    match requested {
        Some(requested) if requested != home => Err(Failure::new(FailureKind::InvalidRequest, why)),
        _ => Ok(()),
    }
}

/// The Default Account in force now.
pub(crate) async fn default_account(shared: &Shared) -> Result<AccountChoice, Failure> {
    Ok(resolve(shared, stored(shared).await?))
}

/// Where a new thing goes: `requested` when it is given, which must be This
/// Machine only or an Account this Machine is signed in to, or else the
/// Default Account.
pub(crate) async fn choose(
    shared: &Shared,
    requested: Option<AccountChoice>,
) -> Result<AccountChoice, Failure> {
    match requested {
        Some(choice) => {
            require_signed_in(shared, choice)?;
            Ok(choice)
        }
        None => default_account(shared).await,
    }
}

/// Where a new Task goes with its first message: its Project's Account in
/// a Project, which refuses another `requested` one, or else as
/// [`choose`] says.
pub(crate) async fn for_new_task(
    shared: &Shared,
    project: Option<ProjectId>,
    requested: Option<AccountChoice>,
) -> Result<AccountChoice, Failure> {
    match project {
        Some(project) => {
            let home = shared.store.home_now(&Thing::Project(project));
            refuse_other(requested, home, TASK_IN_PROJECT)?;
            Ok(home)
        }
        None => choose(shared, requested).await,
    }
}

/// Refuses an Account this Machine isn't signed in to.
pub(crate) fn require_signed_in(shared: &Shared, choice: AccountChoice) -> Result<(), Failure> {
    match choice {
        AccountChoice::Account(account) if shared.accounts.get(account).is_none() => {
            Err(Failure::new(
                FailureKind::InvalidRequest,
                format!(
                    "This Machine isn't signed in to {}. Sign in to it in Settings first, or \
                     pick another.",
                    shared.accounts.name_of(choice)
                ),
            ))
        }
        _ => Ok(()),
    }
}

/// The meta pairs that make `choice` the Default Account, checked first.
/// None when nothing is stored and `choice` is what is in force anyway, so
/// Settings sending back what it was shown doesn't fix the first Account
/// in place before the user picked one.
pub(crate) async fn set(
    shared: &Shared,
    choice: AccountChoice,
) -> Result<Vec<(String, String)>, Failure> {
    require_signed_in(shared, choice)?;
    let stored = stored(shared).await?;
    if stored.is_none() && resolve(shared, None) == choice {
        return Ok(Vec::new());
    }
    Ok(vec![(ACCOUNT_KEY.to_owned(), account_choice_word(choice))])
}

/// What the stored choice means now: an Account this Machine has left
/// means This Machine only, and nothing stored the first Account.
fn resolve(shared: &Shared, stored: Option<AccountChoice>) -> AccountChoice {
    match stored {
        Some(AccountChoice::Account(account)) if shared.accounts.get(account).is_none() => {
            AccountChoice::ThisMachineOnly
        }
        Some(choice) => choice,
        None => shared.accounts.default_choice(),
    }
}

/// The stored choice, `None` when there is none or it can't be read.
async fn stored(shared: &Shared) -> Result<Option<AccountChoice>, Failure> {
    let Some(word) = shared
        .store
        .meta(ACCOUNT_KEY)
        .await
        .map_err(|error| internal(&error))?
    else {
        return Ok(None);
    };
    let choice = parse_account_choice(&word);
    if choice.is_none() {
        tracing::warn!(%word, "ignored a stored Default Account this version can't read");
    }
    Ok(choice)
}
