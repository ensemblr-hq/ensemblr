//! `concierge account`: this Machine's Accounts on Sync servers, signing
//! in with the code a server mails, and signing Machines out (ADR 0065,
//! 0097).

use std::fmt::Write as _;
use std::io::IsTerminal;

use clap::Subcommand;
use concierge_client::{
    AccountEntry, AccountMachine, AccountsStatus, Client, ClientError, FailureKind, PendingSignIn,
};
use concierge_core::MachineId;
use tokio::io::{AsyncBufReadExt, BufReader};

use crate::account_keys;
use crate::render::{ago, now_millis, visible};
use crate::{CliError, out};

/// How many codes a person typing them gets to try.
const TRIES: usize = 3;

/// What to do with the Accounts. Without a command, show where this
/// Machine stands.
#[derive(Debug, Subcommand)]
pub(crate) enum AccountCommand {
    /// Sign this Machine in to one more Account, on a Sync server it has no
    /// Account on yet. The server mails a code to EMAIL, which you type in;
    /// signing in with it makes the Account when the address has none. The
    /// code is read from stdin when it isn't a terminal.
    SignIn {
        /// The Sync server's address: https:// and its host, or http:// for
        /// a server on this computer.
        #[arg(value_name = "SERVER")]
        server: String,
        /// The address the Account is known by.
        #[arg(value_name = "EMAIL")]
        email: String,
        /// The Account's Recovery key, when the Account exists already.
        /// Without it, a terminal asks for it without showing it; elsewhere
        /// the Machine signs in locked, and `concierge account unlock`
        /// takes it later on stdin. Arguments show in `ps` and stay in the
        /// shell's history, so prefer either.
        #[arg(long, value_name = "KEY")]
        recovery_key: Option<String>,
        /// Print the new Account's Recovery key even when the output isn't a
        /// terminal. Without it, a pipe or a file never gets the key, and
        /// the key waits to be shown on a terminal or in Settings.
        #[arg(long)]
        print_key: bool,
    },
    /// Unlock an Account this Machine signed in to without its Recovery
    /// key, so it starts syncing.
    Unlock {
        /// The Account: its Alias, its email address or its Sync server's
        /// host, or the start of one.
        #[arg(value_name = "ACCOUNT")]
        account: String,
        /// The Recovery key. Without it, a terminal asks for it without
        /// showing it, and otherwise it is read as one line from stdin.
        /// Arguments show in `ps` and stay in the shell's history, so
        /// prefer either.
        #[arg(long, value_name = "KEY")]
        recovery_key: Option<String>,
    },
    /// Make a new Recovery key for an Account and show it once. It replaces
    /// the old one: from then on, only the new one lets a new Machine read
    /// the Account.
    RecoveryKey {
        /// The Account: its Alias, its email address or its Sync server's
        /// host, or the start of one.
        #[arg(value_name = "ACCOUNT")]
        account: String,
        /// Print the key even when the output isn't a terminal.
        #[arg(long)]
        print_key: bool,
    },
    /// Give an Account an Alias: the name this Machine shows it by in
    /// place of its email address. Leave ALIAS out to take the Alias away.
    Alias {
        /// The Account: its Alias, its email address or its Sync server's
        /// host, or the start of one.
        #[arg(value_name = "ACCOUNT")]
        account: String,
        /// The Alias, such as "Work".
        #[arg(value_name = "ALIAS")]
        alias: Option<String>,
    },
    /// Forget the sign-in code that is on its way.
    Cancel,
    /// Show the Default Account, where new Chats and Tasks outside a
    /// Project start, or make ACCOUNT it.
    Default {
        /// One of this Machine's Accounts, by its email address or Sync
        /// server, or `this-machine`.
        #[arg(value_name = "ACCOUNT")]
        account: Option<String>,
    },
    /// Sign this Machine out of an Account, which removes the Account's
    /// things from this Machine.
    SignOut {
        /// Forget the Account here even when the Sync server can't be told,
        /// for a server that is gone for good. A server that wasn't told
        /// refuses this Machine's next sign-in until another of the
        /// Account's Machines or its operator signs it out.
        #[arg(long)]
        force: bool,
        /// Don't ask before signing out, as a script must.
        #[arg(long)]
        yes: bool,
        /// The Account: its email address or its Sync server's host, in
        /// full. A start of either isn't enough, because this can't be
        /// undone.
        #[arg(value_name = "ACCOUNT")]
        account: String,
    },
    /// Sign another of an Account's Machines out. Its token stops working
    /// at once.
    SignOutMachine {
        /// The Account: its Alias, its email address or its Sync server's
        /// host, or the start of one.
        #[arg(value_name = "ACCOUNT")]
        account: String,
        /// The Machine: its id, the start of its id, or its exact name.
        #[arg(value_name = "MACHINE")]
        machine: String,
    },
}

