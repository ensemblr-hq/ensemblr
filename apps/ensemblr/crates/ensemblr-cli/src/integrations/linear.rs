//! Linear account commands and Linear's Work on issue script.

use std::fmt::Write as _;
use std::os::unix::process::CommandExt as _;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use clap::Subcommand;
use ensemblr_client::ClientError;
use ensemblr_client::integrations::{LinearAccountInfo, LinearScriptKind, TrackerAccountState};
use ensemblr_core::appimage::scrub_launch;

use crate::render::{error_chain, visible};
use crate::{CliError, Target, json, out};

/// `ensemblr linear`'s commands.
#[derive(Debug, Subcommand)]
pub(crate) enum LinearCommand {
    /// Open an issue in Ensemblr from Linear's Work on issue menu.
    Open {
        /// Issue identifier, or `LINEAR_ISSUE_IDENTIFIER`.
        #[arg(long, value_name = "ID")]
        issue: Option<String>,
        /// Project or Workspace folder, or `LINEAR_WORK_DIR`.
        #[arg(long, value_name = "DIR")]
        work_dir: Option<PathBuf>,
    },
    /// Configure Linear's custom script to open issues in Ensemblr.
    #[command(name = "setup-script")]
    SetUpScript {
        /// Replace another program's custom script.
        #[arg(long)]
        replace: bool,
    },
    /// Connect a Linear organization: open the page printed, sign in, and
    /// pick the organization. One connected again gets new tokens.
    Connect,
    /// The Linear accounts on this Machine.
    #[command(alias = "list")]
    Accounts {
        /// Print JSON.
        #[arg(long)]
        json: bool,
    },
    /// Disconnect an account: its token is revoked and its cached issues
    /// forgotten.
    Disconnect {
        /// Its id, its organization's name or its URL key.
        account: String,
    },
}

/// Runs the Linear `command` against the daemon at `target` and returns any error.
pub(super) async fn run(target: &Target, command: LinearCommand) -> Result<(), CliError> {
    match command {
        LinearCommand::Open { issue, work_dir } => open(target, issue, work_dir).await,
        LinearCommand::SetUpScript { replace } => setup_script(target, replace).await,
        LinearCommand::Connect => {
            let client = target.connect().await?;
            let started = client.linear_sign_in().await?;
            eprintln!("Open this page to connect Linear, then pick the organization:");
            out(&format!("{}\n", started.url))?;
            let account = client.await_linear_sign_in(started.attempt).await?;
            eprintln!(
                "Connected {} as {}.",
                visible(&account.organization_name),
                visible(&account.viewer_name)
            );
            Ok(())
        }
        LinearCommand::Accounts { json } => {
            let accounts = target
                .connect()
                .await?
                .integrations_overview()
                .await?
                .linear;
            if json {
                out(&json::pretty(&accounts)?)
            } else {
                out(&table(&accounts))
            }
        }
        LinearCommand::Disconnect { account } => {
            let client = target.connect().await?;
            let accounts = client.integrations_overview().await?.linear;
            let named = named(&accounts, &account)?;
            client.linear_sign_out(named.id).await?;
            eprintln!("Disconnected {}.", visible(&named.organization_name));
            Ok(())
        }
    }
}

/// Sets up Linear's custom script through `target` and prints the resulting path and entry.
///
/// Set `replace` to allow overwriting another program's command. Returns any setup or output error.
async fn setup_script(target: &Target, replace: bool) -> Result<(), CliError> {
    let state = target
        .connect()
        .await?
        .set_up_linear_script(replace)
        .await?;
    let entry = match state.kind {
        LinearScriptKind::Missing => "No custom script is configured.".to_owned(),
        LinearScriptKind::Ensemblr => "The custom script opens issues in Ensemblr.".to_owned(),
        LinearScriptKind::OtherEnsemblr { path } | LinearScriptKind::Other { path } => {
            format!(
                "The custom script runs {}.",
                visible(&path.to_string_lossy())
            )
        }
        LinearScriptKind::Unreadable => "The custom script configuration is unreadable.".to_owned(),
    };
    out(&format!(
        "{}\n{entry}\n",
        visible(&state.path.to_string_lossy())
    ))
}

/// Opens `issue` at `work_dir` through the daemon at `target` and activates the app.
/// Missing flags use Linear's environment variables. Relative folders start at the CLI's current directory.
/// Returns usage, path, daemon or launch errors.
async fn open(
    target: &Target,
    issue: Option<String>,
    work_dir: Option<PathBuf>,
) -> Result<(), CliError> {
    let issue = issue
        .or_else(|| std::env::var("LINEAR_ISSUE_IDENTIFIER").ok())
        .filter(|value| !value.is_empty())
        .ok_or_else(|| {
            CliError::Usage("give --issue ID or set LINEAR_ISSUE_IDENTIFIER".to_owned())
        })?;
    let work_dir = work_dir
        .or_else(|| std::env::var_os("LINEAR_WORK_DIR").map(PathBuf::from))
        .filter(|path| !path.as_os_str().is_empty())
        .map(|path| std::path::absolute(&path).map_err(|source| CliError::Path { path, source }))
        .transpose()?;
    let result = target
        .connect()
        .await?
        .open_linear_issue(issue, work_dir)
        .await;
    match result {
        Ok(opened) => show_app(opened.shown),
        Err(error) => {
            if matches!(error, ClientError::Daemon(_))
                && let Err(launch_error) = show_app(false)
            {
                eprintln!("ensemblr: {}", error_chain(&launch_error));
            }
            Err(error.into())
        }
    }
}

