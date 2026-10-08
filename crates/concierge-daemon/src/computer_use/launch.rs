//! What a Task's `claude` gets for Computer use: an inline `--mcp-config`
//! that starts `concierge-computer-use-mcp` with a token only this launch
//! holds (ADR 0022).

use std::fmt::{self, Write as _};
use std::sync::Arc;

use concierge_claude::SpawnSettings;
use concierge_computer_use::{SERVER_NAME, wire};
use concierge_core::{AccessLevel, Grant, Task, TaskId};
use serde_json::json;

use super::Broker;

/// How many random bytes a launch's token has.
const TOKEN_BYTES: usize = 32;

/// A launch's token, known to the broker while the `claude` it was given
/// to runs. Dropping it forgets the token.
pub(crate) struct Registration {
    broker: Arc<Broker>,
    token: String,
    task: TaskId,
}

impl fmt::Debug for Registration {
    // The token stays out of logs.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Registration")
            .field("task", &self.task)
            .finish_non_exhaustive()
    }
}

impl Drop for Registration {
    fn drop(&mut self) {
        self.broker.unregister(&self.token, self.task);
    }
}

/// What Computer use added to a launch.
#[derive(Debug)]
pub(crate) enum Attachment {
    /// The Task doesn't hold the Grant.
    None,
    /// The MCP server is attached under this registration.
    Attached(Registration),
    /// The Task holds the Grant but the server can't be attached; the
    /// Task's history should say this.
    Missing(String),
}

/// Attaches the Computer use MCP server to `settings` when `task` holds
/// the Grant, which only Full access permits.
///
/// # Errors
///
/// A message for the user when no token could be made.
pub(crate) fn attach(
    broker: &Arc<Broker>,
    task: &Task,
    settings: &mut SpawnSettings,
) -> Result<Attachment, String> {
    let access = task.access();
    if !access.grants().contains(Grant::ComputerUse) || access.level() != AccessLevel::FullAccess {
        return Ok(Attachment::None);
    }
    let Some(mcp) = broker.mcp() else {
        return Ok(Attachment::Missing(format!(
            "Computer use isn't installed: {} isn't next to the daemon's binary. Install it \
             alongside concierge-daemon, then restart the daemon.",
            concierge_computer_use::MCP_BINARY
        )));
    };
    let (Some(command), Some(socket)) = (mcp.to_str(), broker.socket().to_str()) else {
        return Ok(Attachment::Missing(
            "Computer use can't start: the path of its server or its socket isn't UTF-8."
                .to_owned(),
        ));
    };
    let token = new_token()?;
    settings
        .mcp_configs
        .push(config(command, socket, task.id(), &token));
    broker.register(token.clone(), task.id());
    Ok(Attachment::Attached(Registration {
        broker: Arc::clone(broker),
        token,
        task: task.id(),
    }))
}

/// The inline MCP configuration that starts `command` for `task`.
fn config(command: &str, socket: &str, task: TaskId, token: &str) -> String {
    json!({
        "mcpServers": {
            SERVER_NAME: {
                "type": "stdio",
                "command": command,
                "args": [],
                "env": {
                    wire::SOCKET_VARIABLE: socket,
                    wire::TASK_VARIABLE: task.to_string(),
                    wire::TOKEN_VARIABLE: token,
                },
            },
        },
    })
    .to_string()
}