/// Shows the Accounts, or changes them and shows where they stand after.
pub(crate) async fn account(
    client: &Client,
    command: Option<AccountCommand>,
) -> Result<(), CliError> {
    let status = match command {
        None => {
            let status = client.accounts().await?;
            // A key waiting from a sign-in elsewhere shows here, on a terminal.
            if std::io::stdout().is_terminal() {
                account_keys::show_new(client, &status.accounts, false).await?;
            }
            status
        }
        Some(AccountCommand::Default { account }) => {
            return crate::placement::default_account(client, account).await;
        }
        Some(command @ (AccountCommand::Unlock { .. } | AccountCommand::RecoveryKey { .. })) => {
            return keys(client, command).await;
        }
        Some(command) => change(client, command).await?,
    };
    out(&describe(&status, now_millis()));
    Ok(())
}

/// Signs in or out, or forgets the code on its way, and answers with where
/// the Accounts stand after.
async fn change(client: &Client, command: AccountCommand) -> Result<AccountsStatus, CliError> {
    Ok(match command {
        AccountCommand::SignIn {
            server,
            email,
            recovery_key,
            print_key,
        } => {
            let status = sign_in(client, server, email, recovery_key).await?;
            account_keys::show_new(client, &status.accounts, print_key).await?;
            status
        }
        AccountCommand::Cancel => client.cancel_account_sign_in().await?,
        AccountCommand::SignOut {
            force,
            yes,
            account,
        } => sign_out(client, &account, force, yes).await?,
        AccountCommand::SignOutMachine { account, machine } => {
            sign_out_machine(client, &account, &machine).await?
        }
        AccountCommand::Alias { account, alias } => {
            let current = client.accounts().await?;
            let account = find_account(&current, &account)?.account;
            client.set_account_alias(account, alias).await?
        }
        // `account` handles the others itself.
        _ => client.accounts().await?,
    })
}

/// Signs this Machine out of the Account `account` names exactly, once the
/// user has seen what leaves the Machine and said yes.
async fn sign_out(
    client: &Client,
    account: &str,
    force: bool,
    yes: bool,
) -> Result<AccountsStatus, CliError> {
    let current = client.accounts().await?;
    let entry = crate::sign_out::find_exact(&current, account)?;
    if !crate::sign_out::ask(client, entry, yes).await? {
        eprintln!("Not signed out.");
        return Ok(current);
    }
    let account = entry.account;
    Ok(if force {
        client.forget_account(account).await?
    } else {
        client.sign_out_account(account).await?
    })
}

/// Signs another Machine out of an Account.
async fn sign_out_machine(
    client: &Client,
    account: &str,
    machine: &str,
) -> Result<AccountsStatus, CliError> {
    let current = client.accounts().await?;
    let entry = find_account(&current, account)?;
    let machine = find_machine(&entry.machines, machine)?;
    Ok(client.sign_out_machine(entry.account, machine).await?)
}

/// Unlocks an Account, or makes it a new Recovery key (ADR 0098).
async fn keys(client: &Client, command: AccountCommand) -> Result<(), CliError> {
    let current = client.accounts().await?;
    match command {
        AccountCommand::Unlock {
            account,
            recovery_key,
        } => account_keys::unlock(client, find_account(&current, &account)?, recovery_key).await,
        AccountCommand::RecoveryKey { account, print_key } => {
            account_keys::new_recovery_key(client, find_account(&current, &account)?, print_key)
                .await
        }
        // `account` sends only these here.
        _ => Ok(()),
    }
}

/// The Account `wanted` names: an Alias, an email address or a Sync
/// server's host, exactly or by its start. An exact match wins over a
/// prefix.
pub(crate) fn find_account<'a>(
    status: &'a AccountsStatus,
    wanted: &str,
) -> Result<&'a AccountEntry, CliError> {
    let wanted = wanted.trim().to_lowercase();
    let matching = |exact: bool| -> Vec<&AccountEntry> {
        status
            .accounts
            .iter()
            .filter(|entry| {
                let alias = entry.alias.as_deref().map(str::to_lowercase);
                let names = [
                    Some(entry.email.to_ascii_lowercase()),
                    Some(server_host(&entry.server).to_ascii_lowercase()),
                    alias,
                ];
                !wanted.is_empty()
                    && names.iter().flatten().any(|name| {
                        if exact {
                            *name == wanted
                        } else {
                            name.starts_with(&wanted)
                        }
                    })
            })
            .collect()
    };
    let mut found = matching(true);
    if found.is_empty() {
        found = matching(false);
    }
    match found.as_slice() {
        [entry] => Ok(entry),
        [] if status.accounts.is_empty() => Err(CliError::Usage(
            "this Machine isn't signed in to any Account".to_owned(),
        )),
        [] => Err(CliError::Usage(format!(
            "no Account has an Alias, email address or Sync server starting with \"{wanted}\":\n{}",
            listed(&status.accounts)
        ))),
        several => Err(CliError::Usage(format!(
            "\"{wanted}\" could be more than one Account; name one by more of its email \
             address or server:\n{}",
            listed_refs(several)
        ))),
    }
}

