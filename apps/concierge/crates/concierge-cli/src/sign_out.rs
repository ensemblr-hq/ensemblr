//! Asking before `concierge account sign-out` (ADR 0097): signing out of an
//! Account removes its things from this Machine, and on its last Machine the
//! Sync server deletes the Account and everything it started, so the command
//! names exactly one Account, says what leaves and waits for a yes.

use std::io::IsTerminal;

use concierge_client::{AccountEntry, AccountsStatus, Client};
use concierge_core::AccountChoice;
use tokio::io::{AsyncBufReadExt, BufReader};

use concierge_client::server_host;

use crate::account::listed_refs;
use crate::{CliError, out};

/// The Account `wanted` names exactly: its email address or its Sync
/// server's host, in any case. A start of either doesn't count, because
/// this command can't be undone.
pub(crate) fn find_exact<'a>(
    status: &'a AccountsStatus,
    wanted: &str,
) -> Result<&'a AccountEntry, CliError> {
    let wanted = wanted.trim().to_ascii_lowercase();
    let found: Vec<&AccountEntry> = status
        .accounts
        .iter()
        .filter(|entry| {
            !wanted.is_empty()
                && (entry.email.to_ascii_lowercase() == wanted
                    || server_host(&entry.server).to_ascii_lowercase() == wanted)
        })
        .collect();
    match found.as_slice() {
        [entry] => Ok(entry),
        [] => Err(CliError::Usage(format!(
            "no Account has the email address or Sync server \"{wanted}\"; signing out needs one \
             in full:\n{}",
            listed_refs(&status.accounts.iter().collect::<Vec<_>>())
        ))),
        several => Err(CliError::Usage(format!(
            "\"{wanted}\" is more than one Account; name one by its email address:\n{}",
            listed_refs(several)
        ))),
    }
}

/// What leaves this Machine with an Account, counted by kind.
#[derive(Debug, Default, PartialEq, Eq)]
pub(crate) struct Leaving {
    pub(crate) projects: usize,
    pub(crate) tasks: usize,
    pub(crate) automations: usize,
    pub(crate) skills: usize,
}

/// `count` and `noun`, plural when it isn't one.
pub(crate) fn counted(count: usize, noun: &str) -> String {
    format!("{count} {noun}{}", if count == 1 { "" } else { "s" })
}

/// Whether this Machine is the Account's last.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Last {
    No,
    Yes,
    /// The server's list of Machines hasn't been read, so nobody knows.
    Maybe,
}

/// Whether `entry`'s Account has other Machines. An empty list is one the
/// daemon hasn't read from the server yet, which counts as maybe.
pub(crate) fn last_machine(entry: &AccountEntry) -> Last {
    match entry.machines.as_slice() {
        [] => Last::Maybe,
        [only] if only.this => Last::Yes,
        _ => Last::No,
    }
}

/// What the command says before it asks.
pub(crate) fn warning(entry: &AccountEntry, leaving: &Leaving, last: Last) -> String {
    let mut text = format!(
        "Signing out of {} on {} removes from this Machine: {}, {} and {} \
         outside a Project, and {}.\n",
        entry.email,
        server_host(&entry.server),
        counted(leaving.projects, "Project"),
        counted(leaving.tasks, "Task"),
        counted(leaving.automations, "Automation"),
        counted(leaving.skills, "Skill"),
    );
    match last {
        Last::No => {}
        Last::Yes => text.push_str(
            "This is the Account's last Machine. The Sync server then deletes the Account and \
             everything it holds. Move what you want to keep to another Account first, with \
             `concierge move`.\n",
        ),
        Last::Maybe => text.push_str(
            "This may be the Account's last Machine: the Sync server hasn't said which Machines \
             it has. If it is, the server then deletes the Account and everything it holds. Move \
             what you want to keep to another Account first, with `concierge move`.\n",
        ),
    }
    text
}

/// Whether the command may go on: `--yes` says so, a terminal is asked, and
/// anything else is refused.
pub(crate) async fn confirmed(yes: bool) -> Result<bool, CliError> {
    if yes {
        return Ok(true);
    }
    if !std::io::stdin().is_terminal() {
        return Err(CliError::Usage(
            "signing out can't be undone: pass --yes to go on without being asked".to_owned(),
        ));
    }
    eprint!("Sign out? [y/N] ");
    let line = BufReader::new(tokio::io::stdin())
        .lines()
        .next_line()
        .await
        .map_err(CliError::Stdin)?;
    Ok(line.is_some_and(|line| matches!(line.trim().to_ascii_lowercase().as_str(), "y" | "yes")))
}

