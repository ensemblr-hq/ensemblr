//! `concierge-server`: the Sync server (ADR 0065) and the commands that
//! manage it on its host.
//!
//! `concierge-server serve` runs the server until SIGTERM or SIGINT. The
//! other commands open its database directly, so they work while it runs:
//! `accounts list`, `accounts remove ADDRESS`, `machines list [--account
//! ADDRESS]`, `machines remove MACHINE_ID`, `published list` and
//! `unpublish ID`.
//!
//! The config file is the one `--config` names, else the one in
//! `CONCIERGE_SERVER_CONFIG`, else `/etc/concierge-server/config.toml`.
//! `config.example.toml`, beside this crate's `Cargo.toml`, documents it.
//! `CONCIERGE_SERVER_SMTP_PASSWORD` holds the SMTP password, over the
//! config's `password_file`.
//!
//! It logs to stderr. `CONCIERGE_SERVER_LOG` picks what gets logged, in
//! `tracing`'s target syntax: `info` (the default), `debug`, or
//! `info,ensemblr_server=debug`.

use std::env;
use std::io;
use std::path::PathBuf;
use std::process::ExitCode;

use chrono::DateTime;
use clap::{Parser, Subcommand};
use ensemblr_base::{EmailAddress, MachineId};
use ensemblr_server::{
    Admin, Config, DEFAULT_CONFIG_PATH, SignedOutMachine, mailer_from_config, start,
};
use tokio::signal::unix::{SignalKind, signal};
use tracing::level_filters::LevelFilter;
use tracing_subscriber::filter::Targets;
use tracing_subscriber::layer::SubscriberExt as _;
use tracing_subscriber::util::SubscriberInitExt as _;
use tracing_subscriber::{Layer as _, fmt};

/// The variable that names the config file when `--config` doesn't.
const CONFIG_VARIABLE: &str = "CONCIERGE_SERVER_CONFIG";
/// The variable that picks what gets logged.
const LOG_VARIABLE: &str = "CONCIERGE_SERVER_LOG";

/// The Sync server Concierge's and Ensemblr's Machines sign in to.
#[derive(Debug, Parser)]
#[command(name = "concierge-server", version)]
struct Cli {
    /// The config file [default: `$CONCIERGE_SERVER_CONFIG`, else
    /// `/etc/concierge-server/config.toml`]
    #[arg(long, value_name = "PATH", global = true)]
    config: Option<PathBuf>,
    #[command(subcommand)]
    command: Command,
}

#[derive(Debug, Subcommand)]
enum Command {
    /// Runs the server until SIGTERM or SIGINT.
    Serve,
    /// Lists and removes Accounts.
    #[command(subcommand)]
    Accounts(AccountsCommand),
    /// Lists and signs out Machines.
    #[command(subcommand)]
    Machines(MachinesCommand),
    /// Lists Published copies.
    #[command(subcommand)]
    Published(PublishedCommand),
    /// Removes a Published copy and the files nothing else names.
    Unpublish {
        /// The Published copy's id.
        id: String,
    },
}

#[derive(Debug, Subcommand)]
enum AccountsCommand {
    /// Lists every Account.
    List,
    /// Deletes an Account with its Machines, events, blobs and Published
    /// copies, and removes the Tasks it started from the Accounts that share them.
    Remove {
        /// The Account's email address.
        address: String,
    },
}

#[derive(Debug, Subcommand)]
enum PublishedCommand {
    /// Lists every Published copy by id, Account and when it was published.
    List,
}

#[derive(Debug, Subcommand)]
enum MachinesCommand {
    /// Lists the signed-in Machines.
    List {
        /// Only the Machines of the Account with this email address.
        #[arg(long, value_name = "ADDRESS")]
        account: Option<String>,
    },
    /// Signs a Machine out. The last Machine of an Account takes the Account
    /// and everything it started with it.
    Remove {
        /// The Machine's id, as `machines list` shows it.
        machine_id: String,
    },
}

