//! Where things live (ADR 0097): the `--account` a new Task, Project,
//! Automation or Skill goes in, `concierge account default` and
//! `concierge move`.

use clap::ValueEnum;
use concierge_client::{AccountThing, AccountsStatus, Client, THIS_MACHINE};
use concierge_core::AccountChoice;

use crate::account::find_account;
use crate::automation::AutomationRef;
use crate::project::ProjectRef;
use crate::task_ref::TaskRef;
use crate::{CliError, out};

/// What kind of thing `concierge move` moves.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub(crate) enum MovedKind {
    /// A Task outside a Project.
    Task,
    /// A Project, with its Tasks, Automations and files.
    Project,
    /// An Automation outside a Project.
    Automation,
    /// A Concierge Skill.
    Skill,
}

/// The Account `word` names: `this-machine`, or one of this Machine's
/// Accounts by its email address or Sync server, as `concierge account`
/// finds one. `None` without a word.
pub(crate) async fn choice(
    client: &Client,
    word: Option<&str>,
) -> Result<Option<AccountChoice>, CliError> {
    let Some(word) = word else {
        return Ok(None);
    };
    if word.trim().eq_ignore_ascii_case(THIS_MACHINE) {
        return Ok(Some(AccountChoice::ThisMachineOnly));
    }
    let status = client.accounts().await?;
    Ok(Some(AccountChoice::Account(
        find_account(&status, word)?.account,
    )))
}

/// Shows the Default Account, after making `account` it when given.
pub(crate) async fn default_account(
    client: &Client,
    account: Option<String>,
) -> Result<(), CliError> {
    let answer = match choice(client, account.as_deref()).await? {
        Some(account) => {
            let current = client.new_task_defaults().await?.defaults;
            client
                .set_new_task_defaults(concierge_client::NewTaskDefaults {
                    account: Some(account),
                    ..current
                })
                .await?
        }
        None => client.new_task_defaults().await?,
    };
    let status = client.accounts().await?;
    let shown = answer.defaults.account.map_or_else(
        || "This Machine only".to_owned(),
        |account| named(&status, account),
    );
    out(&format!("Default Account: {shown}\n"));
    Ok(())
}

/// `account` as a person knows it: its email address and server, or This
/// Machine only.
fn named(status: &AccountsStatus, account: AccountChoice) -> String {
    match account {
        AccountChoice::ThisMachineOnly => "This Machine only".to_owned(),
        AccountChoice::Account(id) => status
            .accounts
            .iter()
            .find(|entry| entry.account == id)
            .map_or_else(
                || id.to_string(),
                |entry| format!("{} on {}", entry.email, entry.server),
            ),
    }
}

/// The Account the Skill called `name` lives in: `from` when given, else
/// the only one that has a Skill of that name.
async fn skill_home(
    client: &Client,
    name: &str,
    from: Option<&str>,
) -> Result<AccountChoice, CliError> {
    let wanted = choice(client, from).await?;
    let homes: Vec<AccountChoice> = client
        .skills()
        .await?
        .concierge
        .iter()
        .filter(|skill| skill.name == name && wanted.is_none_or(|from| from == skill.account))
        .map(|skill| skill.account)
        .collect();
    match homes.as_slice() {
        [home] => Ok(*home),
        [] => Err(CliError::Usage(format!("no Skill is called \"{name}\""))),
        _ => Err(CliError::Usage(format!(
            "Skills called \"{name}\" live in several Accounts; name where this one lives with --from"
        ))),
    }
}

/// Moves the `kind` `thing` names to the Account `to` names.
pub(crate) async fn move_thing(
    client: &Client,
    kind: MovedKind,
    thing: &str,
    to: &str,
    from: Option<&str>,
) -> Result<(), CliError> {
    let Some(to) = choice(client, Some(to)).await? else {
        return Err(CliError::Usage("name where it goes with --to".to_owned()));
    };
    let (Ok(task), Ok(project), Ok(automation)) = (
        thing.parse::<TaskRef>(),
        thing.parse::<ProjectRef>(),
        thing.parse::<AutomationRef>(),
    );
    let moved = match kind {
        MovedKind::Task => AccountThing::Task {
            id: task.resolve(client).await?,
        },
        MovedKind::Project => AccountThing::Project {
            id: project.resolve(client).await?,
        },
        MovedKind::Automation => AccountThing::Automation {
            id: automation.resolve(client).await?,
        },
        MovedKind::Skill => AccountThing::Skill {
            id: thing.to_owned(),
            from: skill_home(client, thing, from).await?,
        },
    };
    client.move_to_account(moved, to).await?;
    let status = client.accounts().await?;
    eprintln!("Moved to {}.", named(&status, to));
    Ok(())
}