/// Activates the app on macOS, or starts the Linux app if it hasn't been `shown`.
fn show_app(shown: bool) -> Result<(), CliError> {
    if cfg!(target_os = "linux") && shown {
        return Ok(());
    }

    let executable = std::env::current_exe()
        .map_err(|error| CliError::Failed(format!("couldn't locate the Ensemblr CLI: {error}")))?;

    #[cfg(target_os = "macos")]
    if let Some(bundle) = mac_bundle(&executable) {
        let mut command = Command::new("/usr/bin/open");
        scrub_launch(&mut command, false);
        let status = command
            .arg("-a")
            .arg(bundle)
            .status()
            .map_err(|error| launch_error(bundle, &error))?;
        return if status.success() {
            Ok(())
        } else {
            Err(launch_error(bundle, &status))
        };
    }

    #[cfg(target_os = "linux")]
    {
        show_linux_app(&executable)
    }

    #[cfg(not(target_os = "linux"))]
    {
        let mut command = Command::new(executable.with_file_name("ensemblr-app"));
        scrub_launch(&mut command, false);
        spawn_app(command)
    }
}

/// Starts the Linux app from the install containing `executable`, with its own extraction
/// when the CLI is running unpacked. The runtime owns cleanup of the unpacked files
/// after the app exits.
///
/// # Errors
///
/// The launch command could not start or its private temporary directory could not be created.
#[cfg(target_os = "linux")]
fn show_linux_app(executable: &Path) -> Result<(), CliError> {
    use std::fs::Permissions;
    use std::os::unix::fs::PermissionsExt as _;

    use ensemblr_core::appimage::{is_extracted, private_extract_env, verified_launcher};

    let appimage = std::env::var_os("APPIMAGE");
    let appdir = std::env::var_os("APPDIR");
    let inherited_appimage = appimage.is_some() || appdir.is_some();
    let image = verified_launcher(Some(executable), appimage, appdir.as_deref());
    let sibling = executable.with_file_name("ensemblr-app");
    let program = image.as_deref().unwrap_or(&sibling);
    let mut command = Command::new(program);
    scrub_launch(&mut command, inherited_appimage);

    let unpack = image
        .as_ref()
        .and(appdir.as_deref())
        .and_then(|path| Path::new(path).canonicalize().ok())
        .filter(|mount| is_extracted(Some(mount.as_os_str())));
    let private_dir = if let Some(unpack) = unpack {
        let temp = std::env::var_os("TMPDIR")
            .filter(|value| !value.is_empty())
            .map_or_else(|| PathBuf::from("/tmp"), PathBuf::from);
        let base = temp
            .canonicalize()
            .map_err(|error| launch_error(program, &error))?;
        let base = if base.starts_with(unpack) {
            Path::new("/tmp")
        } else {
            &base
        };
        let dir = tempfile::Builder::new()
            .prefix("ensemblr-app-")
            .permissions(Permissions::from_mode(0o700))
            .tempdir_in(base)
            .map_err(|error| launch_error(program, &error))?;
        command.envs(private_extract_env(dir.path(), std::env::var_os("TMPDIR")));
        Some(dir)
    } else {
        None
    };

    spawn_app(command)?;
    if let Some(dir) = private_dir {
        let _ = dir.keep();
    }
    Ok(())
}

/// Returns the enclosing app bundle for a CLI executable under `Contents/MacOS`.
/// Both macOS bundle layouts are activated through Launch Services.
#[cfg(target_os = "macos")]
fn mac_bundle(executable: &Path) -> Option<&Path> {
    let macos = executable.parent().filter(|path| path.ends_with("MacOS"))?;
    let contents = macos.parent().filter(|path| path.ends_with("Contents"))?;
    contents
        .parent()
        .filter(|path| path.extension().is_some_and(|ext| ext == "app"))
}

/// Starts the app `command` in its own process group with no inherited terminal streams.
fn spawn_app(mut command: Command) -> Result<(), CliError> {
    command
        .process_group(0)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|error| launch_error(Path::new(command.get_program()), &error))?;
    Ok(())
}

/// Formats the launch error for `program` and its underlying `cause`.
fn launch_error(program: &Path, cause: &dyn std::fmt::Display) -> CliError {
    CliError::Failed(format!("couldn't open {}: {cause}", program.display()))
}

