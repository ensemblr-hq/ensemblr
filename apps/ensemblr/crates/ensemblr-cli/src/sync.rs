//! Phase 16's commands (TSC-328), flattened into the CLI's own (Builder
//! C): `ensemblr sync status|sign-in|sign-out|now`, `ensemblr move-here`
//! and `ensemblr keep-it-there`. The CLI can do anything the app can (ADR
//! 0105); each prints the codes' English fallbacks (ADR 0115).

use std::fmt::Write as _;
use std::io::IsTerminal as _;
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

use clap::Subcommand;
use ensemblr_client::{
    Client, ClientError, Failure, LeaseView, MachineApp, MachineView, SyncFailure, SyncOverview,
    SyncStatus, WorkspaceSyncView,
};
use ensemblr_core::{EmailAddress, WorkspaceId};

use crate::refs::WorkspaceRef;
use crate::render::visible;
use crate::{CliError, json, out};

/// Phase 16's commands.
#[derive(Debug, Subcommand)]
pub(crate) enum SyncCommand {
    /// This Machine's Account and its sync.
    Sync {
        #[command(subcommand)]
        command: AccountCommand,
    },
    /// Ask the Machine that holds a Workspace for its lease.
    MoveHere {
        /// The Workspace: its name, its id, or the start of its id.
        workspace: String,
        /// Stop the holder's turns and run scripts first.
        #[arg(long)]
        stop: bool,
    },
    /// Stop asking for a Workspace's lease, and drop the messages that
    /// waited for it.
    KeepItThere {
        /// The Workspace.
        workspace: String,
    },
}

/// `ensemblr sync`'s commands.
#[derive(Debug, Subcommand)]
pub(crate) enum AccountCommand {
    /// Where sync stands, the Account and its Machines.
    Status {
        /// Print JSON.
        #[arg(long)]
        json: bool,
    },
    /// Sign this Machine in: a code is mailed, then asked for, and an
    /// existing Account's Recovery key.
    SignIn {
        /// The Sync server's address, `https://…`.
        server: String,
        /// The Account's email address.
        email: String,
        /// The Account's Recovery key, when it exists already. Without it,
        /// a terminal asks for it when the server says it's needed.
        #[arg(long, value_name = "KEY")]
        recovery_key: Option<String>,
    },
    /// Sign this Machine out.
    SignOut {
        /// Sign out even though changes haven't reached the server.
        #[arg(long)]
        this_machine_only: bool,
    },
    /// Run a sync round now.
    Now,
}

/// Runs `command`.
pub(crate) async fn run(client: &Client, command: SyncCommand) -> Result<(), CliError> {
    match command {
        SyncCommand::Sync { command } => account(client, command).await,
        SyncCommand::MoveHere { workspace, stop } => {
            let workspace = resolve(client, &workspace).await?;
            let view = client.move_here(workspace, stop).await?;
            out(&format!("{}\n", lease_line(&view.lease)))
        }
        SyncCommand::KeepItThere { workspace } => {
            let workspace = resolve(client, &workspace).await?;
            let view = client.keep_it_there(workspace).await?;
            out(&format!("{}\n", lease_line(&view.lease)))
        }
    }
}

/// `ensemblr sync …`.
async fn account(client: &Client, command: AccountCommand) -> Result<(), CliError> {
    match command {
        AccountCommand::Status { json } => {
            let overview = client.sync_overview(false).await?;
            if json {
                out(&json::pretty(&overview)?)
            } else {
                out(&status_text(&overview, now_ms()))
            }
        }
        AccountCommand::Now => {
            let overview = client.sync_overview(true).await?;
            out(&format!("{}\n", status_line(overview.status, now_ms())))
        }
        AccountCommand::SignIn {
            server,
            email,
            recovery_key,
        } => sign_in(client, server, &email, recovery_key).await,
        AccountCommand::SignOut { this_machine_only } => {
            let deleted = client.sign_out(this_machine_only).await?;
            out(if deleted {
                "Signed out. It was the Account's last Machine, so the server deleted the Account.\n"
            } else {
                "Signed out.\n"
            })
        }
    }
}

