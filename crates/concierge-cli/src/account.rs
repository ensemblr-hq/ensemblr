//! `concierge account`: this Machine's Account on a Sync server, signing
//! in with the code the server mails, and signing Machines out (ADR 0065).

use std::fmt::Write as _;
use std::io::IsTerminal;

use clap::Subcommand;
use concierge_client::{
    AccountMachine, AccountStatus, Client, ClientError, FailureKind, PendingSignIn, SignedInAccount,
};
use concierge_core::MachineId;
use tokio::io::{AsyncBufReadExt, BufReader};

use crate::render::{ago, now_millis};
use crate::{CliError, out};

/// How many codes a person typing them gets to try.
const TRIES: usize = 3;

/// What to do with the Account. Without a command, show where this
/// Machine stands.
#[derive(Debug, Subcommand)]
#[expect(
    clippy::enum_variant_names,
    reason = "clap names the subcommands after them: sign-in, sign-out, sign-out-machine"
)]
pub(crate) enum AccountCommand {
    /// Sign this Machine in to an Account. The Sync server mails a code to
    /// EMAIL, which you type in; signing in with it makes the Account when
    /// the address has none. The code is read from stdin when it isn't a
    /// terminal.
    SignIn {
        /// The Sync server's address: https:// and its host, or http:// for
        /// a server on this computer.
        #[arg(value_name = "SERVER")]
        server: String,
        /// The address the Account is known by.
        #[arg(value_name = "EMAIL")]
        email: String,
    },
    /// Sign this Machine out of its Account, or forget a code on its way.
    SignOut {
        /// Forget the Account here even when the Sync server can't be told,
        /// for a server that is gone for good. A server that wasn't told
        /// refuses this Machine's next sign-in until another of the
        /// Account's Machines or its operator signs it out.
        #[arg(long)]
        force: bool,
    },
    /// Sign another of the Account's Machines out. Its token stops working
    /// at once.
    SignOutMachine {
        /// The Machine: its id, the start of its id, or its exact name.
        #[arg(value_name = "MACHINE")]
        machine: String,
    },
}

/// Shows the Account, or changes it and shows where it stands after.
pub(crate) async fn account(
    client: &Client,
    command: Option<AccountCommand>,
) -> Result<(), CliError> {
    let status = match command {
        None => client.account().await?,
        Some(AccountCommand::SignIn { server, email }) => sign_in(client, server, email).await?,
        Some(AccountCommand::SignOut { force: false }) => client.sign_out_account().await?,
        Some(AccountCommand::SignOut { force: true }) => client.forget_account().await?,
        Some(AccountCommand::SignOutMachine { machine }) => {
            let current = client.account().await?;
            let machine = find_machine(&current, &machine)?;
            client.sign_out_machine(machine).await?
        }
    };
    out(&describe(&status, now_millis()));
    Ok(())
}