/// The host (and port) of a Sync server's address.
pub(crate) fn server_host(server: &str) -> &str {
    let rest = server.split_once("://").map_or(server, |(_, rest)| rest);
    rest.split('/').next().unwrap_or(rest)
}

fn listed(accounts: &[AccountEntry]) -> String {
    listed_refs(&accounts.iter().collect::<Vec<_>>())
}

pub(crate) fn listed_refs(accounts: &[&AccountEntry]) -> String {
    accounts
        .iter()
        .map(|entry| format!("  {}  {}", entry.email, server_host(&entry.server)))
        .collect::<Vec<_>>()
        .join("\n")
}

/// Sends the code, reads it and signs in with it.
async fn sign_in(
    client: &Client,
    server: String,
    email: String,
    recovery_key: Option<String>,
) -> Result<AccountsStatus, CliError> {
    let status = client.send_account_code(server, email).await?;
    let mut recovery_key = recovery_key;
    if let Some(pending) = &status.signing_in {
        eprintln!("{}", code_sent(pending));
        recovery_key = account_keys::for_sign_in(pending, recovery_key).await?;
    }
    let terminal = std::io::stdin().is_terminal();
    let mut lines = BufReader::new(tokio::io::stdin()).lines();
    let mut tries = 0;
    loop {
        tries += 1;
        if terminal {
            eprint!("Code from the email: ");
        }
        let line = lines.next_line().await.map_err(CliError::Stdin)?;
        let Some(code) = line.filter(|code| !code.trim().is_empty()) else {
            return Err(CliError::Usage(
                "no code given: type the six digits from the email".to_owned(),
            ));
        };
        let signed = match &recovery_key {
            Some(key) => client.sign_in_account_with_key(code, key.clone()).await,
            None => client.sign_in_account(code).await,
        };
        match signed {
            Ok(status) => return Ok(status),
            Err(error) if terminal && tries < TRIES && is_bad_code(&error) => {
                // A code that is still waiting can be typed again.
                if client.accounts().await?.signing_in.is_none() {
                    return Err(error.into());
                }
                eprintln!("{error}");
            }
            Err(error) => return Err(error.into()),
        }
    }
}

/// Whether `error` is a code the server didn't take but still waits on, so
/// it can be typed again.
fn is_bad_code(error: &ClientError) -> bool {
    matches!(error, ClientError::Daemon(failure) if failure.kind == FailureKind::WrongCode)
}

/// Where the code went, and what signing in with it does.
fn code_sent(pending: &PendingSignIn) -> String {
    let what = if pending.new_account {
        format!(
            "There's no Account for {} on {} yet: signing in makes one.",
            pending.email, pending.server
        )
    } else {
        format!(
            "It signs this Machine in to the Account for {} on {}.",
            pending.email, pending.server
        )
    };
    let minutes = (pending.expires_at.saturating_sub(now_signed()) + 59_999) / 60_000;
    format!(
        "{} has mailed a code to {}. {what} It works for {minutes} minutes.",
        pending.server, pending.email
    )
}

/// The Machine `wanted` names among `machines`: an id, the start of one,
/// or an exact name.
pub(crate) fn find_machine(
    machines: &[AccountMachine],
    wanted: &str,
) -> Result<MachineId, CliError> {
    let wanted = wanted.trim();
    if let Some(machine) = machines
        .iter()
        .find(|machine| machine.id.to_string().eq_ignore_ascii_case(wanted))
    {
        return Ok(machine.id);
    }
    let named: Vec<&AccountMachine> = machines
        .iter()
        .filter(|machine| machine.name == wanted)
        .collect();
    let candidates = if named.is_empty() {
        let prefix = wanted.to_ascii_lowercase();
        machines
            .iter()
            .filter(|machine| !prefix.is_empty() && machine.id.to_string().starts_with(&prefix))
            .collect()
    } else {
        named
    };
    match candidates.as_slice() {
        [machine] => Ok(machine.id),
        [] => Err(CliError::Usage(format!(
            "no Machine is called \"{wanted}\" or has an id starting \
             with it; `concierge account` lists them"
        ))),
        several => {
            let listed: Vec<String> = several
                .iter()
                .map(|machine| format!("  {}  {}", machine.id, visible(&machine.name)))
                .collect();
            Err(CliError::Usage(format!(
                "\"{wanted}\" could be more than one Machine; name one by more of its id:\n{}",
                listed.join("\n")
            )))
        }
    }
}