/// Mails a code, reads it and signs in, asking for the Recovery key when
/// the Account exists and none was given.
async fn sign_in(
    client: &Client,
    server: String,
    email: &str,
    recovery_key: Option<String>,
) -> Result<(), CliError> {
    let email = EmailAddress::parse(email)
        .map_err(|error| CliError::Usage(format!("{email:?} isn't an email address: {error}")))?;
    client
        .request_sign_in_code(server.clone(), email.clone())
        .await?;
    let terminal = std::io::stdin().is_terminal();
    if terminal {
        eprint!("Code from the email to {}: ", visible(email.as_str()));
    }
    let code = read_line().await?;
    let mut recovery_key = recovery_key;
    loop {
        let signed = client
            .sign_in(
                server.clone(),
                email.clone(),
                code.clone(),
                recovery_key.clone(),
            )
            .await;
        match signed {
            Ok(signed) => {
                return out(&signed_in_text(
                    signed.account.email.as_str(),
                    signed.recovery_key.as_deref(),
                ));
            }
            Err(ClientError::Daemon(Failure::Sync(SyncFailure::RecoveryKeyNeeded)))
                if terminal && recovery_key.is_none() =>
            {
                eprint!("The Account exists. Its Recovery key: ");
                recovery_key = Some(read_line().await?);
            }
            Err(error) => return Err(error.into()),
        }
    }
}

/// One line typed on standard input, trimmed; empty is a usage error.
async fn read_line() -> Result<String, CliError> {
    let read = tokio::task::spawn_blocking(|| {
        let mut line = String::new();
        std::io::stdin().read_line(&mut line).map(|_| line)
    })
    .await
    .map_err(|error| stdin_error(std::io::Error::other(error)))?;
    let line = read.map_err(stdin_error)?;
    let line = line.trim();
    if line.is_empty() {
        return Err(CliError::Usage("nothing was typed".to_owned()));
    }
    Ok(line.to_owned())
}

fn stdin_error(source: std::io::Error) -> CliError {
    CliError::Path {
        path: PathBuf::from("standard input"),
        source,
    }
}

/// What signing in prints: a new Account's Recovery key, once.
fn signed_in_text(email: &str, recovery_key: Option<&str>) -> String {
    let mut text = format!("Signed in as {}.\n", visible(email));
    if let Some(key) = recovery_key {
        let _ = write!(
            text,
            "\nRecovery key for the new Account:\n\n    {}\n\nWrite it down and keep it \
             somewhere safe. Another Machine needs it, with the mailed code, to sign in to this \
             Account. Ensemblr doesn't show it again.\n",
            visible(key)
        );
    }
    text
}

/// The Workspace `typed` names: one with a worktree here, or else one
/// another Machine has, from the sync overview.
async fn resolve(client: &Client, typed: &str) -> Result<WorkspaceId, CliError> {
    let Ok(reference) = typed.parse::<WorkspaceRef>();
    let here = reference.resolve(client).await;
    match here {
        Err(CliError::Usage(usage)) => {
            let overview = client.sync_overview(false).await?;
            remote(&overview.workspaces, typed).ok_or(CliError::Usage(usage))
        }
        other => other,
    }
}

/// The Workspace among `views` without a worktree here whose name is
/// `typed`, or whose id starts with it, if just one is.
fn remote(views: &[WorkspaceSyncView], typed: &str) -> Option<WorkspaceId> {
    let typed = typed.trim();
    let named: Vec<_> = views
        .iter()
        .filter(|view| {
            view.remote
                .as_ref()
                .is_some_and(|remote| remote.name.as_str().eq_ignore_ascii_case(typed))
        })
        .map(|view| view.workspace)
        .collect();
    let matching = if named.is_empty() && !typed.is_empty() {
        let prefix = typed.to_ascii_lowercase();
        views
            .iter()
            .filter(|view| view.remote.is_some())
            .map(|view| view.workspace)
            .filter(|id| id.to_string().starts_with(&prefix))
            .collect()
    } else {
        named
    };
    match matching.as_slice() {
        [id] => Some(*id),
        _ => None,
    }
}

