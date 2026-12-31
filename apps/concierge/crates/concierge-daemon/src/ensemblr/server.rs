//! The `ensemblr` MCP server a Task's Harness gets with the Ensemblr
//! Connector on (ADR 0124): Ensemblr's `/mcp` with the Task's own token.
//! The token never goes on a command line. Claude Code and Codex read it
//! from [`TOKEN_VARIABLE`], which the configuration only names; Pi takes
//! the configuration itself from its environment (ADR 0089), and Muse Code
//! is told its servers over its stdin.

use std::ffi::OsString;

use concierge_core::{ENSEMBLR_CONNECTOR, Harness};
use serde_json::json;

/// The variable that holds a Task's token for Ensemblr's server.
pub(super) const TOKEN_VARIABLE: &str = "CONCIERGE_ENSEMBLR_TOKEN";

/// How long one call to Ensemblr's tools may take: a day, since
/// `wait_for_agents` waits for agents at work.
const CALL_TIMEOUT_SECONDS: u64 = 86_400;

/// What a Harness starts with to reach the server at `mcp_url` with
/// `token`: the `--mcp-config` entry, and the variables the process gets.
pub(super) fn entry(
    harness: Harness,
    mcp_url: &str,
    token: &str,
) -> (String, Vec<(OsString, Option<OsString>)>) {
    let server = match harness {
        Harness::Muse => json!({
            "type": "http",
            "url": mcp_url,
            "headers": {"Authorization": format!("Bearer {token}")},
            "timeout": CALL_TIMEOUT_SECONDS * 1_000,
        }),
        Harness::ClaudeCode => json!({
            "type": "http",
            "url": mcp_url,
            "headers": {"Authorization": format!("Bearer ${{{TOKEN_VARIABLE}}}")},
            "timeout": CALL_TIMEOUT_SECONDS * 1_000,
        }),
        Harness::Codex => json!({
            "type": "http",
            "url": mcp_url,
            "bearer_token_env_var": TOKEN_VARIABLE,
            "tool_timeout_sec": CALL_TIMEOUT_SECONDS,
        }),
        Harness::Pi => json!({
            "type": "http",
            "url": mcp_url,
            "headers": {"Authorization": format!("Bearer {token}")},
        }),
    };
    let config = json!({"mcpServers": {ENSEMBLR_CONNECTOR: server}}).to_string();
    let environment = match harness {
        Harness::ClaudeCode | Harness::Codex => {
            vec![(TOKEN_VARIABLE.into(), Some(token.into()))]
        }
        Harness::Pi | Harness::Muse => Vec::new(),
    };
    (config, environment)
}

#[cfg(test)]
mod tests {
    use std::ffi::OsString;

    use concierge_core::Harness;
    use ensemblr_harness::SpawnSettings;
    use serde_json::{Value, json};

    use super::{TOKEN_VARIABLE, entry};
    use crate::connectors::Launched;
    use crate::task::launch::Launch;

    const URL: &str = "http://127.0.0.1:43127/mcp";
    const TOKEN: &str = "0123456789abcdef0123456789abcdef";

    fn server(config: &str) -> Value {
        serde_json::from_str::<Value>(config).unwrap()["mcpServers"]["ensemblr"].clone()
    }

    #[test]
    fn claude_code_and_codex_name_the_variable_and_get_the_token_in_it() {
        for harness in [Harness::ClaudeCode, Harness::Codex] {
            let (config, environment) = entry(harness, URL, TOKEN);
            assert!(!config.contains(TOKEN), "{config}");
            assert_eq!(
                environment,
                [(OsString::from(TOKEN_VARIABLE), Some(OsString::from(TOKEN)))]
            );
            assert_eq!(server(&config)["url"], URL);
        }
        let (claude, _) = entry(Harness::ClaudeCode, URL, TOKEN);
        assert_eq!(
            server(&claude)["headers"],
            json!({"Authorization": "Bearer ${CONCIERGE_ENSEMBLR_TOKEN}"})
        );
        let (codex, _) = entry(Harness::Codex, URL, TOKEN);
        assert_eq!(server(&codex)["bearer_token_env_var"], TOKEN_VARIABLE);
    }

    #[test]
    fn pi_gets_the_token_in_the_configuration_its_driver_keeps_off_the_command_line() {
        let (config, environment) = entry(Harness::Pi, URL, TOKEN);
        assert_eq!(
            server(&config)["headers"],
            json!({"Authorization": format!("Bearer {TOKEN}")})
        );
        assert_eq!(environment, Vec::new());
    }

    #[test]
    fn muse_code_gets_the_token_in_the_configuration_it_is_told_over_stdin() {
        let (config, environment) = entry(Harness::Muse, URL, TOKEN);
        assert_eq!(
            server(&config)["headers"],
            json!({"Authorization": format!("Bearer {TOKEN}")})
        );
        assert_eq!(environment, Vec::new());
    }

    #[test]
    fn every_harness_token_stays_out_of_enclosing_debug_output() {
        for harness in Harness::ALL {
            let (config, environment) = entry(harness, URL, TOKEN);
            let mut settings = SpawnSettings::new("/home/user/work");
            settings.mcp_configs.push(config);
            settings.environment.extend(environment);

            let launch = Launch {
                shared_memory: None,
                settings,
                sandbox: None,
                computer_use: None,
                notices: Vec::new(),
                connectors: Launched::default(),
                ensemblr: None,
                folders: Vec::new(),
            };
            let debug = format!("{launch:?}");

            assert!(!debug.contains(TOKEN), "{harness}: {debug}");
            assert_eq!(launch.settings.mcp_configs.len(), 1);
            assert!(debug.contains("mcp_configs: 1"), "{harness}: {debug}");
            if matches!(harness, Harness::Pi | Harness::Muse) {
                assert!(debug.contains("environment: []"), "{debug}");
            } else {
                assert!(debug.contains(TOKEN_VARIABLE), "{harness}: {debug}");
            }
        }
    }
}
