//! `ensemblr config get|set|path` (phase 15, Builder A).

use clap::Subcommand;
use ensemblr_client::Client;

use crate::CliError;

/// What to do with `config.json`.
#[derive(Debug, Subcommand)]
pub(crate) enum ConfigCommand {
    /// Every setting's value and source, or one setting's.
    Get {
        /// Its dotted key: `app.general.sendShortcut`.
        key: Option<String>,
        /// Print it as JSON.
        #[arg(long)]
        json: bool,
    },
    /// Change a setting, or with no value remove it so its default fills
    /// in.
    Set {
        /// Its dotted key.
        key: String,
        /// Its new value, as JSON; a bare word is a string.
        value: Option<String>,
    },
    /// Where `config.json` is.
    Path,
}

/// Runs `command`.
#[expect(
    clippy::unimplemented,
    reason = "phase 15 step 0: Builder A writes the commands"
)]
pub(crate) async fn config(client: &Client, command: ConfigCommand) -> Result<(), CliError> {
    let _ = (client, command);
    unimplemented!("phase 15, Builder A")
}
