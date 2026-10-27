//! `ensemblr config get|set|path` (phase 15, Builder A): `config.json` as
//! the daemon reads it, each value with where it comes from, and changes
//! through the daemon's one writer. Codes print as their English
//! fallbacks (ADR 0115).

use std::fmt::Write as _;

use clap::Subcommand;
use ensemblr_client::Client;
use ensemblr_client::settings::ConfigSnapshot;
use ensemblr_core::config::patch::ConfigChange;
use ensemblr_core::config::resolve::{Resolved, Source};
use ensemblr_core::config::spec::SettingId;
use serde_json::Value;

use crate::{CliError, json, out};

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
pub(crate) async fn config(client: &Client, command: ConfigCommand) -> Result<(), CliError> {
    match command {
        ConfigCommand::Get { key, json } => {
            let snapshot = snapshot(client).await?;
            match key {
                Some(key) => {
                    let resolved = find(&snapshot, &key)?;
                    out(&if json {
                        json::pretty(resolved)?
                    } else {
                        format!("{}\n", resolved.value)
                    })
                }
                None if json => out(&json::pretty(&snapshot.values)?),
                None => out(&listing(&snapshot)),
            }
        }
        ConfigCommand::Set { key, value } => {
            let id = setting(&key)?;
            let value = value.map(|text| parse(&text));
            client
                .patch_config(vec![ConfigChange {
                    id,
                    value: value.clone(),
                }])
                .await?;
            out(&value.map_or_else(
                || format!("{key} removed\n"),
                |value| format!("{key} = {value}\n"),
            ))
        }
        ConfigCommand::Path => out(&format!("{}\n", snapshot(client).await?.path.display())),
    }
}

/// `config.json` as the daemon has it now.
async fn snapshot(client: &Client) -> Result<Box<ConfigSnapshot>, CliError> {
    let subscription = client.subscribe_config().await?;
    Ok(subscription.current().clone())
}

fn setting(key: &str) -> Result<SettingId, CliError> {
    SettingId::from_key(key).ok_or_else(|| CliError::Usage(format!("no setting is called {key}")))
}

fn find<'a>(snapshot: &'a ConfigSnapshot, key: &str) -> Result<&'a Resolved, CliError> {
    let id = setting(key)?;
    snapshot
        .values
        .iter()
        .find(|resolved| resolved.id == id)
        .ok_or_else(|| CliError::Usage(format!("no setting is called {key}")))
}

/// `text` as JSON, or as a string when it isn't JSON: `dark` is `"dark"`.
fn parse(text: &str) -> Value {
    serde_json::from_str(text).unwrap_or_else(|_| Value::String(text.to_owned()))
}

/// Every setting as `key = value`, its source after it unless built in,
/// then the file's problems.
fn listing(snapshot: &ConfigSnapshot) -> String {
    let mut text = String::new();
    for resolved in &snapshot.values {
        let source = match (resolved.source, resolved.locked) {
            (_, true) => "  (locked)",
            (Source::Config, _) => "  (config.json)",
            (Source::LegacyUi, _) => "  (ui.theme)",
            (Source::Managed | Source::BuiltIn, _) => "",
        };
        let _ = writeln!(text, "{} = {}{source}", resolved.id.key(), resolved.value);
    }
    for problem in &snapshot.diagnostics {
        let _ = writeln!(text, "warning: {}", problem.diagnostic);
    }
    text
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::parse;

    #[test]
    fn a_value_is_json_or_a_bare_string() {
        assert_eq!(parse("dark"), json!("dark"));
        assert_eq!(parse("12"), json!(12));
        assert_eq!(parse("false"), json!(false));
        assert_eq!(parse(r#"["a", "b"]"#), json!(["a", "b"]));
        assert_eq!(parse("mod+enter"), json!("mod+enter"));
    }
}
