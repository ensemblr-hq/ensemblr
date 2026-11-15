//! `ensemblr daemon pipe`: what the app's `ssh` runs on another Machine
//! (ADR 0193). It starts the daemon when none answers, writes the banner,
//! and joins its own stdin and stdout to the daemon's socket, so the app
//! speaks the protocol through `ssh`.

use std::io::ErrorKind;
use std::path::Path;
use std::process::{Command, ExitCode, Stdio};

use ensemblr_client::pipe::PipeFailure;
use ensemblr_client::{Banner, ClientError, connect_or_start, daemon_program, places};
use ensemblr_core::paths::Places;
use ensemblr_core::product::Product;
use tokio::io::{self, AsyncWriteExt as _};
use tokio::net::UnixStream;

use crate::CliError;

/// How many of the daemon log's last lines a failure carries.
const LOG_TAIL_LINES: usize = 20;

/// The longest a log line is when it travels in a failure.
const LOG_LINE_MAX: usize = 400;

/// Runs the pipe. Exits 0 when either side closes, and 1 after writing
/// `ENSEMBLR-PIPE-FAILED` when no daemon could be made to answer.
pub(crate) async fn run() -> Result<ExitCode, CliError> {
    let places = match places::places() {
        Ok(places) => places,
        Err(error) => {
            return failed(&PipeFailure {
                kind: "places".to_owned(),
                message: error.to_string(),
                log_tail: Vec::new(),
            })
            .await;
        }
    };
    keep_alive_after_logout();
    // An older or newer daemon is still spliced: the app must see its own
    // `Rejected` to name which side is older.
    match connect_or_start(&places, super::PIPE_CLIENT_NAME, &daemon_program()).await {
        Ok(_) | Err(ClientError::Incompatible { .. }) => {}
        Err(error) => return failed(&failure_of(&error, &places)).await,
    }
    let socket = match UnixStream::connect(&places.socket).await {
        Ok(socket) => socket,
        Err(error) => {
            return failed(&PipeFailure {
                kind: "not_ready".to_owned(),
                message: format!("{}: {error}", places.socket.display()),
                log_tail: log_tail(&places.log_file()),
            })
            .await;
        }
    };
    let mut stdout = io::stdout();
    let banner = Banner::Ready {
        version: ensemblr_client::pipe::PIPE_VERSION,
        channel: Product::built().channel,
    };
    write_line(&mut stdout, &banner).await?;
    let mut terminal = io::join(io::stdin(), stdout);
    let mut socket = socket;
    match io::copy_bidirectional(&mut terminal, &mut socket).await {
        Ok(_) => Ok(ExitCode::SUCCESS),
        Err(error)
            if matches!(
                error.kind(),
                ErrorKind::BrokenPipe | ErrorKind::ConnectionReset | ErrorKind::UnexpectedEof
            ) =>
        {
            Ok(ExitCode::SUCCESS)
        }
        Err(error) => Err(CliError::Output(error)),
    }
}

async fn write_line(stdout: &mut io::Stdout, banner: &Banner) -> Result<(), CliError> {
    let line = format!("{}\n", banner.line());
    stdout
        .write_all(line.as_bytes())
        .await
        .map_err(CliError::Output)?;
    stdout.flush().await.map_err(CliError::Output)
}

async fn failed(failure: &PipeFailure) -> Result<ExitCode, CliError> {
    write_line(&mut io::stdout(), &Banner::Failed(failure.clone())).await?;
    Ok(ExitCode::FAILURE)
}

fn failure_of(error: &ClientError, places: &Places) -> PipeFailure {
    let kind = match error {
        ClientError::Spawn { .. } => "spawn",
        ClientError::DaemonFailed { .. } => "daemon_failed",
        ClientError::DaemonRefused { .. } => "refused",
        _ => "not_ready",
    };
    PipeFailure {
        kind: kind.to_owned(),
        message: crate::render::error_chain(error),
        log_tail: log_tail(&places.log_file()),
    }
}

/// The last lines of the daemon's log, each cut short.
fn log_tail(log: &Path) -> Vec<String> {
    let Ok(text) = std::fs::read_to_string(log) else {
        return Vec::new();
    };
    let lines: Vec<&str> = text.lines().collect();
    let skip = lines.len().saturating_sub(LOG_TAIL_LINES);
    lines
        .iter()
        .skip(skip)
        .map(|line| line.chars().take(LOG_LINE_MAX).collect())
        .collect()
}

/// Linux: when the channel's systemd user unit is installed, starts it, so
/// the daemon outlives this `ssh` session. Skipped when a path variable
/// moves the places: that isn't the user's own installation.
fn keep_alive_after_logout() {
    if !cfg!(target_os = "linux") {
        return;
    }
    let channel = Product::built().channel;
    let spec = channel.spec();
    let variables = spec.environment;
    if [
        variables.dirs,
        variables.root,
        variables.config_dir,
        variables.data_dir,
        variables.socket,
    ]
    .iter()
    .any(|name| std::env::var_os(name).is_some())
    {
        return;
    }
    let unit = format!("{}-daemon.service", spec.service_name);
    let systemctl = |verb: &str| {
        Command::new("systemctl")
            .args(["--user", verb, &unit])
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .is_ok_and(|status| status.success())
    };
    if systemctl("cat") {
        let _ = systemctl("start");
    }
}
