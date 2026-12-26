//! The Recovery key of an Account (ADR 0098): asking for it when this
//! Machine signs in to an Account that exists, showing a new one once, and
//! unlocking an Account signed in without it.

use std::io::IsTerminal;

use concierge_client::{AccountEntry, AccountKeyStatus, Client, PendingSignIn};
use concierge_core::AccountId;
use rustix::termios::{LocalModes, OptionalActions, Termios, tcgetattr, tcsetattr};
use tokio::io::{AsyncBufReadExt, BufReader};

use crate::{CliError, out};

/// The Recovery key to sign in to `pending`'s Account with: none for an
/// Account the sign-in makes, `given` if there is one, or what the user
/// types. Empty means signing in locked.
pub(crate) async fn for_sign_in(
    pending: &PendingSignIn,
    given: Option<String>,
) -> Result<Option<String>, CliError> {
    if pending.new_account {
        return Ok(None);
    }
    if given.is_some() {
        return Ok(given);
    }
    // Piped, stdin carries the emailed code; `unlock` takes the key later.
    if !std::io::stdin().is_terminal() {
        return Ok(None);
    }
    eprintln!(
        "This Machine needs the Account's Recovery key to read anything in it. Without it, the \
         Machine signs in but syncs nothing until you run `concierge account unlock`."
    );
    read_key("Recovery key (or press Enter to skip): ").await
}

/// Reads a Recovery key: typed on a terminal after `prompt`, which doesn't
/// show it, or one line on stdin when that isn't a terminal. A key never
/// has to go in the arguments, which `ps` and the shell's history keep.
async fn read_key(prompt: &str) -> Result<Option<String>, CliError> {
    let hidden = std::io::stdin().is_terminal().then(|| {
        eprint!("{prompt}");
        EchoOff::start()
    });
    let line = BufReader::new(tokio::io::stdin())
        .lines()
        .next_line()
        .await
        .map_err(CliError::Stdin);
    if hidden.is_some() {
        // The Enter that ended the key wasn't shown either.
        eprintln!();
    }
    drop(hidden);
    Ok(line?
        .map(|line| line.trim().to_owned())
        .filter(|line| !line.is_empty()))
}

/// Keeps the terminal from showing what is typed until it is dropped, so a
/// key stays out of the screen, its scrollback and its recordings.
struct EchoOff {
    /// The terminal's settings before, put back on drop; `None` when echo
    /// couldn't be turned off.
    saved: Option<Termios>,
}

impl EchoOff {
    fn start() -> Self {
        let hide = || -> rustix::io::Result<Termios> {
            let saved = tcgetattr(std::io::stdin())?;
            let mut hidden = saved.clone();
            hidden.local_modes = saved.local_modes.difference(LocalModes::ECHO);
            tcsetattr(std::io::stdin(), OptionalActions::Now, &hidden)?;
            Ok(saved)
        };
        match hide() {
            Ok(saved) => Self { saved: Some(saved) },
            Err(error) => {
                eprintln!("(couldn't hide what you type: {error})");
                Self { saved: None }
            }
        }
    }
}

impl Drop for EchoOff {
    fn drop(&mut self) {
        if let Some(saved) = &self.saved
            && let Err(error) = tcsetattr(std::io::stdin(), OptionalActions::Now, saved)
        {
            eprintln!("(couldn't show typing again: {error}; run `stty echo`)");
        }
    }
}

/// What the command says in place of a Recovery key it won't print to
/// anything but a terminal: a pipe or a file would keep it, or lose it.
fn waits(email: &str) -> String {
    format!(
        "A Recovery key for {email} is waiting to be shown. Run `concierge account` in a \
         terminal, or open Settings in Concierge, to see it once.\n"
    )
}

/// Shows each Recovery key waiting to be shown, once, and tells the daemon
/// it was. Only on a terminal: anywhere else the key stays waiting, because
/// output that is piped or redirected can be lost or kept.
pub(crate) async fn show_new(
    client: &Client,
    accounts: &[AccountEntry],
    print_key: bool,
) -> Result<(), CliError> {
    for keys in client.account_keys().await? {
        let Some(recovery_key) = &keys.recovery_key else {
            continue;
        };
        let email = accounts
            .iter()
            .find(|entry| entry.account == keys.account)
            .map_or("this Account", |entry| entry.email.as_str());
        if !print_key && !std::io::stdout().is_terminal() {
            eprint!("{}", waits(email));
            continue;
        }
        show_key(&recovery_key_text(email, recovery_key))?;
        client.recovery_key_seen(keys.account).await?;
    }
    Ok(())
}

