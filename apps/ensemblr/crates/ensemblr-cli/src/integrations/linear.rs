//! Builder B: `ensemblr linear connect|accounts|disconnect`. Connecting
//! prints the page to open (the daemon never starts a browser) and waits
//! for it, at most five minutes.

use std::fmt::Write as _;

use clap::Subcommand;
use ensemblr_client::Client;
use ensemblr_client::integrations::{LinearAccountInfo, LinearAccountState};

use crate::{CliError, json, out};

/// `ensemblr linear`'s commands.
#[derive(Debug, Subcommand)]
pub(crate) enum LinearCommand {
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

/// Runs `command`.
pub(super) async fn run(client: &Client, command: LinearCommand) -> Result<(), CliError> {
    match command {
        LinearCommand::Connect => {
            let started = client.linear_sign_in().await?;
            eprintln!("Open this page to connect Linear, then pick the organization:");
            out(&format!("{}\n", started.url))?;
            let account = client.await_linear_sign_in(started.attempt).await?;
            eprintln!(
                "Connected {} as {}.",
                account.organization_name, account.viewer_name
            );
            Ok(())
        }
        LinearCommand::Accounts { json } => {
            let accounts = client.integrations_overview().await?.linear;
            if json {
                out(&json::pretty(&accounts)?)
            } else {
                out(&table(&accounts))
            }
        }
        LinearCommand::Disconnect { account } => {
            let accounts = client.integrations_overview().await?.linear;
            let named = accounts.iter().find(|held| {
                held.id.to_string() == account
                    || held.organization_name.eq_ignore_ascii_case(&account)
                    || held.url_key.eq_ignore_ascii_case(&account)
            });
            let Some(named) = named else {
                return Err(CliError::Usage(format!(
                    "no Linear account `{account}` is connected; `ensemblr linear accounts` lists them"
                )));
            };
            client.linear_sign_out(named.id).await?;
            eprintln!("Disconnected {}.", named.organization_name);
            Ok(())
        }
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
            LinearAccountState::Connected => "connected",
            LinearAccountState::ReconnectRequired => "connect again",
        };
        let _ = writeln!(
            text,
            "{}  {} ({})  {}  {state}",
            account.id, account.organization_name, account.url_key, account.viewer_name
        );
    }
    text
}

#[cfg(test)]
mod tests {
    use ensemblr_client::integrations::{LinearAccountInfo, LinearAccountState};
    use ensemblr_core::integrations::{LinearAccountId, LinearOrganizationId};

    use super::table;

    #[test]
    fn the_table_names_each_organization_and_whether_it_works() {
        assert!(table(&[]).contains("ensemblr linear connect"));
        let account = LinearAccountInfo {
            id: LinearAccountId::from_uuid(uuid::Uuid::nil()),
            organization: LinearOrganizationId::new("org"),
            organization_name: "Acme".to_owned(),
            url_key: "acme".to_owned(),
            viewer_id: "ada".to_owned(),
            viewer_name: "Ada".to_owned(),
            state: LinearAccountState::ReconnectRequired,
        };
        let text = table(&[account]);
        assert!(text.contains("Acme (acme)  Ada  connect again"), "{text}");
    }
}
