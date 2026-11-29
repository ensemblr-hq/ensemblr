//! `concierge-daemon`: the headless daemon (ADR 0003).
//!
//! Run by a systemd user unit on Linux and a launchd agent on macOS. It
//! finds the user's `claude`, keeps its history, Project directories and
//! every Task's Scratch in its data directory, serves clients on
//! `daemon.sock` (or `CONCIERGE_SOCKET`) and stops cleanly on SIGTERM or
//! SIGINT. On Linux the data directory is `$XDG_DATA_HOME/concierge` and the
//! socket is `$XDG_RUNTIME_DIR/concierge/daemon.sock`. On macOS both, and the
//! sandbox settings below, are in `~/Library/Application Support/Concierge`;
//! the XDG variables don't count there.
//!
//! A Task that holds Computer use gets `concierge-computer-use-mcp`, which
//! it also expects next to its own binary. A Task at Full access is told
//! to drive Concierge with the terminal client `concierge` next to it.
//!
//! Tasks below Full access run in bubblewrap with `concierge-sandbox-init`,
//! which it expects next to its own binary, and with the user's sandbox
//! settings from `$XDG_CONFIG_HOME/concierge/sandbox.json`. Without a
//! working sandbox only Full access runs, and the log says what to change.
//!
//! Automations' webhooks are served on `127.0.0.1:47831`, or on the port in
//! `CONCIERGE_WEBHOOK_PORT`; a port that is taken turns webhooks off and the
//! daemon runs on. Login and wake come from logind on the system bus on
//! Linux, and from the boot session and `IOKit`'s power notifications on
//! macOS.
//!
//! The daemon keeps one `claude` started ahead of the next Chat so its first
//! token comes sooner (ADR 0023). `CONCIERGE_WARM_SPARE=0` turns that off.
//!
//! A client can ask it to restart (`concierge daemon restart`, or the UI's
//! notice that an update is waiting). It waits for the Tasks that work, or
//! stops them at once if told to, then exits with status 75 so the service
//! manager starts the upgraded binary (ADR 0025).
//!
//! It logs to the file `CONCIERGE_LOG_FILE` names, an absolute path or one
//! under `~/`, which is how both launchd agents send it to
//! `~/Library/Logs/Concierge/daemon.log`. Without one it logs to the journal
//! when systemd started it, and to stderr otherwise.
//! `CONCIERGE_LOG` picks what gets logged, in `tracing`'s target syntax:
//! `info` (the default), `debug`, or `info,concierge_daemon=debug`.

use std::env;
use std::ffi::{OsStr, OsString};
use std::fs::{DirBuilder, OpenOptions};
use std::io::{self, Write as _};
use std::os::unix::fs::DirBuilderExt;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::sync::Arc;

use concierge_daemon::{
    ClaudeSearch, ComputerUseSetup, Config, Daemon, DesktopNotifier, RESTART_EXIT_STATUS,
    StartError, WarmSpareSetup,
};
use concierge_protocol::{LogSink, SocketPathError, default_socket_path};
use ensemblr_claude::Cli;
use ensemblr_codex::Codex;
use ensemblr_pi::Pi;
use ensemblr_sandbox::{Sandbox, Unavailable, candidates};
use tokio::signal::unix::{SignalKind, signal};
use tracing::level_filters::LevelFilter;
use tracing_subscriber::filter::Targets;
use tracing_subscriber::layer::SubscriberExt;
use tracing_subscriber::util::SubscriberInitExt;
use tracing_subscriber::{Layer, fmt};

/// The syslog identifier of the daemon's journal entries.
const JOURNAL_IDENTIFIER: &str = "concierge-daemon";

/// The variable that names the file the daemon logs to.
const LOG_FILE: &str = "CONCIERGE_LOG_FILE";

/// The program that runs first inside every sandbox.
const SANDBOX_INIT: &str = "concierge-sandbox-init";

/// The terminal client, which Tasks at Full access are told to drive
/// Concierge with.
const TERMINAL_CLIENT: &str = "concierge";