/// Sends the code, reads it and signs in with it.
async fn sign_in(
    client: &Client,
    server: String,
    email: String,
) -> Result<AccountStatus, CliError> {
    let status = client.send_account_code(server, email).await?;
    if let AccountStatus::CodeSent(pending) = &status {
        eprintln!("{}", code_sent(pending));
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
        match client.sign_in_account(code).await {
            Ok(status) => return Ok(status),
            Err(error) if terminal && tries < TRIES && is_bad_code(&error) => {
                // A code that is still waiting can be typed again.
                if !matches!(client.account().await?, AccountStatus::CodeSent(_)) {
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

/// The Machine `wanted` names among the Account's: an id, the start of
/// one, or an exact name.
pub(crate) fn find_machine(status: &AccountStatus, wanted: &str) -> Result<MachineId, CliError> {
    let AccountStatus::SignedIn(account) = status else {
        return Err(CliError::Usage(
            "this Machine isn't signed in to an Account".to_owned(),
        ));
    };
    let wanted = wanted.trim();
    if let Some(machine) = account
        .machines
        .iter()
        .find(|machine| machine.id.to_string().eq_ignore_ascii_case(wanted))
    {
        return Ok(machine.id);
    }
    let named: Vec<&AccountMachine> = account
        .machines
        .iter()
        .filter(|machine| machine.name == wanted)
        .collect();
    let candidates = if named.is_empty() {
        let prefix = wanted.to_ascii_lowercase();
        account
            .machines
            .iter()
            .filter(|machine| !prefix.is_empty() && machine.id.to_string().starts_with(&prefix))
            .collect()
    } else {
        named
    };
    match candidates.as_slice() {
        [machine] => Ok(machine.id),
        [] => Err(CliError::Usage(format!(
            "no Machine signed in to the Account is called \"{wanted}\" or has an id starting \
             with it; `concierge account` lists them"
        ))),
        several => {
            let listed: Vec<String> = several
                .iter()
                .map(|machine| format!("  {}  {}", machine.id, machine.name))
                .collect();
            Err(CliError::Usage(format!(
                "\"{wanted}\" could be more than one Machine; name one by more of its id:\n{}",
                listed.join("\n")
            )))
        }
    }
}

/// Where this Machine stands, as lines of text.
fn describe(status: &AccountStatus, now: u64) -> String {
    let mut text = String::new();
    let mut line = |label: &str, value: &str| {
        // Writing to a String can't fail.
        let _infallible = writeln!(text, "{label:<16}{value}");
    };
    match status {
        AccountStatus::SignedOut { notice } => {
            line("Account", "signed out");
            if let Some(notice) = notice {
                line("Notice", notice);
            }
        }
        AccountStatus::CodeSent(pending) => {
            line("Account", "waiting for the code");
            line("Sync server", &pending.server);
            line("Email", &pending.email);
        }
        AccountStatus::SignedIn(account) => return signed_in(account, now),
    }
    text
}

/// A signed-in Account and its Machines.
fn signed_in(account: &SignedInAccount, now: u64) -> String {
    let mut text = String::new();
    let _infallible = writeln!(text, "{:<16}signed in", "Account");
    let _infallible = writeln!(text, "{:<16}{}", "Sync server", account.server);
    let _infallible = writeln!(text, "{:<16}{}", "Email", account.email);
    if let Some(problem) = &account.problem {
        let _infallible = writeln!(text, "{:<16}{problem}", "Problem");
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
            machine.id, machine.name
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
    use concierge_client::{AccountMachine, AccountStatus, SignedInAccount};

    use super::{describe, find_machine};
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

    fn signed_in() -> AccountStatus {
        AccountStatus::SignedIn(SignedInAccount {
            server: "https://sync.example.com".to_owned(),
            email: "ada@example.com".to_owned(),
            machines: vec![
                machine(WORKSTATION, "workstation", true),
                machine(LAPTOP, "laptop", false),
                machine(OLD_LAPTOP, "laptop", false),
            ],
            problem: None,
            sync: None,
        })
    }

    fn usage(result: Result<concierge_core::MachineId, CliError>) -> String {
        match result {
            Err(CliError::Usage(message)) => message,
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn a_machine_is_found_by_id_prefix_or_exact_name() {
        let status = signed_in();
        assert_eq!(
            find_machine(&status, WORKSTATION).unwrap().to_string(),
            WORKSTATION
        );
        assert_eq!(
            find_machine(&status, "67e5").unwrap().to_string(),
            OLD_LAPTOP
        );
        assert_eq!(
            find_machine(&status, "workstation").unwrap().to_string(),
            WORKSTATION
        );
    }

    #[test]
    fn an_ambiguous_machine_is_refused_with_the_candidates() {
        let status = signed_in();
        let message = usage(find_machine(&status, "laptop"));
        assert!(
            message.contains(LAPTOP) && message.contains(OLD_LAPTOP),
            "{message}"
        );
        let message = usage(find_machine(&status, "0198"));
        assert!(
            message.contains(LAPTOP) && message.contains(WORKSTATION),
            "{message}"
        );
        assert!(usage(find_machine(&status, "desktop")).contains("no Machine"));
    }

    #[test]
    fn signing_a_machine_out_needs_an_account() {
        let message = usage(find_machine(
            &AccountStatus::SignedOut { notice: None },
            "laptop",
        ));
        assert!(message.contains("isn't signed in"));
    }

    #[test]
    fn the_status_marks_this_machine_and_shows_a_notice() {
        let text = describe(&signed_in(), 61_000);
        assert!(
            text.contains("workstation (this Machine), last seen 1m ago"),
            "{text}"
        );
        assert!(text.contains("https://sync.example.com"));
        let text = describe(
            &AccountStatus::SignedOut {
                notice: Some("Signed out elsewhere.".to_owned()),
            },
            0,
        );
        assert!(text.contains("signed out") && text.contains("Signed out elsewhere."));
    }
}