fn main() -> ExitCode {
    let cli = Cli::parse();
    init_logging();
    match run(cli) {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("concierge-server: {message}");
            ExitCode::FAILURE
        }
    }
}

fn run(cli: Cli) -> Result<(), String> {
    let path = cli
        .config
        .or_else(|| env::var_os(CONFIG_VARIABLE).map(PathBuf::from))
        .unwrap_or_else(|| PathBuf::from(DEFAULT_CONFIG_PATH));
    let config = Config::load(&path).map_err(|error| error.to_string())?;
    match cli.command {
        Command::Serve => serve(config),
        Command::Accounts(command) => accounts(&open(&config)?, command),
        Command::Machines(command) => machines(&open(&config)?, command),
        Command::Published(PublishedCommand::List) => published(&open(&config)?),
        Command::Unpublish { id } => {
            if open(&config)?
                .unpublish(&id)
                .map_err(|error| error.to_string())?
            {
                println!("Unpublished {id}.");
                Ok(())
            } else {
                Err(format!("no Published copy has the id {id}"))
            }
        }
    }
}

fn open(config: &Config) -> Result<Admin, String> {
    Admin::open(&config.database).map_err(|error| error.to_string())
}

/// Runs the server until a signal stops it.
fn serve(config: Config) -> Result<(), String> {
    let runtime = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()
        .map_err(|error| format!("couldn't start the runtime: {error}"))?;
    runtime.block_on(async {
        let mut terminate = signal(SignalKind::terminate()).map_err(signals_failed)?;
        let mut interrupt = signal(SignalKind::interrupt()).map_err(signals_failed)?;
        let mailer = mailer_from_config(&config.mail).map_err(|error| error.to_string())?;
        if config.address.is_none() {
            tracing::warn!("the config has no address, so the emails with codes can't say which server sent them");
        }
        if !config.listen.ip().is_loopback() {
            tracing::warn!(listen = %config.listen, "listening beyond loopback: make sure only the reverse proxy reaches this port");
        }
        let server = start(config, mailer)
            .await
            .map_err(|error| error.to_string())?;
        tokio::select! {
            _ = terminate.recv() => tracing::info!("stopping on SIGTERM"),
            _ = interrupt.recv() => tracing::info!("stopping on SIGINT"),
        }
        server.shutdown().await.map_err(|error| error.to_string())?;
        tracing::info!("stopped");
        Ok(())
    })
}

#[expect(clippy::needless_pass_by_value, reason = "it is `map_err`'s callback")]
fn signals_failed(error: io::Error) -> String {
    format!("couldn't listen for signals: {error}")
}

fn accounts(admin: &Admin, command: AccountsCommand) -> Result<(), String> {
    match command {
        AccountsCommand::List => {
            let accounts = admin.accounts().map_err(|error| error.to_string())?;
            if accounts.is_empty() {
                println!("No Accounts.");
                return Ok(());
            }
            let rows = accounts
                .into_iter()
                .map(|summary| {
                    vec![
                        summary.account.email.to_string(),
                        summary.account.id.to_string(),
                        summary.machines.to_string(),
                        time(summary.created),
                    ]
                })
                .collect();
            print_table(&["ADDRESS", "ACCOUNT", "MACHINES", "CREATED"], rows);
            Ok(())
        }
        AccountsCommand::Remove { address } => {
            let email = address_of(&address)?;
            match admin
                .remove_account(&email)
                .map_err(|error| error.to_string())?
            {
                Some(removed) => {
                    println!(
                        "Removed the Account {email}, {} and {}.",
                        count(removed.machines, "Machine", "Machines"),
                        count(
                            removed.published_copies,
                            "Published copy",
                            "Published copies"
                        ),
                    );
                    Ok(())
                }
                None => Err(format!("no Account has the address {email}")),
            }
        }
    }
}