/// Where this Machine stands, as lines of text.
fn describe(status: &AccountsStatus, now: u64) -> String {
    let mut text = String::new();
    if status.accounts.is_empty() {
        let _infallible = writeln!(text, "This Machine isn't signed in to any Account.");
    }
    for account in &status.accounts {
        if !text.is_empty() {
            text.push('\n');
        }
        text.push_str(&signed_in(account, now));
    }
    if let Some(pending) = &status.signing_in {
        let _infallible = writeln!(text, "\n{:<16}waiting for the code", "Sign-in");
        let _infallible = writeln!(text, "{:<16}{}", "Sync server", pending.server);
        let _infallible = writeln!(text, "{:<16}{}", "Email", pending.email);
    }
    if let Some(notice) = &status.notice {
        let _infallible = writeln!(text, "\n{:<16}{}", "Notice", visible(notice));
    }
    text
}

/// A signed-in Account and its Machines.
fn signed_in(account: &AccountEntry, now: u64) -> String {
    let mut text = String::new();
    let _infallible = writeln!(text, "{:<16}{}", "Account", account.email);
    if let Some(alias) = &account.alias {
        let _infallible = writeln!(text, "{:<16}{alias}", "Alias");
    }
    let _infallible = writeln!(text, "{:<16}{}", "Sync server", account.server);
    if let Some(problem) = &account.problem {
        let _infallible = writeln!(text, "{:<16}{}", "Problem", visible(problem));
    }
    if let Some(sync) = &account.sync {
        let synced = sync
            .last_synced
            .and_then(|at| u64::try_from(at).ok())
            .filter(|at| *at > 0)
            .map_or_else(|| "never".to_owned(), |at| ago(now.saturating_sub(at)));
        let _infallible = writeln!(text, "{:<16}last synced {synced}", "Sync");
        if sync.unsent > 0 {
            let _infallible = writeln!(text, "{:<16}{} changes not sent yet", "", sync.unsent);
        }
        if let Some(problem) = &sync.problem {
            let _infallible = writeln!(text, "{:<16}{}", "Sync problem", visible(problem));
        }
    }
    let _infallible = writeln!(text, "\nMachines");
    if account.machines.is_empty() {
        let _infallible = writeln!(text, "  none known yet");
    }
    for machine in &account.machines {
        let this = if machine.this { " (this Machine)" } else { "" };
        let seen = u64::try_from(machine.last_seen)
            .map_or_else(|_| "never".to_owned(), |seen| ago(now.saturating_sub(seen)));
        let _infallible = writeln!(
            text,
            "  {}  {}{this}, last seen {seen}",
            machine.id,
            visible(&machine.name)
        );
    }
    text
}

/// Now, in milliseconds since the Unix epoch, as the daemon writes times.
fn now_signed() -> i64 {
    i64::try_from(now_millis()).unwrap_or(i64::MAX)
}

#[cfg(test)]
mod tests {
    use concierge_client::{AccountEntry, AccountMachine, AccountsStatus};
    use concierge_core::AccountId;

    use super::{describe, find_account, find_machine};
    use crate::CliError;

    const WORKSTATION: &str = "0198c3a5-6e0b-7c2a-9d41-5a3f8e2b1c07";
    const LAPTOP: &str = "0198c3a5-aaaa-7c2a-9d41-5a3f8e2b1c07";
    const OLD_LAPTOP: &str = "67e55044-10b1-426f-9247-bb680e5fe0c8";

    fn machine(id: &str, name: &str, this: bool) -> AccountMachine {
        AccountMachine {
            id: id.parse().unwrap(),
            name: name.to_owned(),
            this,
            signed_in: 0,
            last_seen: 1_000,
        }
    }

    fn account_id(n: u128) -> AccountId {
        format!("00000000-0000-7000-8000-{n:012x}").parse().unwrap()
    }

    fn entry(n: u128, server: &str, email: &str, machines: Vec<AccountMachine>) -> AccountEntry {
        AccountEntry {
            account: account_id(n),
            server: server.to_owned(),
            email: email.to_owned(),
            alias: None,
            machines,
            problem: None,
            sync: None,
            signed_out_elsewhere: false,
        }
    }