/// Milliseconds since the Unix epoch, now.
fn now_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |since| {
            i64::try_from(since.as_millis()).unwrap_or(i64::MAX)
        })
}

/// How long ago `at` was, from `now`, in the largest whole unit.
fn ago(at: i64, now: i64) -> String {
    let seconds = now.saturating_sub(at).max(0) / 1000;
    match seconds {
        0..60 => "just now".to_owned(),
        60..3600 => format!("{} min ago", seconds / 60),
        3600..86_400 => format!("{} h ago", seconds / 3600),
        _ => format!("{} days ago", seconds / 86_400),
    }
}

/// `status` in a few words.
fn status_line(status: SyncStatus, now: i64) -> String {
    match status {
        SyncStatus::SignedOut => "Not signed in: everything stays on this Machine.".to_owned(),
        SyncStatus::Syncing => "Syncing…".to_owned(),
        SyncStatus::Synced { at } => format!("Synced {}.", ago(at, now)),
        SyncStatus::Offline { since } => {
            format!("Offline since {}: work goes on here.", ago(since, now))
        }
        SyncStatus::ClockAhead => {
            "This Machine's clock is ahead of the server's, so it sends nothing until it's set right."
                .to_owned()
        }
        SyncStatus::ServerTooOld => {
            "The Sync server is too old for Ensemblr: update it to server-v0.2.0 or later.".to_owned()
        }
        SyncStatus::RestoredFromBackup => {
            "This Machine was restored from a backup, so it sends nothing.".to_owned()
        }
        SyncStatus::SignedOutElsewhere => "Another Machine signed this one out.".to_owned(),
    }
}

/// A Machine's name, or a stand-in while it's unknown.
fn machine_name(machine: &MachineView) -> String {
    let name = if machine.name.is_empty() {
        "another Machine".to_owned()
    } else {
        visible(&machine.name)
    };
    match &machine.email {
        Some(email) => format!("{name} ({})", visible(email.as_str())),
        None => name,
    }
}

/// `lease` in a few words.
fn lease_line(lease: &LeaseView) -> String {
    match lease {
        LeaseView::Unsynced => "Not synced: it works on this Machine.".to_owned(),
        LeaseView::Here => "On this Machine.".to_owned(),
        LeaseView::Free => "No Machine has it; the next change here takes it.".to_owned(),
        LeaseView::Elsewhere { machine } => format!("Working on {}.", machine_name(machine)),
        LeaseView::Asking { holder, parked, .. } => {
            let waiting = match parked {
                0 => String::new(),
                1 => "; 1 message waits".to_owned(),
                count => format!("; {count} messages wait"),
            };
            format!("Waiting for {}{waiting}.", machine_name(holder))
        }
        LeaseView::Moving { from } => match from {
            Some(from) => format!("Moving here from {}…", machine_name(from)),
            None => "Moving here…".to_owned(),
        },
        LeaseView::Releasing { to } => match to {
            Some(to) => format!("Moving to {}…", machine_name(to)),
            None => "Letting it go…".to_owned(),
        },
    }
}