fn published(admin: &Admin) -> Result<(), String> {
    let copies = admin.copies().map_err(|error| error.to_string())?;
    if copies.is_empty() {
        println!("No Published copies.");
        return Ok(());
    }
    let rows = copies
        .into_iter()
        .map(|copy| vec![copy.id, copy.email, time(copy.published)])
        .collect();
    print_table(&["COPY", "ACCOUNT", "PUBLISHED"], rows);
    Ok(())
}

fn machines(admin: &Admin, command: MachinesCommand) -> Result<(), String> {
    match command {
        MachinesCommand::List { account } => {
            let email = account.as_deref().map(address_of).transpose()?;
            let machines = admin
                .machines(email.as_ref())
                .map_err(|error| error.to_string())?;
            if machines.is_empty() {
                println!("No Machines are signed in.");
                return Ok(());
            }
            let rows = machines
                .into_iter()
                .map(|summary| {
                    vec![
                        summary.machine.id.to_string(),
                        summary.machine.name,
                        summary.machine.app.to_string(),
                        summary.account.to_string(),
                        time(summary.machine.signed_in),
                        time(summary.machine.last_seen),
                    ]
                })
                .collect();
            print_table(
                &[
                    "MACHINE",
                    "NAME",
                    "APP",
                    "ACCOUNT",
                    "SIGNED IN",
                    "LAST SEEN",
                ],
                rows,
            );
            Ok(())
        }
        MachinesCommand::Remove { machine_id } => {
            let machine: MachineId = machine_id
                .trim()
                .parse()
                .map_err(|_| format!("\"{machine_id}\" isn't a Machine id"))?;
            match admin
                .remove_machine(machine)
                .map_err(|error| error.to_string())?
            {
                Some(SignedOutMachine {
                    deleted_account: Some(email),
                }) => println!(
                    "Signed out the last Machine of {email}; the Account and everything it started is deleted."
                ),
                Some(_) => println!("Signed out the Machine {machine}."),
                None => return Err(format!("no Machine with the id {machine} is signed in")),
            }
            Ok(())
        }
    }
}

fn address_of(text: &str) -> Result<EmailAddress, String> {
    EmailAddress::parse(text).map_err(|error| error.to_string())
}

/// `n` and the noun, as "1 Machine" or "2 Machines".
fn count(n: u64, one: &str, many: &str) -> String {
    format!("{n} {}", if n == 1 { one } else { many })
}

/// A time from the database, in UTC to the minute.
fn time(millis: i64) -> String {
    DateTime::from_timestamp_millis(millis).map_or_else(
        || millis.to_string(),
        |time| time.format("%Y-%m-%d %H:%M UTC").to_string(),
    )
}

/// Prints `rows` under `headers`, each column as wide as its widest cell.
fn print_table(headers: &[&str], rows: Vec<Vec<String>>) {
    let mut widths: Vec<usize> = headers
        .iter()
        .map(|header| header.chars().count())
        .collect();
    for row in &rows {
        for (width, cell) in widths.iter_mut().zip(row) {
            *width = (*width).max(cell.chars().count());
        }
    }
    let line = |cells: Vec<String>| {
        let padded: Vec<String> = cells
            .into_iter()
            .zip(&widths)
            .map(|(cell, width)| format!("{cell:<width$}"))
            .collect();
        println!("{}", padded.join("  ").trim_end());
    };
    line(headers.iter().map(|header| (*header).to_owned()).collect());
    for row in rows {
        line(row);
    }
}

/// Logs to stderr, filtered by `CONCIERGE_SERVER_LOG`.
fn init_logging() {
    let filter = env::var(LOG_VARIABLE)
        .ok()
        .and_then(|targets| targets.parse::<Targets>().ok())
        .unwrap_or_else(|| Targets::new().with_default(LevelFilter::INFO));
    tracing_subscriber::registry()
        .with(fmt::layer().with_writer(io::stderr).with_filter(filter))
        .init();
}