/// What leaves with `entry`'s Account: the things in it that sit outside a
/// Project, and the Projects.
pub(crate) async fn leaving(client: &Client, entry: &AccountEntry) -> Result<Leaving, CliError> {
    let account = AccountChoice::Account(entry.account);
    Ok(Leaving {
        projects: client
            .list_projects()
            .await?
            .iter()
            .filter(|project| project.account == account)
            .count(),
        tasks: client
            .list_tasks(true)
            .await?
            .iter()
            .filter(|task| task.project.is_none() && task.account == account)
            .count(),
        automations: client
            .list_automations()
            .await?
            .iter()
            .filter(|automation| automation.spec.project.is_none() && automation.account == account)
            .count(),
        skills: client
            .skills()
            .await?
            .concierge
            .iter()
            .filter(|skill| skill.account == account)
            .count(),
    })
}

/// Says what leaves and asks. `Ok(false)` when the answer is no.
pub(crate) async fn ask(
    client: &Client,
    entry: &AccountEntry,
    yes: bool,
) -> Result<bool, CliError> {
    let last = last_machine(entry);
    out(&warning(entry, &leaving(client, entry).await?, last));
    confirmed(yes).await
}

#[cfg(test)]
mod tests {
    use concierge_client::{AccountEntry, AccountsStatus};

    use super::{Last, Leaving, find_exact, last_machine, warning};

    fn entry(n: u128, server: &str, email: &str) -> AccountEntry {
        AccountEntry {
            account: format!("0190f0e2-6c1e-7b1a-9f00-{n:012}").parse().unwrap(),
            server: server.to_owned(),
            email: email.to_owned(),
            alias: None,
            machines: Vec::new(),
            problem: None,
            sync: None,
            signed_out_elsewhere: false,
        }
    }

    fn status() -> AccountsStatus {
        AccountsStatus {
            accounts: vec![
                entry(1, "https://sync.home.test", "ada@home.test"),
                entry(2, "https://sync.work.test:8470/", "bob@work.test"),
            ],
            ..AccountsStatus::default()
        }
    }

    #[test]
    fn a_start_of_an_address_signs_nothing_out() {
        let status = status();
        for word in ["b", "bob", "ada@", "sync", "sync.work"] {
            assert!(find_exact(&status, word).is_err(), "{word}");
        }
    }

    #[test]
    fn an_email_or_a_server_host_in_full_names_one_account() {
        let status = status();
        assert_eq!(
            find_exact(&status, "BOB@work.test").unwrap().email,
            "bob@work.test"
        );
        assert_eq!(
            find_exact(&status, "sync.work.test:8470").unwrap().email,
            "bob@work.test"
        );
    }

    #[test]
    fn the_last_machine_is_warned_that_the_account_is_deleted() {
        let account = entry(2, "https://sync.work.test", "bob@work.test");
        let leaving = Leaving {
            projects: 1,
            tasks: 2,
            automations: 0,
            skills: 1,
        };
        let text = warning(&account, &leaving, Last::Yes);
        assert!(
            text.contains("1 Project, 2 Tasks and 0 Automations outside a Project, and 1 Skill")
        );
        assert!(text.contains("deletes the Account"));
        assert!(!warning(&account, &leaving, Last::No).contains("deletes the Account"));
    }

    #[test]
    fn an_unread_machine_list_warns_the_account_may_go() {
        let mut account = entry(2, "https://sync.work.test", "bob@work.test");
        assert_eq!(last_machine(&account), Last::Maybe);
        let text = warning(&account, &Leaving::default(), Last::Maybe);
        assert!(text.contains("may be the Account's last Machine"));
        assert!(text.contains("deletes the Account"));
        account.machines = vec![concierge_client::AccountMachine {
            id: "0190f0e2-6c1e-7b1a-9f00-000000000001".parse().unwrap(),
            name: "laptop".to_owned(),
            this: true,
            signed_in: 0,
            last_seen: 0,
        }];
        assert_eq!(last_machine(&account), Last::Yes);
    }
}