/// `ensemblr sync status`'s text.
fn status_text(overview: &SyncOverview, now: i64) -> String {
    let mut text = format!("{}\n", status_line(overview.status, now));
    if let Some(account) = &overview.account {
        let _ = writeln!(
            text,
            "Account   {} on {}",
            visible(account.email.as_str()),
            visible(&account.server)
        );
        let _ = writeln!(text, "Key       {}", visible(&account.fingerprint));
        text.push_str("Machines\n");
        for machine in &account.machines {
            let app = match machine.app {
                MachineApp::Concierge => "Concierge",
                MachineApp::Ensemblr => "Ensemblr",
            };
            let this = if machine.id == account.this_machine {
                "  this Machine"
            } else {
                ""
            };
            let _ = writeln!(text, "  {}  {app}{this}", machine_name(machine));
        }
    }
    let elsewhere: Vec<_> = overview
        .workspaces
        .iter()
        .filter(|view| !matches!(view.lease, LeaseView::Here | LeaseView::Unsynced))
        .collect();
    if !elsewhere.is_empty() {
        text.push_str("Workspaces\n");
        for view in elsewhere {
            let id = view.workspace.to_string();
            let name = view
                .remote
                .as_ref()
                .map(|remote| format!("  {}", visible(remote.name.as_str())))
                .unwrap_or_default();
            let _ = writeln!(
                text,
                "  {}{name}  {}",
                id.get(..8).unwrap_or(&id),
                lease_line(&view.lease)
            );
        }
    }
    text
}

#[cfg(test)]
mod tests {
    use clap::Parser;
    use ensemblr_client::{LeaseView, MachineApp, MachineView, SyncOverview, SyncStatus};

    use super::{AccountCommand, SyncCommand, ago, lease_line, status_text};

    #[derive(Debug, Parser)]
    struct Probe {
        #[command(subcommand)]
        command: SyncCommand,
    }

    fn parse(words: &[&str]) -> SyncCommand {
        Probe::try_parse_from(std::iter::once("ensemblr").chain(words.iter().copied()))
            .unwrap()
            .command
    }

    #[test]
    fn the_sync_commands_parse_as_the_phase_names_them() {
        assert!(matches!(
            parse(&["sync", "status", "--json"]),
            SyncCommand::Sync {
                command: AccountCommand::Status { json: true }
            }
        ));
        assert!(matches!(
            parse(&[
                "sync",
                "sign-in",
                "https://sync.example.com",
                "ada@example.com"
            ]),
            SyncCommand::Sync {
                command: AccountCommand::SignIn {
                    recovery_key: None,
                    ..
                }
            }
        ));
        assert!(matches!(
            parse(&["sync", "sign-out", "--this-machine-only"]),
            SyncCommand::Sync {
                command: AccountCommand::SignOut {
                    this_machine_only: true
                }
            }
        ));
        assert!(matches!(
            parse(&["sync", "now"]),
            SyncCommand::Sync {
                command: AccountCommand::Now
            }
        ));
        assert!(matches!(
            parse(&["move-here", "poulenc", "--stop"]),
            SyncCommand::MoveHere { ref workspace, stop: true } if workspace == "poulenc"
        ));
        assert!(matches!(
            parse(&["keep-it-there", "poulenc"]),
            SyncCommand::KeepItThere { ref workspace } if workspace == "poulenc"
        ));
        assert!(Probe::try_parse_from(["ensemblr", "move-here"]).is_err());
    }

    #[test]
    fn a_lease_reads_as_where_the_workspace_works() {
        let brahms = MachineView {
            id: "00000000-0000-0000-0000-000000000002".parse().unwrap(),
            name: "brahms (Ensemblr)".to_owned(),
            app: MachineApp::Ensemblr,
            email: None,
        };
        assert_eq!(
            lease_line(&LeaseView::Elsewhere {
                machine: brahms.clone()
            }),
            "Working on brahms (Ensemblr)."
        );
        assert_eq!(
            lease_line(&LeaseView::Asking {
                holder: brahms,
                busy: Vec::new(),
                parked: 2
            }),
            "Waiting for brahms (Ensemblr); 2 messages wait."
        );
        assert_eq!(ago(0, 125_000), "2 min ago");
        let signed_out = SyncOverview {
            status: SyncStatus::SignedOut,
            account: None,
            workspaces: Vec::new(),
        };
        assert_eq!(
            status_text(&signed_out, 0),
            "Not signed in: everything stays on this Machine.\n"
        );
    }
}
