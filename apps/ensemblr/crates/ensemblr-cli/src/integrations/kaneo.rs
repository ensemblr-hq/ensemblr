//! Kaneo accounts, with API keys read only through guarded standard input.
use clap::Subcommand;
use ensemblr_client::integrations::{KaneoAccountState, SecretValue};
use ensemblr_core::integrations::KaneoAccountId;

use crate::render::visible;
use crate::{CliError, Target, json, out};

/// Commands for one user of a Kaneo instance.
#[derive(Debug, Subcommand)]
pub(crate) enum KaneoCommand {
    /// Connect with an API key from standard input or a hidden terminal prompt.
    Connect {
        /// The address opened in the browser.
        #[arg(long, default_value = "https://cloud.kaneo.app")]
        address: String,
        /// The API address, when served apart from the browser address.
        #[arg(long)]
        api_address: Option<String>,
    },
    /// List this Machine's Kaneo accounts.
    #[command(alias = "list")]
    Accounts {
        /// Print JSON.
        #[arg(long)]
        json: bool,
    },
    /// Disconnect the account with this id, shown by `kaneo accounts`.
    Disconnect { account: KaneoAccountId },
}

/// Executes `command` at `target`, printing account summaries without credentials.
/// # Errors
/// Returns input, daemon or output failures.
pub(super) async fn run(target: &Target, command: KaneoCommand) -> Result<(), CliError> {
    match command {
        KaneoCommand::Connect {
            address,
            api_address,
        } => {
            let key = super::secrets::read_secret("the Kaneo API key")?;
            if key.trim().is_empty() {
                return Err(CliError::Usage("a Kaneo API key is required".into()));
            }
            let account = target
                .connect()
                .await?
                .kaneo_connect(address, api_address, SecretValue::new(key))
                .await?;
            eprintln!(
                "Connected {} as {}.",
                visible(&account.address),
                visible(&account.user.name)
            );
            Ok(())
        }
        KaneoCommand::Accounts { json } => accounts(target, json).await,
        KaneoCommand::Disconnect { account } => {
            target.connect().await?.kaneo_sign_out(account).await?;
            eprintln!("Disconnected {account}.");
            Ok(())
        }
    }
}

/// Prints the Kaneo accounts at `target` as JSON when `as_json`, otherwise as rows.
/// # Errors
/// Returns connection, daemon, serialization or output failures.
async fn accounts(target: &Target, as_json: bool) -> Result<(), CliError> {
    let accounts = target.connect().await?.integrations_overview().await?.kaneo;
    if as_json {
        return out(&json::pretty(&accounts)?);
    }
    if accounts.is_empty() {
        return out("No Kaneo account is connected. Run `ensemblr kaneo connect`.\n");
    }
    for account in accounts {
        let state = match account.state {
            KaneoAccountState::Connected => "connected",
            KaneoAccountState::ReconnectRequired => "connect again",
            KaneoAccountState::Unreachable => "unreachable",
            KaneoAccountState::SpecRefused { .. } => "unsupported instance",
        };
        out(&format!(
            "{}  {}  {}  {state}\n",
            account.id,
            visible(&account.address),
            visible(&account.user.name)
        ))?;
    }
    Ok(())
}