/// The account `typed` names: its full id, else the one organization
/// whose name or URL key it is, ignoring case. An id wins over a name, and
/// two accounts that match are refused: disconnecting revokes a token.
fn named<'a>(
    accounts: &'a [LinearAccountInfo],
    typed: &str,
) -> Result<&'a LinearAccountInfo, CliError> {
    let typed = typed.trim();
    if let Some(account) = accounts
        .iter()
        .find(|held| held.id.to_string().eq_ignore_ascii_case(typed))
    {
        return Ok(account);
    }
    let matching: Vec<&LinearAccountInfo> = accounts
        .iter()
        .filter(|held| {
            held.organization_name.eq_ignore_ascii_case(typed)
                || held.url_key.eq_ignore_ascii_case(typed)
        })
        .collect();
    match matching.as_slice() {
        [account] => Ok(account),
        [] => Err(CliError::Usage(format!(
            "no Linear account `{}` is connected; `ensemblr linear accounts` lists them",
            visible(typed)
        ))),
        several => Err(CliError::Usage(format!(
            "{} Linear accounts match `{}`; use the id `ensemblr linear accounts` shows",
            several.len(),
            visible(typed)
        ))),
    }
}

/// One line per account: organization, who, and whether it works.
fn table(accounts: &[LinearAccountInfo]) -> String {
    if accounts.is_empty() {
        return "No Linear account is connected. Run `ensemblr linear connect`.\n".to_owned();
    }
    let mut text = String::new();
    for account in accounts {
        let state = match account.state {
            TrackerAccountState::WaitingForFleet => "waiting for the Fleet",
            TrackerAccountState::Connected => "connected",
            TrackerAccountState::ReconnectRequired => "connect again",
        };
        let _ = writeln!(
            text,
            "{}  {} ({})  {}  {state}",
            account.id,
            visible(&account.organization_name),
            visible(&account.url_key),
            visible(&account.viewer_name)
        );
    }
    text
}

#[cfg(test)]
mod tests {
    use ensemblr_client::integrations::{LinearAccountInfo, TrackerAccountState};
    use ensemblr_core::integrations::{LinearAccountId, LinearOrganizationId};

    use super::{named, table};

    /// Checks the bundle path used for activation and the unbundled fallback.
    #[cfg(target_os = "macos")]
    #[test]
    fn mac_linear_open_targets_the_app_bundle_containing_the_cli() {
        use std::path::Path;

        let bundle = Path::new("/Applications/Ensemblr Preview.app");
        for cli in ["ensemblr-cli", "ensemblr"] {
            assert_eq!(
                super::mac_bundle(&bundle.join("Contents/MacOS").join(cli)),
                Some(bundle)
            );
        }
        assert_eq!(super::mac_bundle(Path::new("/bin/ensemblr")), None);
    }

    fn account(id: u128, name: &str, key: &str) -> LinearAccountInfo {
        LinearAccountInfo {
            capabilities: ensemblr_core::integrations::IssueCapabilities {
                label_filter: true,
                assignee_filter: true,
                search: true,
                create: true,
                update_state: true,
                container_filter: true,
                update_assignee: true,
                update_priority: true,
                comments: true,
                assets: true,
            },
            id: LinearAccountId::from_uuid(uuid::Uuid::from_u128(id)),
            organization: LinearOrganizationId::new(key),
            organization_name: name.to_owned(),
            url_key: key.to_owned(),
            viewer_id: "ada".to_owned(),
            viewer_name: "Ada".to_owned(),
            state: TrackerAccountState::Connected,
        }
    }

    #[test]
    fn disconnect_takes_an_id_before_a_name_and_refuses_two_matches() {
        let later = uuid::Uuid::from_u128(2).to_string();
        let accounts = [
            account(1, &later, "first"),
            account(2, "Acme", "acme"),
            account(3, "Acme", "acme-eu"),
        ];

        assert_eq!(named(&accounts, &later).unwrap().url_key, "acme");
        assert_eq!(named(&accounts, "ACME-EU").unwrap().url_key, "acme-eu");
        assert!(named(&accounts, "acme").is_err());
        assert!(named(&accounts, "nobody").is_err());
    }

    #[test]
    fn the_table_names_each_organization_and_whether_it_works() {
        assert!(table(&[]).contains("ensemblr linear connect"));
        let account = LinearAccountInfo {
            capabilities: ensemblr_core::integrations::IssueCapabilities {
                label_filter: true,
                assignee_filter: true,
                search: true,
                create: true,
                update_state: true,
                container_filter: true,
                update_assignee: true,
                update_priority: true,
                comments: true,
                assets: true,
            },
            id: LinearAccountId::from_uuid(uuid::Uuid::nil()),
            organization: LinearOrganizationId::new("org"),
            organization_name: "Acme".to_owned(),
            url_key: "acme".to_owned(),
            viewer_id: "ada".to_owned(),
            viewer_name: "Ada".to_owned(),
            state: TrackerAccountState::ReconnectRequired,
        };
        let text = table(&[account]);
        assert!(text.contains("Acme (acme)  Ada  connect again"), "{text}");
    }
}
