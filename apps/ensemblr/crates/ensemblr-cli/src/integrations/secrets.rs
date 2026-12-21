//! Builder A: `ensemblr secrets`: the Secret rows of the app, a Project or
//! a Workspace. A value is read from stdin, never from the command line,
//! and is never printed back: only names and lengths are.

use std::fmt::Write as _;
use std::io::{BufRead as _, IsTerminal as _, Read, Write as _};
use std::os::fd::{AsFd, OwnedFd};

use clap::{Args, Subcommand};
use ensemblr_client::Client;
use ensemblr_client::integrations::{SecretRow, SecretValue};
use ensemblr_core::integrations::SecretScope;
use rustix::termios::{LocalModes, OptionalActions, Termios, tcgetattr, tcsetattr};

use crate::refs::{ProjectRef, WorkspaceRef};
use crate::{CliError, json, out};

/// `ensemblr secrets`'s commands.
#[derive(Debug, Subcommand)]
pub(crate) enum SecretsCommand {
    /// The Secret rows of a scope: names and lengths, never values.
    #[command(visible_alias = "ls")]
    List {
        #[command(flatten)]
        scope: ScopeArgs,
        /// Print JSON.
        #[arg(long)]
        json: bool,
    },
    /// Set a Secret row, its value read from stdin.
    Set {
        /// The variable's name.
        name: String,
        #[command(flatten)]
        scope: ScopeArgs,
    },
    /// Remove a Secret row.
    #[command(visible_alias = "rm")]
    Remove {
        /// The variable's name.
        name: String,
        #[command(flatten)]
        scope: ScopeArgs,
    },
    /// Keep secrets in a file in the data folder, because this Machine has
    /// no keyring: a server with no desktop session, say. The file is
    /// readable only by this user but isn't encrypted by a login.
    UseFileStore {
        /// Accept without asking.
        #[arg(long)]
        yes: bool,
    },
}

/// Which scope: the app's when neither is named.
#[derive(Debug, Args)]
pub(crate) struct ScopeArgs {
    /// A Project's rows: its name, its id, or the start of its id.
    #[arg(long, conflicts_with = "workspace")]
    project: Option<ProjectRef>,
    /// A Workspace's rows.
    #[arg(long)]
    workspace: Option<WorkspaceRef>,
}

impl ScopeArgs {
    async fn resolve(&self, client: &Client) -> Result<SecretScope, CliError> {
        Ok(match (&self.project, &self.workspace) {
            (Some(project), _) => SecretScope::Repository(project.resolve(client).await?),
            (None, Some(workspace)) => SecretScope::Workspace(workspace.resolve(client).await?),
            (None, None) => SecretScope::App,
        })
    }
}

/// Runs `command`.
pub(super) async fn run(client: &Client, command: SecretsCommand) -> Result<(), CliError> {
    match command {
        SecretsCommand::List { scope, json } => {
            let rows = client.secret_rows(scope.resolve(client).await?).await?;
            if json {
                out(&json::pretty(&rows)?)
            } else {
                out(&table(&rows))
            }
        }
        SecretsCommand::Set { name, scope } => {
            let scope = scope.resolve(client).await?;
            let value = read_secret("the value")?;
            let rows = client
                .set_secret_row(scope, name, SecretValue::new(value), None)
                .await?;
            out(&table(&rows))
        }
        SecretsCommand::Remove { name, scope } => {
            let scope = scope.resolve(client).await?;
            let rows = client.delete_secret_row(scope, name).await?;
            out(&table(&rows))
        }
        SecretsCommand::UseFileStore { yes } => {
            eprintln!(
                "This keeps every secret this daemon stores (sign-ins, Secret rows) in a file \
                 in its data folder instead of a keyring. Anyone who can read your files can \
                 read them."
            );
            if !yes && !confirmed()? {
                return Err(CliError::Usage(
                    "not accepted: pass --yes to accept".to_owned(),
                ));
            }
            client.accept_weak_secret_store().await?;
            out("Secrets now go to the file store.\n")
        }
    }
}

/// Asks on a terminal whether to go on; anything but `y` is no.
fn confirmed() -> Result<bool, CliError> {
    if !std::io::stdin().is_terminal() {
        return Ok(false);
    }
    eprint!("Use the file store? [y/N] ");
    std::io::stderr().flush().map_err(stdin_failed)?;
    let mut answer = String::new();
    std::io::stdin()
        .read_line(&mut answer)
        .map_err(stdin_failed)?;
    Ok(answer.trim().eq_ignore_ascii_case("y"))
}

/// A secret from stdin, less one line ending; `what` names it in the
/// prompt when stdin is a terminal.
pub(super) fn read_secret(what: &str) -> Result<String, CliError> {
    let mut stdin = std::io::stdin();
    let terminal = stdin.is_terminal();
    read_secret_from(&mut stdin, what, terminal)
}

/// Reads one guarded line from a terminal, or all of redirected `input`.
fn read_secret_from<R>(input: &mut R, what: &str, terminal: bool) -> Result<String, CliError>
where
    R: Read + AsFd,
{
    let mut value = String::new();
    if terminal {
        let _guard = EchoGuard::hide(input.as_fd()).map_err(stdin_failed)?;
        eprint!("Type {what}, then press Enter: ");
        std::io::stderr().flush().map_err(stdin_failed)?;
        std::io::BufReader::new(input)
            .read_line(&mut value)
            .map_err(stdin_failed)?;
        eprintln!();
    } else {
        input.read_to_string(&mut value).map_err(stdin_failed)?;
    }
    if value.ends_with('\n') {
        value.pop();
        if value.ends_with('\r') {
            value.pop();
        }
    }
    if value.is_empty() {
        return Err(CliError::Usage(format!("{what} is empty")));
    }
    Ok(value)
}