/// Why the daemon couldn't run.
#[derive(Debug, thiserror::Error)]
enum MainError {
    #[error(transparent)]
    Socket(#[from] SocketPathError),
    #[error("HOME isn't set")]
    NoHome,
    #[error("couldn't create {}", path.display())]
    DataDirectory {
        path: PathBuf,
        #[source]
        source: io::Error,
    },
    #[error(transparent)]
    Start(#[from] StartError),
    #[error("couldn't listen for signals")]
    Signals(#[source] io::Error),
    #[error("couldn't restart the updated application")]
    UpdateRelaunch(#[source] io::Error),
}

#[tokio::main]
async fn main() -> ExitCode {
    if let Some(status) = ensemblr_update::daemon::watchdog_entry() {
        return status;
    }
    if env::args_os()
        .nth(1)
        .is_some_and(|argument| argument == "--version")
    {
        return print_version();
    }
    let log = init_logging();
    match run(log).await {
        Ok(status) => status,
        Err(error) => {
            tracing::error!(error = %describe(&error), "the daemon stopped");
            ExitCode::FAILURE
        }
    }
}

async fn run(log: LogSink) -> Result<ExitCode, MainError> {
    let socket = default_socket_path()?;
    let home = env::var_os("HOME")
        .filter(|home| !home.is_empty())
        .map(PathBuf::from)
        .ok_or(MainError::NoHome)?;
    let data = data_directory(&home);
    DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(&data)
        .map_err(|source| MainError::DataDirectory {
            path: data.clone(),
            source,
        })?;

    let cli = find_claude().await;
    let others = OtherHarnesses::find().await;
    let login_path = login_path(cli.as_ref(), &others).await;
    let sandbox = find_sandbox(login_path.as_ref()).await;
    let settings = config_directory(&home).join("sandbox.json");
    // macOS's Trash is `~/.Trash`, which the daemon finds itself.
    let trash = cfg!(target_os = "linux").then(|| data_home(&home).join("Trash"));
    let ensemblr = ensemblr_places(&home);
    let ensemblr_root = ensemblr_bridge::release::root(&home);
    let config = others
        .configure(Config::new(socket, data, home, cli.clone()))
        .with_login_path(login_path.clone());
    let config = match ensemblr {
        Some(EnsemblrPlaces {
            file,
            data_dir: Some(data_dir),
        }) => config.with_ensemblr(file).with_ensemblr_data_dir(data_dir),
        Some(EnsemblrPlaces {
            file,
            data_dir: None,
        }) => config.with_ensemblr(file),
        None => config,
    };
    let config = config.with_ensemblr_root(ensemblr_root);
    let config = match trash {
        Some(trash) => config.with_trash(trash),
        None => config,
    };
    let config = config
        .with_claude_search(ClaudeSearch::LoginShell)
        .with_notifier(Arc::new(DesktopNotifier::new()))
        .with_sandbox(sandbox)
        .with_sandbox_settings(settings)
        .with_log(log)
        .with_computer_use(ComputerUseSetup {
            mcp: find_computer_use_mcp(),
            ..ComputerUseSetup::default()
        });
    let config = match webhook_port() {
        Some(port) => config.with_webhook_port(port),
        None => config,
    };
    let config = match find_terminal_client(login_path.as_ref()) {
        Some(command) => config.with_terminal_client(command),
        None => config,
    };
    let config = config
        .with_warm_spare(warm_spare())
        .with_catalog_probe(true)
        .with_model_probe(true);
    // Signals are set up before the socket, so nothing can start a Task
    // that a signal would then leave running.
    let mut terminate = signal(SignalKind::terminate()).map_err(MainError::Signals)?;
    let mut interrupt = signal(SignalKind::interrupt()).map_err(MainError::Signals)?;
    let daemon = match Daemon::start(config) {
        Ok(daemon) => daemon,
        Err(StartError::UpdateRestart(relaunch)) => {
            relaunch.run().map_err(MainError::UpdateRelaunch)?;
            return Ok(ExitCode::SUCCESS);
        }
        Err(error) => return Err(error.into()),
    };
    // Clients can connect while `claude` answers; the answer only goes to
    // the log.
    if let Some(cli) = cli {
        tokio::spawn(async move { check_claude(&cli).await });
    }
    others.check();
    let (status, relaunch) = tokio::select! {
        _ = terminate.recv() => (ExitCode::SUCCESS, None),
        _ = interrupt.recv() => (ExitCode::SUCCESS, None),
        relaunch = daemon.update_restart_due() => (ExitCode::SUCCESS, Some(relaunch)),
        // A client asked for a restart and the Tasks allow it. The distinct
        // status makes the service manager start the upgraded binary.
        () = daemon.restart_due() => {
            tracing::info!("restarting at a client's request");
            (ExitCode::from(RESTART_EXIT_STATUS), None)
        }
    };
    daemon.shutdown().await;
    if let Some(relaunch) = relaunch {
        relaunch.run().map_err(MainError::UpdateRelaunch)?;
    }
    Ok(status)
}

/// `concierge-daemon --version`, the one argument it takes. Packaging runs
/// it to check that the binary starts.
fn print_version() -> ExitCode {
    let version = concat!("concierge-daemon ", env!("CARGO_PKG_VERSION"));
    match writeln!(io::stdout().lock(), "{version}") {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("couldn't print the version: {error}");
            ExitCode::FAILURE
        }
    }
}

/// Logs the version of the user's `claude`, or why it couldn't be read.
async fn check_claude(cli: &Cli) {
    match cli.check_version().await {
        Ok(version) => {
            tracing::info!(program = %cli.program().display(), %version, "found claude");
        }
        Err(error) => {
            tracing::warn!(error = %describe(&error), "couldn't read claude's version");
        }
    }
}

/// The optional Harnesses' programs found on this Machine (ADR 0087,
/// ADR 0089).
struct OtherHarnesses {
    codex: Option<Codex>,
    pi: Option<Pi>,
}

impl OtherHarnesses {
    async fn find() -> Self {
        Self {
            codex: find_codex().await,
            pi: find_pi().await,
        }
    }

    /// `config` running Codex and Pi Tasks on what was found.
    fn configure(&self, config: Config) -> Config {
        let config = match self.codex.clone() {
            Some(codex) => config.with_codex(codex),
            None => config,
        };
        match self.pi.clone() {
            Some(pi) => config.with_pi(pi),
            None => config,
        }
    }

    /// Logs the versions in the background.
    fn check(self) {
        if let Some(codex) = self.codex {
            tokio::spawn(async move { check_codex(&codex).await });
        }
        if let Some(pi) = self.pi {
            tokio::spawn(async move { check_pi(&pi).await });
        }
    }
}

/// Logs the version of the user's `codex`, or why it couldn't be read.
async fn check_codex(codex: &Codex) {
    match codex.check_version().await {
        Ok(version) => {
            tracing::info!(program = %codex.program().display(), %version, "found codex");
        }
        Err(error) => {
            tracing::warn!(error = %describe(&error), "couldn't read codex's version");
        }
    }
}

/// The user's `codex`, or `None` when it isn't installed: Codex is
/// optional, so its absence is only noted (ADR 0087).
async fn find_codex() -> Option<Codex> {
    match Codex::locate().await {
        Ok(codex) => Some(codex),
        Err(error) => {
            tracing::info!(error = %describe(&error), "no codex; Codex Tasks are read-only here");
            None
        }
    }
}

/// Logs the version of the user's `pi`, or why it couldn't be read, with a
/// warning when it is outside the versions Concierge was tested with.
async fn check_pi(pi: &Pi) {
    match pi.check_version().await {
        Ok(version) => {
            tracing::info!(program = %pi.program().display(), %version, "found pi");
        }
        Err(error) => {
            tracing::warn!(error = %describe(&error), "couldn't read pi's version");
        }
    }
}

/// The user's `pi`, or `None` when it isn't installed: Pi is optional, so
/// its absence is only noted (ADR 0089).
async fn find_pi() -> Option<Pi> {
    match Pi::locate().await {
        Ok(pi) => Some(pi),
        Err(error) => {
            tracing::info!(error = %describe(&error), "no pi; Pi Tasks are read-only here");
            None
        }
    }
}

/// The user's `claude`, or `None` when it isn't installed. The daemon runs
/// either way; a Task that needs `claude` says what's missing.
async fn find_claude() -> Option<Cli> {
    match Cli::locate().await {
        Ok(cli) => Some(cli),
        Err(error) => {
            tracing::error!(error = %describe(&error), "couldn't find claude; Tasks can't run until it's installed, which the next check notices");
            None
        }
    }
}

/// The `PATH` the login shell gave the Harness the daemon found: Claude
/// Code's, else Codex's, else Pi's, or `None` when none has one (ADR 0013,
/// ADR 0200). The program is located again for it, which asks the login
/// shell once more, only on a Machine without Claude Code.
async fn login_path(cli: Option<&Cli>, others: &OtherHarnesses) -> Option<OsString> {
    found_login_path(cli, others).await.map(|path| {
        // Where Claude Code's and Codex's Installs put them, last, behind
        // the user's own entries (ADR 0199).
        env::var_os("HOME").map_or_else(
            || path.clone(),
            |home| ensemblr_harness::with_local_bin(&path, Path::new(&home)),
        )
    })
}

/// [`login_path`] before `~/.local/bin` is added.
async fn found_login_path(cli: Option<&Cli>, others: &OtherHarnesses) -> Option<OsString> {
    if let Some(path) = cli.and_then(Cli::path) {
        return Some(path.clone());
    }
    let found = [
        others.codex.is_some().then_some("codex"),
        others.pi.is_some().then_some("pi"),
    ];
    for name in found.into_iter().flatten() {
        let Ok(located) = ensemblr_harness::locate_program(name).await else {
            continue;
        };
        let path = located
            .environment
            .into_iter()
            .find_map(|(variable, value)| (variable == "PATH").then_some(value));
        if path.is_some() {
            return path;
        }
    }
    None
}

/// The sandbox for Tasks below Full access: on Linux the first `bwrap` on
/// the login shell's `PATH`, then on the daemon's own, then in `/usr/bin`,
/// that can start one here; on macOS the system's `sandbox-exec`.
async fn find_sandbox(login_path: Option<&OsString>) -> Result<Sandbox, Unavailable> {
    let init = env::current_exe()
        .ok()
        .and_then(|daemon| Some(daemon.parent()?.join(SANDBOX_INIT)))
        .filter(|init| init.is_file())
        .ok_or_else(|| Unavailable {
            reason: format!("{SANDBOX_INIT} is missing from this install"),
            fix: "Reinstall Concierge.".to_owned(),
        })?;
    let own = env::var_os("PATH");
    let paths: Vec<&OsStr> = login_path
        .into_iter()
        .chain(own.as_ref())
        .map(OsString::as_os_str)
        .collect();
    let sandbox = Sandbox::probe(candidates(&paths), init).await;
    match &sandbox {
        Ok(sandbox) => {
            tracing::info!(program = %sandbox.program().display(), "Tasks below Full access run in this sandbox");
        }
        Err(unavailable) => tracing::warn!(%unavailable, "only Full access can run"),
    }
    sandbox
}

/// `concierge-computer-use-mcp`, which `claude` starts for a Task that
/// holds Computer use, or `None` when it isn't next to the daemon's binary.
fn find_computer_use_mcp() -> Option<PathBuf> {
    let mcp = env::current_exe()
        .ok()
        .and_then(|daemon| Some(daemon.parent()?.join(concierge_computer_use::MCP_BINARY)))
        .filter(|mcp| mcp.is_file());
    if mcp.is_none() {
        tracing::warn!(
            "{} isn't next to the daemon's binary; Computer use can't start",
            concierge_computer_use::MCP_BINARY
        );
    }
    mcp
}

/// The command a Task at Full access runs the terminal client with
/// (ADR 0036): `concierge` when the login shell's `PATH` finds the one next
/// to the daemon's binary, its full path when it finds another or none, as
/// in the AppImage, and `None` when there is none next to the daemon.
fn find_terminal_client(login_path: Option<&OsString>) -> Option<PathBuf> {
    let own = env::current_exe()
        .ok()
        .and_then(|daemon| Some(daemon.parent()?.join(TERMINAL_CLIENT)))
        .filter(|client| client.is_file());
    let Some(own) = own else {
        tracing::warn!(
            "{TERMINAL_CLIENT} isn't next to the daemon's binary; Tasks aren't told about it"
        );
        return None;
    };
    // A Harness runs with the login shell's `PATH`, or the daemon's own
    // when the shell gave none (ADR 0013).
    let path = login_path.cloned().or_else(|| env::var_os("PATH"));
    Some(client_command(own, path.as_deref()))
}

/// How to run `own`, the terminal client: by its name when the first one
/// `path` finds is that same file, by its full path otherwise.
fn client_command(own: PathBuf, path: Option<&OsStr>) -> PathBuf {
    let found = path
        .into_iter()
        .flat_map(env::split_paths)
        .filter(|directory| directory.is_absolute())
        .map(|directory| directory.join(TERMINAL_CLIENT))
        .find(|candidate| candidate.is_file());
    let same = found.is_some_and(|found| {
        match (std::fs::canonicalize(found), std::fs::canonicalize(&own)) {
            (Ok(found), Ok(own)) => found == own,
            _ => false,
        }
    });
    if same {
        PathBuf::from(TERMINAL_CLIENT)
    } else {
        own
    }
}

/// The port from `CONCIERGE_WEBHOOK_PORT`, or `None` to use the default. A
/// value that isn't a port is logged and ignored.
fn webhook_port() -> Option<u16> {
    let value = env::var("CONCIERGE_WEBHOOK_PORT").ok()?;
    parse_port(&value).or_else(|| {
        tracing::warn!(%value, "CONCIERGE_WEBHOOK_PORT isn't a port; using the default");
        None
    })
}

/// The warm spare is on unless `CONCIERGE_WARM_SPARE` turns it off with
/// `0`, `off`, `false` or `no`.
fn warm_spare() -> WarmSpareSetup {
    match env::var("CONCIERGE_WARM_SPARE") {
        Ok(value) if parse_switch(&value) == Some(false) => {
            tracing::info!("CONCIERGE_WARM_SPARE turns the warm spare off");
            WarmSpareSetup::off()
        }
        Ok(value) if parse_switch(&value).is_none() && !value.trim().is_empty() => {
            tracing::warn!(%value, "CONCIERGE_WARM_SPARE isn't on or off; keeping a warm spare");
            WarmSpareSetup::on()
        }
        _ => WarmSpareSetup::on(),
    }
}

/// `Some(true)` for `1`, `on`, `true` and `yes`, `Some(false)` for `0`,
/// `off`, `false` and `no`, whatever the case; `None` for anything else.
fn parse_switch(value: &str) -> Option<bool> {
    match value.trim().to_ascii_lowercase().as_str() {
        "1" | "on" | "true" | "yes" => Some(true),
        "0" | "off" | "false" | "no" => Some(false),
        _ => None,
    }
}

fn parse_port(value: &str) -> Option<u16> {
    value.trim().parse().ok().filter(|port| *port != 0)
}

/// Where Concierge looks for Ensemblr.
struct EnsemblrPlaces {
    /// Ensemblr's control file.
    file: PathBuf,
    /// Release Ensemblr's data directory, whose absence with the file's says
    /// Ensemblr isn't installed; `None` for a file named by hand.
    data_dir: Option<PathBuf>,
}

/// Ensemblr's control file (ADR 0124): `CONCIERGE_ENSEMBLR_CONTROL_FILE`
/// when it names an absolute path, as for a Dev build of Ensemblr, else
/// Release Ensemblr's, beside its socket, with its data directory. `None`
/// on Linux without `XDG_RUNTIME_DIR`, where Ensemblr has no socket.
fn ensemblr_places(home: &Path) -> Option<EnsemblrPlaces> {
    use ensemblr_bridge::release::{self, Os};
    let named = env::var_os("CONCIERGE_ENSEMBLR_CONTROL_FILE")
        .map(PathBuf::from)
        .filter(|path| path.is_absolute());
    if let Some(file) = named {
        return Some(EnsemblrPlaces {
            file,
            data_dir: None,
        });
    }
    let os = Os::current();
    let file = release::control_file(os, home, env::var_os("XDG_RUNTIME_DIR").as_deref())?;
    let data_dir = release::data_dir(os, home, env::var_os("XDG_DATA_HOME").as_deref());
    Some(EnsemblrPlaces {
        file,
        data_dir: Some(data_dir),
    })
}

/// The directory of the user's settings: the data directory on macOS,
/// `$XDG_CONFIG_HOME/concierge`, or `~/.config/concierge`, elsewhere.
fn config_directory(home: &Path) -> PathBuf {
    if cfg!(target_os = "macos") {
        return data_directory(home);
    }
    env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .filter(|path| path.is_absolute())
        .unwrap_or_else(|| home.join(".config"))
        .join("concierge")
}

/// The data directory: `~/Library/Application Support/Concierge` on macOS,
/// `$XDG_DATA_HOME/concierge`, or `~/.local/share/concierge`, elsewhere.
/// `concierge_protocol::default_socket_path` puts the socket in the macOS
/// one.
fn data_directory(home: &Path) -> PathBuf {
    if cfg!(target_os = "macos") {
        home.join("Library")
            .join("Application Support")
            .join("Concierge")
    } else {
        data_home(home).join("concierge")
    }
}

/// `$XDG_DATA_HOME`, or `~/.local/share`: where the daemon's data
/// directory and the user's trash are.
fn data_home(home: &Path) -> PathBuf {
    env::var_os("XDG_DATA_HOME")
        .map(PathBuf::from)
        .filter(|path| path.is_absolute())
        .unwrap_or_else(|| home.join(".local").join("share"))
}

/// Sets up logging and says where it goes.
fn init_logging() -> LogSink {
    let filter = env::var("CONCIERGE_LOG")
        .ok()
        .and_then(|targets| targets.parse::<Targets>().ok())
        .unwrap_or_else(|| Targets::new().with_default(LevelFilter::INFO));
    // The Mac app's launchd agent names the file, since launchd expands
    // neither `~` nor variables in a plist's own log paths.
    let file = env::var_os(LOG_FILE).and_then(|value| {
        let path = log_file_path(&value, env::var_os("HOME").as_deref().map(Path::new));
        if path.is_none() {
            eprintln!("{LOG_FILE} isn't an absolute path or one under ~/, logging to stderr");
        }
        path
    });
    if let Some(path) = file {
        match append_output_to(&path) {
            Ok(()) => {
                tracing_subscriber::registry()
                    .with(fmt::layer().with_writer(io::stderr).with_filter(filter))
                    .init();
                return LogSink::File { path };
            }
            Err(error) => eprintln!(
                "couldn't open {}, logging to stderr: {error}",
                path.display()
            ),
        }
    }
    // systemd sets JOURNAL_STREAM for a unit whose output goes to the
    // journal; write structured entries there instead of plain lines.
    if env::var_os("JOURNAL_STREAM").is_some() {
        match tracing_journald::layer() {
            Ok(journald) => {
                tracing_subscriber::registry()
                    .with(
                        journald
                            .with_syslog_identifier(JOURNAL_IDENTIFIER.to_owned())
                            .with_filter(filter),
                    )
                    .init();
                return LogSink::Journal {
                    identifier: JOURNAL_IDENTIFIER.to_owned(),
                };
            }
            Err(error) => eprintln!("couldn't reach the journal, logging to stderr: {error}"),
        }
    }
    tracing_subscriber::registry()
        .with(fmt::layer().with_writer(io::stderr).with_filter(filter))
        .init();
    LogSink::Stderr
}

/// The file `CONCIERGE_LOG_FILE` names: an absolute path, or one that starts
/// with `~/`, under `home`.
fn log_file_path(value: &OsStr, home: Option<&Path>) -> Option<PathBuf> {
    let path = Path::new(value);
    let path = match path.strip_prefix("~") {
        Ok(rest) if !rest.as_os_str().is_empty() => home?.join(rest),
        Ok(_) => return None,
        Err(_) => path.to_path_buf(),
    };
    path.is_absolute().then_some(path)
}

/// Appends standard output and standard error, panics included, to `path`,
/// creating it and its folder when they're missing.
fn append_output_to(path: &Path) -> io::Result<()> {
    if let Some(folder) = path.parent() {
        DirBuilder::new().recursive(true).create(folder)?;
    }
    let file = OpenOptions::new().create(true).append(true).open(path)?;
    rustix::stdio::dup2_stdout(&file)?;
    rustix::stdio::dup2_stderr(&file)?;
    Ok(())
}

fn describe(error: &dyn std::error::Error) -> String {
    let mut text = error.to_string();
    let mut source = error.source();
    while let Some(cause) = source {
        text.push_str(": ");
        text.push_str(&cause.to_string());
        source = cause.source();
    }
    text
}

#[cfg(test)]
mod tests {
    use std::ffi::OsString;
    use std::fs;
    use std::io::Write as _;
    use std::os::unix::fs::symlink;
    use std::path::{Path, PathBuf};

    use super::{
        append_output_to, client_command, config_directory, data_directory, log_file_path,
        parse_port, parse_switch,
    };

    #[test]
    fn the_log_file_is_absolute_or_under_the_home_folder() {
        let home = Some(Path::new("/Users/me"));
        let path = |value: &str| log_file_path(value.as_ref(), home);
        let accepted = [
            (
                "~/Library/Logs/Concierge/daemon.log",
                "/Users/me/Library/Logs/Concierge/daemon.log",
            ),
            ("/var/log/concierge.log", "/var/log/concierge.log"),
        ];
        for (given, expected) in accepted {
            assert_eq!(path(given), Some(PathBuf::from(expected)), "{given:?}");
        }
        for refused in ["", "~", "~/", "daemon.log", "~other/daemon.log"] {
            assert_eq!(path(refused), None, "{refused:?}");
        }
        assert_eq!(log_file_path("~/daemon.log".as_ref(), None), None);
    }

    #[test]
    fn the_log_files_folder_is_made_when_it_is_missing() {
        let directory = tempfile::tempdir().unwrap();
        let log = directory.path().join("Logs/Concierge/daemon.log");

        // Only in a child, since it takes the process's standard error.
        let status = std::process::Command::new(std::env::current_exe().unwrap())
            .args([
                "--exact",
                "tests::the_log_file_child_writes_through_its_redirected_stderr",
            ])
            .env("CONCIERGE_TEST_LOG_FILE", &log)
            .status()
            .unwrap();

        assert!(status.success());
        let written = fs::read_to_string(&log).unwrap();
        assert!(written.contains("to the log file"), "{written:?}");
    }

    /// Run by the test above, in a process of its own.
    #[test]
    fn the_log_file_child_writes_through_its_redirected_stderr() {
        let Some(log) = std::env::var_os("CONCIERGE_TEST_LOG_FILE") else {
            return;
        };
        append_output_to(Path::new(&log)).unwrap();
        // Straight to the descriptor: the test harness captures `eprintln!`.
        std::io::stderr().write_all(b"to the log file\n").unwrap();
    }

    #[test]
    fn the_terminal_client_goes_by_its_name_only_when_the_path_finds_the_same_file() {
        let directory = tempfile::tempdir().unwrap();
        let make = |name: &str| {
            let bin = directory.path().join(name);
            fs::create_dir(&bin).unwrap();
            bin
        };
        let package = make("package");
        let own = package.join("concierge");
        fs::write(&own, "").unwrap();
        let profile = make("profile");
        symlink(&own, profile.join("concierge")).unwrap();
        let other = make("other");
        fs::write(other.join("concierge"), "").unwrap();
        let empty = make("empty");
        let path = |directories: &[&Path]| std::env::join_paths(directories).unwrap();
        let command = |path: Option<OsString>| client_command(own.clone(), path.as_deref());

        assert_eq!(
            command(Some(path(&[&empty, &profile]))),
            PathBuf::from("concierge")
        );
        assert_eq!(command(Some(path(&[&other, &profile]))), own);
        assert_eq!(command(Some(path(&[&empty]))), own);
        assert_eq!(command(None), own);
    }

    #[test]
    fn history_lives_under_the_users_data_directory() {
        let data = data_directory(Path::new("/home/user"));

        assert!(data.is_absolute());
        if cfg!(target_os = "macos") {
            assert_eq!(
                data,
                Path::new("/home/user/Library/Application Support/Concierge")
            );
            assert_eq!(config_directory(Path::new("/home/user")), data);
        } else {
            assert!(data.ends_with("concierge"));
        }
    }

    #[test]
    fn the_warm_spare_switch_reads_the_usual_words() {
        for on in ["1", "on", "TRUE", " yes\n"] {
            assert_eq!(parse_switch(on), Some(true), "{on:?}");
        }
        for off in ["0", "off", "False", "no"] {
            assert_eq!(parse_switch(off), Some(false), "{off:?}");
        }
        for other in ["", "maybe", "2"] {
            assert_eq!(parse_switch(other), None, "{other:?}");
        }
    }

    #[test]
    fn the_webhook_port_must_be_a_real_port() {
        assert_eq!(parse_port("48000"), Some(48000));
        assert_eq!(parse_port(" 48000\n"), Some(48000));
        for value in ["", "0", "http", "70000", "-1"] {
            assert_eq!(parse_port(value), None, "{value:?}");
        }
    }
}