/// A token of [`TOKEN_BYTES`] random bytes, in hex.
pub(super) fn new_token() -> Result<String, String> {
    let mut bytes = [0_u8; TOKEN_BYTES];
    getrandom::fill(&mut bytes)
        .map_err(|error| format!("Couldn't get random bytes for Computer use: {error}"))?;
    Ok(bytes
        .iter()
        .fold(String::with_capacity(TOKEN_BYTES * 2), |mut hex, byte| {
            // Writing to a String can't fail.
            let _infallible = write!(hex, "{byte:02x}");
            hex
        }))
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;
    use std::sync::Arc;

    use concierge_claude::SpawnSettings;
    use concierge_computer_use::FakeBackend;
    use concierge_core::{Access, AccessLevel, ApprovalMode, ClaudeSessionId, Grant, Task, TaskId};
    use serde_json::Value;
    use uuid::Uuid;

    use super::{Attachment, attach};
    use crate::computer_use::Broker;
    use crate::config::ComputerUseSetup;

    fn broker(mcp: Option<&str>) -> Arc<Broker> {
        let setup = ComputerUseSetup {
            backend: Arc::new(FakeBackend::new()),
            mcp: mcp.map(PathBuf::from),
            ..ComputerUseSetup::default()
        };
        Arc::new(Broker::new(
            setup,
            "/run/user/1000/concierge/computer-use.sock".into(),
        ))
    }

    fn task(level: AccessLevel, grants: &[Grant]) -> Task {
        let task = Task::new(
            TaskId::from_uuid(Uuid::from_u128(7)),
            ClaudeSessionId::from_uuid(Uuid::from_u128(8)),
            Access::new(level),
            ApprovalMode::Ask,
        );
        grants
            .iter()
            .fold(task, |task, grant| task.with_grant(*grant).unwrap())
    }

    #[test]
    fn a_task_with_computer_use_gets_the_server_with_a_token_the_broker_knows() {
        let broker = broker(Some("/usr/libexec/concierge-computer-use-mcp"));
        let task = task(AccessLevel::FullAccess, &[Grant::ComputerUse]);
        let mut settings = SpawnSettings::new("/home/ada");

        let Attachment::Attached(registration) = attach(&broker, &task, &mut settings).unwrap()
        else {
            panic!("expected the server to be attached");
        };

        assert_eq!(settings.mcp_configs.len(), 1);
        let config: Value = serde_json::from_str(&settings.mcp_configs[0]).unwrap();
        let server = &config["mcpServers"]["concierge-computer-use"];
        assert_eq!(server["command"], "/usr/libexec/concierge-computer-use-mcp");
        assert_eq!(server["type"], "stdio");
        let environment = &server["env"];
        assert_eq!(
            environment["CONCIERGE_CU_SOCKET"],
            "/run/user/1000/concierge/computer-use.sock"
        );
        assert_eq!(environment["CONCIERGE_CU_TASK"], task.id().to_string());
        let token = environment["CONCIERGE_CU_TOKEN"].as_str().unwrap();
        assert_eq!(token.len(), 64);
        let id = task.id().to_string();
        assert_eq!(broker.launch_of(&id, token), Some(task.id()));
        assert_eq!(broker.launch_of(&id, "0".repeat(64).as_str()), None);
        assert_eq!(broker.launch_of("someone-else", token), None);

        drop(registration);
        assert_eq!(broker.launch_of(&id, token), None);
    }

    #[test]
    fn a_task_without_the_grant_gets_no_server() {
        let broker = broker(Some("/usr/libexec/concierge-computer-use-mcp"));
        let mut settings = SpawnSettings::new("/home/ada");

        let attached = attach(&broker, &task(AccessLevel::FullAccess, &[]), &mut settings).unwrap();

        assert!(matches!(attached, Attachment::None));
        assert_eq!(settings.mcp_configs, Vec::<String>::new());
    }

    #[test]
    fn a_missing_server_attaches_nothing_and_says_computer_use_isnt_installed() {
        let broker = broker(None);
        let mut settings = SpawnSettings::new("/home/ada");

        let attached = attach(
            &broker,
            &task(AccessLevel::FullAccess, &[Grant::ComputerUse]),
            &mut settings,
        )
        .unwrap();

        let Attachment::Missing(notice) = attached else {
            panic!("expected a notice, got {attached:?}");
        };
        assert!(notice.contains("Computer use isn't installed"), "{notice}");
        assert_eq!(settings.mcp_configs, Vec::<String>::new());
    }

    #[test]
    fn every_launch_gets_its_own_token() {
        let broker = broker(Some("/usr/libexec/concierge-computer-use-mcp"));
        let task = task(AccessLevel::FullAccess, &[Grant::ComputerUse]);
        let mut first = SpawnSettings::new("/home/ada");
        let mut second = SpawnSettings::new("/home/ada");

        let _one = attach(&broker, &task, &mut first).unwrap();
        let _two = attach(&broker, &task, &mut second).unwrap();

        assert_ne!(first.mcp_configs, second.mcp_configs);
    }
}