    fn machines() -> Vec<AccountMachine> {
        vec![
            machine(WORKSTATION, "workstation", true),
            machine(LAPTOP, "laptop", false),
            machine(OLD_LAPTOP, "laptop", false),
        ]
    }

    fn two_accounts() -> AccountsStatus {
        AccountsStatus {
            accounts: vec![
                entry(1, "https://sync.example.com", "ada@example.com", machines()),
                entry(
                    2,
                    "https://work.acme.test:8470/",
                    "ada@acme.test",
                    Vec::new(),
                ),
            ],
            signing_in: None,
            notice: None,
        }
    }

    fn usage<T: std::fmt::Debug>(result: Result<T, CliError>) -> String {
        match result {
            Err(CliError::Usage(message)) => message,
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn a_machine_is_found_by_id_prefix_or_exact_name() {
        let machines = machines();
        assert_eq!(
            find_machine(&machines, WORKSTATION).unwrap().to_string(),
            WORKSTATION
        );
        assert_eq!(
            find_machine(&machines, "67e5").unwrap().to_string(),
            OLD_LAPTOP
        );
        assert_eq!(
            find_machine(&machines, "workstation").unwrap().to_string(),
            WORKSTATION
        );
    }

    #[test]
    fn an_ambiguous_machine_is_refused_with_the_candidates() {
        let machines = machines();
        let message = usage(find_machine(&machines, "laptop"));
        assert!(
            message.contains(LAPTOP) && message.contains(OLD_LAPTOP),
            "{message}"
        );
        let message = usage(find_machine(&machines, "0198"));
        assert!(
            message.contains(LAPTOP) && message.contains(WORKSTATION),
            "{message}"
        );
        assert!(usage(find_machine(&machines, "desktop")).contains("no Machine"));
    }

    #[test]
    fn an_account_is_found_by_email_or_server_host_or_their_start() {
        let status = two_accounts();
        let id = |wanted: &str| find_account(&status, wanted).unwrap().account;
        let ada = account_id(1);
        let acme = account_id(2);
        assert_eq!(id("ada@example.com"), ada);
        assert_eq!(id("ADA@EXAMPLE"), ada);
        assert_eq!(id("sync.example.com"), ada);
        assert_eq!(id("work"), acme);
        assert_eq!(id("work.acme.test:8470"), acme);
        assert_eq!(id("ada@acme"), acme);
    }

    #[test]
    fn an_account_is_found_by_its_alias_or_its_start() {
        let mut status = two_accounts();
        status.accounts[1].alias = Some("Büro".to_owned());
        let id = |wanted: &str| find_account(&status, wanted).unwrap().account;
        assert_eq!(id("büro"), account_id(2));
        assert_eq!(id("BÜ"), account_id(2));
        assert!(describe(&status, 0).contains("Büro"));
    }

    #[test]
    fn an_ambiguous_or_unknown_account_is_refused_with_the_accounts() {
        let status = two_accounts();
        let message = usage(find_account(&status, "ada"));
        assert!(
            message.contains("more than one")
                && message.contains("ada@example.com")
                && message.contains("work.acme.test:8470"),
            "{message}"
        );
        let message = usage(find_account(&status, "nobody"));
        assert!(message.contains("no Account") && message.contains("sync.example.com"));
        assert!(usage(find_account(&status, " ")).contains("no Account"));
    }

    #[test]
    fn an_exact_account_beats_a_longer_one_it_starts() {
        let mut status = two_accounts();
        status.accounts.push(entry(
            3,
            "https://sync.example.com.au",
            "ada@example.com.au",
            Vec::new(),
        ));
        let found = find_account(&status, "ada@example.com").unwrap();
        assert_eq!(found.server, "https://sync.example.com");
    }

    #[test]
    fn signing_out_needs_an_account() {
        let none = AccountsStatus::default();
        assert!(usage(find_account(&none, "ada")).contains("isn't signed in"));
    }

    #[test]
    fn the_status_lists_every_account_marks_this_machine_and_shows_a_notice() {
        let mut status = two_accounts();
        status.notice = Some("Signed out elsewhere.".to_owned());
        let text = describe(&status, 61_000);
        assert!(
            text.contains("workstation (this Machine), last seen 1m ago"),
            "{text}"
        );
        assert!(text.contains("https://sync.example.com") && text.contains("ada@acme.test"));
        assert!(text.contains("Signed out elsewhere."));
        let text = describe(&AccountsStatus::default(), 0);
        assert!(text.contains("isn't signed in to any Account"));
    }
}