/// Writes the key text to stdout; a failed write is an error, so the key
/// stays waiting instead of being marked seen.
///
/// `text` is what to write.
///
/// # Errors
///
/// stdout can't be written.
fn show_key(text: &str) -> Result<(), CliError> {
    write_key(&mut std::io::stdout().lock(), text)
}

/// Writes `text` to `writer` and flushes it.
///
/// # Errors
///
/// The write or the flush fails.
fn write_key(writer: &mut impl std::io::Write, text: &str) -> Result<(), CliError> {
    writer
        .write_all(text.as_bytes())
        .and_then(|()| writer.flush())
        .map_err(|error| CliError::App(format!("couldn't show the Recovery key: {error}")))
}

/// What a new Recovery key says, once.
///
/// `email` names the Account, `recovery_key` is its new key. Returns the
/// text, ending with a line break.
fn recovery_key_text(email: &str, recovery_key: &str) -> String {
    format!(
        "Recovery key for {email}:\n\n    {recovery_key}\n\nWrite it down and keep it somewhere \
         safe. A new Machine needs it, along with the emailed code, to read this Account. If \
         every Machine and this key are lost, nobody can read what the Account holds, not even \
         the server's operator. Concierge doesn't show it again.\n"
    )
}

/// Unlocks `account` with `given`, or with the key the user types or
/// pipes in.
///
/// `client` asks the daemon.
///
/// # Errors
///
/// No key is given, or the daemon refuses it.
pub(crate) async fn unlock(
    client: &Client,
    account: &AccountEntry,
    given: Option<String>,
) -> Result<(), CliError> {
    let all = client.account_keys().await?;
    if status_of(&all, account.account).is_some_and(|keys| !keys.locked) {
        out(&format!(
            "{} isn't locked on this Machine.\n",
            account.email
        ));
        return Ok(());
    }
    let recovery_key = match given {
        Some(given) => given,
        None => read_key("Recovery key: ")
            .await?
            .ok_or_else(|| CliError::Usage("no Recovery key given".to_owned()))?,
    };
    client.unlock_account(account.account, recovery_key).await?;
    out(&format!(
        "Unlocked {}. This Machine starts syncing it now.\n",
        account.email
    ));
    Ok(())
}

/// Makes a new Recovery key for `account` and shows it once.
///
/// `client` asks the daemon. `print_key` allows writing the key when stdout
/// isn't a terminal.
///
/// # Errors
///
/// The daemon refuses, or the key can't be shown.
pub(crate) async fn new_recovery_key(
    client: &Client,
    account: &AccountEntry,
    print_key: bool,
) -> Result<(), CliError> {
    let keys = client.new_recovery_key(account.account).await?;
    if let Some(recovery_key) =
        status_of(&keys, account.account).and_then(|keys| keys.recovery_key.as_deref())
    {
        if !print_key && !std::io::stdout().is_terminal() {
            eprint!("{}", waits(&account.email));
            return Ok(());
        }
        show_key(&format!(
            "{}The old Recovery key no longer works on a new Machine.\n",
            recovery_key_text(&account.email, recovery_key)
        ))?;
        client.recovery_key_seen(account.account).await?;
    }
    Ok(())
}

fn status_of(keys: &[AccountKeyStatus], account: AccountId) -> Option<&AccountKeyStatus> {
    keys.iter().find(|keys| keys.account == account)
}

#[cfg(test)]
mod tests {
    use super::{recovery_key_text, waits, write_key};

    #[test]
    fn a_key_kept_from_a_pipe_says_where_to_see_it_and_not_what_it_is() {
        let text = waits("ada@example.com");
        assert!(text.contains("ada@example.com") && text.contains("terminal"));
    }

    #[test]
    fn a_new_recovery_key_is_shown_with_why_it_matters() {
        let text = recovery_key_text("ada@example.com", "ABCD-EFGH");
        assert!(text.contains("ABCD-EFGH"));
        assert!(text.contains("nobody can read"));
    }

    #[test]
    fn a_failed_write_of_the_key_is_an_error() {
        struct Broken;
        impl std::io::Write for Broken {
            fn write(&mut self, _: &[u8]) -> std::io::Result<usize> {
                Err(std::io::ErrorKind::BrokenPipe.into())
            }
            fn flush(&mut self) -> std::io::Result<()> {
                Ok(())
            }
        }
        assert!(write_key(&mut Broken, "key").is_err());
    }
}