/// Restores the terminal even when reading or validating the value fails.
struct EchoGuard {
    terminal: OwnedFd,
    original: Termios,
}

impl EchoGuard {
    fn hide(terminal: impl AsFd) -> std::io::Result<Self> {
        let terminal = rustix::io::dup(terminal)?;
        let original = tcgetattr(&terminal)?;
        let mut hidden = original.clone();
        hidden
            .local_modes
            .remove(LocalModes::ECHO | LocalModes::ECHONL);
        tcsetattr(&terminal, OptionalActions::Now, &hidden)?;
        Ok(Self { terminal, original })
    }
}

impl Drop for EchoGuard {
    fn drop(&mut self) {
        let _ = tcsetattr(&self.terminal, OptionalActions::Now, &self.original);
    }
}

fn stdin_failed(source: std::io::Error) -> CliError {
    CliError::Path {
        path: "stdin".into(),
        source,
    }
}

/// One line per row: its name and how long its value is.
fn table(rows: &[SecretRow]) -> String {
    if rows.is_empty() {
        return "No Secret rows.\n".to_owned();
    }
    rows.iter().fold(String::new(), |mut text, row| {
        let _ = writeln!(
            text,
            "{}  {} bytes  {}",
            row.name, row.length, row.updated_at
        );
        text
    })
}

#[cfg(test)]
mod tests {
    use std::ffi::OsString;
    use std::io::{Read as _, Seek as _, SeekFrom, Write as _};
    use std::sync::mpsc;
    use std::time::Duration;

    use ensemblr_client::integrations::SecretRow;
    use portable_pty::{CommandBuilder, PtySize, native_pty_system};

    use super::{read_secret, read_secret_from, table};

    const PTY_CHILD: &str = "ENSEMBLR_SECRET_PTY_CHILD";
    const SECRET: &str = "phase-14-tty-secret";

    #[test]
    fn a_row_shows_its_name_and_length_never_a_value() {
        let rows = [SecretRow {
            name: "API_KEY".to_owned(),
            length: 12,
            updated_at: "2026-10-26T00:00:00Z".to_owned(),
            reach: ensemblr_protocol::SecretRowReach::Alone,
        }];
        assert_eq!(table(&rows), "API_KEY  12 bytes  2026-10-26T00:00:00Z\n");
        assert_eq!(table(&[]), "No Secret rows.\n");
    }

    #[test]
    fn redirected_input_keeps_all_content_less_one_line_ending() {
        let mut input = tempfile::tempfile().unwrap();
        input.write_all(b"first\nsecond\r\n").unwrap();
        input.seek(SeekFrom::Start(0)).unwrap();

        assert_eq!(
            read_secret_from(&mut input, "the value", false).unwrap(),
            "first\nsecond"
        );
    }

    #[test]
    fn a_secret_typed_in_a_terminal_is_not_echoed() {
        let pair = native_pty_system()
            .openpty(PtySize {
                rows: 24,
                cols: 80,
                pixel_width: 0,
                pixel_height: 0,
            })
            .unwrap();
        let executable = std::env::current_exe().unwrap();
        let mut command = CommandBuilder::from_argv(vec![
            executable.into_os_string(),
            OsString::from("--exact"),
            OsString::from("integrations::secrets::tests::secret_input_pty_child"),
            OsString::from("--ignored"),
            OsString::from("--nocapture"),
        ]);
        command.env(PTY_CHILD, "1");
        let mut child = pair.slave.spawn_command(command).unwrap();
        drop(pair.slave);

        let mut reader = pair.master.try_clone_reader().unwrap();
        let mut writer = pair.master.take_writer().unwrap();
        let (chunks, received) = mpsc::channel();
        let reading = std::thread::spawn(move || {
            let mut buffer = [0_u8; 256];
            loop {
                match reader.read(&mut buffer) {
                    Ok(0) | Err(_) => break,
                    Ok(count) => {
                        if chunks.send(buffer[..count].to_vec()).is_err() {
                            break;
                        }
                    }
                }
            }
        });

        let mut output = Vec::new();
        while !String::from_utf8_lossy(&output).contains("press Enter") {
            output.extend(
                received
                    .recv_timeout(Duration::from_secs(10))
                    .expect("the guarded prompt"),
            );
        }
        writer.write_all(format!("{SECRET}\n").as_bytes()).unwrap();
        writer.flush().unwrap();
        let status = child.wait().unwrap();
        drop(writer);
        while let Ok(chunk) = received.recv_timeout(Duration::from_millis(50)) {
            output.extend(chunk);
        }
        reading.join().unwrap();

        let output = String::from_utf8_lossy(&output);
        assert!(status.success(), "child failed: {output}");
        assert!(output.contains("SECRET_READ_OK"), "child output: {output}");
        assert!(!output.contains(SECRET), "the terminal echoed the secret");
    }

    #[test]
    #[ignore = "run only as the child of the PTY regression test"]
    fn secret_input_pty_child() {
        if std::env::var_os(PTY_CHILD).is_none() {
            return;
        }
        let value = read_secret("the value").unwrap();
        assert_eq!(value.len(), SECRET.len());
        println!("SECRET_READ_OK");
    }
}
