//! Builder A: `ensemblr infisical`: the Machine Identities on this Machine
//! and the projects they reach. A client secret is read from stdin, never
//! from the command line, where `ps` would show it.

use std::fmt::Write as _;

use clap::Subcommand;
use ensemblr_client::Client;
use ensemblr_client::integrations::{InfisicalAccountInfo, InfisicalProblem, SecretValue};
use ensemblr_core::integrations::InfisicalAccountId;

use super::secrets::read_secret;
use crate::{CliError, json, out};

/// `ensemblr infisical`'s commands.
#[derive(Debug, Subcommand)]
pub(crate) enum InfisicalCommand {
    /// The Machine Identities on this Machine.
    #[command(visible_alias = "ls")]
    List {
        /// Print JSON.
        #[arg(long)]
        json: bool,
    },
    /// Add a Machine Identity: it logs in first, and its client secret,
    /// read from stdin, is kept in the keyring only once that worked.
    Add {
        /// The instance: `us`, `eu`, or its address (`https://…`).
        instance: String,
        /// The Machine Identity's client id.
        client_id: String,
        /// What to call it; the instance's host by default.
        #[arg(long)]
        label: Option<String>,
    },
    /// Log a Machine Identity in again, and say how it went.
    Check {
        /// Its label, its id, or the start of its id.
        account: String,
    },
    /// Forget a Machine Identity, its client secret and its kept values.
    #[command(visible_alias = "rm")]
    Remove {
        /// Its label, its id, or the start of its id.
        account: String,
    },
    /// The projects every Machine Identity reaches, with their
    /// environments.
    Projects {
        /// Print JSON.
        #[arg(long)]
        json: bool,
    },
}

/// Runs `command`.
pub(super) async fn run(client: &Client, command: InfisicalCommand) -> Result<(), CliError> {
    match command {
        InfisicalCommand::List { json } => list(client, json).await,
        InfisicalCommand::Add {
            instance,
            client_id,
            label,
        } => add(client, instance, client_id, label).await,
        InfisicalCommand::Check { account } => check(client, &account).await,
        InfisicalCommand::Remove { account } => remove(client, &account).await,
        InfisicalCommand::Projects { json } => projects(client, json).await,
    }
}

async fn list(client: &Client, json_output: bool) -> Result<(), CliError> {
    let accounts = client.infisical_accounts().await?;
    if json_output {
        out(&json::pretty(&accounts)?)
    } else {
        out(&table(&accounts))
    }
}

async fn add(
    client: &Client,
    instance: String,
    client_id: String,
    label: Option<String>,
) -> Result<(), CliError> {
    let site = match instance.as_str() {
        "us" => US_CLOUD.to_owned(),
        "eu" => EU_CLOUD.to_owned(),
        _ => instance,
    };
    let secret = read_secret("the client secret")?;
    let info = client
        .add_infisical_account(label, site, client_id, SecretValue::new(secret))
        .await?;
    out(&table(&info.infisical))
}

async fn check(client: &Client, account: &str) -> Result<(), CliError> {
    let id = resolve(client, account).await?;
    let info = client.check_infisical_account(id).await?;
    let checked: Vec<InfisicalAccountInfo> = info
        .infisical
        .into_iter()
        .filter(|row| row.id == id)
        .collect();
    out(&table(&checked))
}

async fn remove(client: &Client, account: &str) -> Result<(), CliError> {
    let id = resolve(client, account).await?;
    client.remove_infisical_account(id).await?;
    eprintln!("Removed the Machine Identity, its client secret and its kept values.");
    Ok(())
}

async fn projects(client: &Client, json_output: bool) -> Result<(), CliError> {
    let (projects, narrowed) = client.infisical_projects().await?;
    for left in &narrowed {
        eprintln!(
            "{} couldn't list its projects: {}",
            left.label,
            word(left.problem)
        );
    }
    if json_output {
        return out(&json::pretty(&projects)?);
    }
    let mut text = String::new();
    for project in &projects {
        let environments: Vec<&str> = project
            .environments
            .iter()
            .map(|environment| environment.slug.as_str())
            .collect();
        let _ = writeln!(
            text,
            "{}  {}  [{}]  {}",
            project.id,
            project.name,
            environments.join(", "),
            short(project.account)
        );
    }
    if projects.is_empty() {
        text.push_str("No projects.\n");
    }
    out(&text)
}

/// Infisical's US cloud, as the app offers it.
const US_CLOUD: &str = "https://app.infisical.com";
/// Infisical's EU cloud.
const EU_CLOUD: &str = "https://eu.infisical.com";

/// The Machine Identity `typed` names: its label, its id, or the start of
/// its id.
async fn resolve(client: &Client, typed: &str) -> Result<InfisicalAccountId, CliError> {
    let accounts = client.infisical_accounts().await?;
    let typed = typed.trim();
    let by_label: Vec<&InfisicalAccountInfo> = accounts
        .iter()
        .filter(|account| account.label.eq_ignore_ascii_case(typed))
        .collect();
    let found: Vec<&InfisicalAccountInfo> = if by_label.is_empty() {
        accounts
            .iter()
            .filter(|account| !typed.is_empty() && account.id.to_string().starts_with(typed))
            .collect()
    } else {
        by_label
    };
    match found.as_slice() {
        [one] => Ok(one.id),
        [] => Err(CliError::Usage(format!(
            "no Machine Identity is called {typed}; see `ensemblr infisical list`"
        ))),
        _ => Err(CliError::Usage(format!(
            "more than one Machine Identity matches {typed}; name it by id"
        ))),
    }
}

fn short(id: InfisicalAccountId) -> String {
    id.to_string().chars().take(8).collect()
}

const fn word(problem: InfisicalProblem) -> &'static str {
    match problem {
        InfisicalProblem::AuthFailed => "Infisical refused it",
        InfisicalProblem::Unreachable => "Infisical couldn't be reached",
        InfisicalProblem::KeyringUnavailable => "the keyring couldn't give its client secret",
        InfisicalProblem::SecretMissing => "its client secret isn't in the keyring; add it again",
    }
}

/// One line per Machine Identity.
fn table(accounts: &[InfisicalAccountInfo]) -> String {
    if accounts.is_empty() {
        return "No Machine Identities.\n".to_owned();
    }
    accounts.iter().fold(String::new(), |mut text, account| {
        let state = account.problem.map_or("ok", word);
        let _ = writeln!(
            text,
            "{}  {}  {}  {}  {}",
            short(account.id),
            account.label,
            account.site_url,
            account.client_id,
            state
        );
        text
    })
}
