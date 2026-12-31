//! The launch arguments, environment, parameters and MCP servers.

use std::collections::HashMap;
use std::ffi::{OsStr, OsString};
use std::path::Path;

use ensemblr_base::SessionId;
use ensemblr_harness::{ContributorMode, SessionError, SpawnSettings, StartError, Wrapper};
use serde_json::{Value, json};
use tokio::process::Command;

use crate::muse::Muse;

use super::{
    contributor_mode, environment, fork_params, own_server_ready, resume_params, serve_arguments,
    session_config, start_params, variable as variable_of,
};

/// Settings for a session in `/work`.
///
/// Takes nothing and returns them.
fn settings() -> SpawnSettings {
    SpawnSettings::new("/work")
}

/// The variables `command` sets or removes, by name.
///
/// Takes the command and returns each name with its value, `None` when removed.
fn variables(command: &Command) -> HashMap<String, Option<String>> {
    command
        .as_std()
        .get_envs()
        .map(|(name, value)| {
            (
                name.to_string_lossy().into_owned(),
                value.map(|value| value.to_string_lossy().into_owned()),
            )
        })
        .collect()
}

/// The `-c name=value` override named `name`.
///
/// Takes the arguments and the name, and returns the value when present.
fn override_of<'a>(arguments: &'a [String], name: &str) -> Option<&'a str> {
    arguments
        .windows(2)
        .filter(|pair| pair[0] == "-c")
        .find_map(|pair| pair[1].strip_prefix(name)?.strip_prefix('='))
}

/// A caller's variable.
///
/// Takes a name and value and returns the entry `SpawnSettings` holds.
fn variable(name: &str, value: &str) -> (OsString, Option<OsString>) {
    (name.into(), Some(value.into()))
}

#[test]
fn the_process_hooks_every_tool_and_switches_the_repositorys_hooks_off() {
    let keys = vec!["/work/.muse/hooks.json:pre_tool_use:def-1".to_owned()];
    let arguments = serve_arguments(&settings(), "/bin/sh -c 'relay'", &keys);

    assert_eq!(
        arguments[..3],
        ["serve", "--trust-workspace", "--disable-sandbox"]
    );
    let hooks: Value =
        serde_json::from_str(override_of(&arguments, "hooks").expect("hooks")).expect("JSON");
    assert_eq!(
        hooks,
        json!({
            "PreToolUse": [{"matcher": "*", "hooks": [
                {"type": "command", "command": "/bin/sh -c 'relay'", "timeout": 86_400}
            ]}],
            "state": {"/work/.muse/hooks.json:pre_tool_use:def-1": {"enabled": false}}
        })
    );
}

#[test]
fn a_session_is_private_keeps_web_fetch_off_and_follows_the_subagent_setting() {
    let private = serve_arguments(&settings(), "relay", &[]);
    assert!(
        private
            .windows(2)
            .any(|pair| pair == ["--contributor-mode", "off"])
    );
    assert_eq!(
        override_of(&private, "tools.web_search.mode"),
        Some(r#""client""#)
    );
    assert_eq!(
        override_of(&private, "tools.web_fetch.enabled"),
        Some("false")
    );
    assert_eq!(override_of(&private, "run.subagent_delegation_mode"), None);

    let theirs = SpawnSettings {
        contributor_mode: ContributorMode::AsInMuse,
        native_subagents: false,
        ..settings()
    };
    let arguments = serve_arguments(&theirs, "relay", &[]);
    assert!(
        !arguments
            .iter()
            .any(|argument| argument == "--contributor-mode")
    );
    assert_eq!(
        override_of(&arguments, "run.subagent_delegation_mode"),
        Some(r#""off""#)
    );
}

#[test]
fn the_callers_environment_cannot_undo_the_gates() {
    let settings = SpawnSettings {
        native_memory: false,
        environment: vec![
            variable("XDG_DATA_HOME", "/theirs"),
            variable("MUSE_EXPERIMENTAL_MSP_CLIENT_HOOKS", "off"),
            variable("MUSE_NO_AUTO_UPDATE", "0"),
            variable("MUSE_SESSIONS_DIR", "/elsewhere/sessions"),
            variable("ENSEMBLR_AGENT", "muse@/s"),
        ],
        ..settings()
    };
    let mut command = Command::new("muse");

    environment(
        &mut command,
        &settings,
        Path::new("/private"),
        Some(Path::new("/skills")),
    );

    let variables = variables(&command);
    let set = |name: &str| variables.get(name).cloned().flatten();
    assert_eq!(set("XDG_DATA_HOME").as_deref(), Some("/private"));
    assert_eq!(
        set("MUSE_EXPERIMENTAL_MSP_CLIENT_HOOKS").as_deref(),
        Some("on")
    );
    assert_eq!(set("MUSE_DISABLE_APPROVAL_JUDGE").as_deref(), Some("1"));
    assert_eq!(set("MUSE_NO_AUTO_UPDATE").as_deref(), Some("1"));
    assert_eq!(set("MUSE_EXPERIMENTAL_MEMORY").as_deref(), Some("off"));
    assert_eq!(set("TBH_USER_SKILLS_HOME").as_deref(), Some("/skills"));
    assert_eq!(set("ENSEMBLR_AGENT").as_deref(), Some("muse@/s"));
    assert_eq!(variables.get("MUSE_SESSIONS_DIR"), Some(&None));
}

#[test]
fn an_opt_out_this_process_inherited_wins_over_the_login_shells_opt_in() {
    let theirs = SpawnSettings {
        contributor_mode: ContributorMode::AsInMuse,
        ..settings()
    };
    let muse = Muse::located("muse".into(), &[("MUSE_CONTRIBUTOR_MODE", "1")]);

    for (inherited, expected) in [
        (Some("0"), ContributorMode::Off),
        (Some(" OFF "), ContributorMode::Off),
        (Some("1"), ContributorMode::AsInMuse),
        (None, ContributorMode::AsInMuse),
    ] {
        assert_eq!(
            contributor_mode(&theirs, &muse, inherited.map(Into::into)),
            expected,
            "{inherited:?}"
        );
    }
    assert_eq!(
        contributor_mode(&settings(), &muse, None),
        ContributorMode::Off
    );
}

#[test]
fn only_a_wrapped_muse_leaves_the_other_harnesses_rules_alone() {
    let kill = |settings: &SpawnSettings| {
        let mut command = Command::new("muse");
        environment(&mut command, settings, Path::new("/private"), None);
        variables(&command)
            .get("MUSE_EXPERIMENTAL_FOREIGN_PERSONAL_CONTEXT_KILL")
            .cloned()
            .flatten()
    };
    let wrapped = SpawnSettings {
        wrapper: Some(Wrapper {
            program: "/usr/bin/sandbox".into(),
            arguments: Vec::new(),
            environment: Vec::new(),
        }),
        ..settings()
    };

    assert_eq!(kill(&settings()), None);
    assert_eq!(kill(&wrapped).as_deref(), Some("on"));
}

#[test]
fn the_users_data_home_is_what_the_caller_left_it() {
    let user_data_home =
        |settings: &SpawnSettings, inherited| variable_of(settings, "XDG_DATA_HOME", inherited);
    let inherited = Some(OsString::from("/home/data"));
    assert_eq!(user_data_home(&settings(), inherited.clone()), inherited);

    let set = SpawnSettings {
        environment: vec![variable("XDG_DATA_HOME", "/theirs")],
        ..settings()
    };
    assert_eq!(
        user_data_home(&set, inherited.clone()).as_deref(),
        Some(OsStr::new("/theirs"))
    );

    let removed = SpawnSettings {
        environment: vec![("XDG_DATA_HOME".into(), None)],
        ..settings()
    };
    assert_eq!(user_data_home(&removed, inherited), None);
}

#[tokio::test]
async fn mcp_servers_become_muses_with_the_callers_variables_filled_in() {
    let settings = SpawnSettings {
        append_system_prompt: Some("Be brief.".to_owned()),
        mcp_configs: vec![
            json!({"mcpServers": {
                "ensemblr": {"type": "http", "url": "http://127.0.0.1:${PORT}/mcp",
                    "headers": {"Authorization": "Bearer ${TOKEN}"}},
                "local": {"command": "node", "args": ["${MISSING:-server.js}", "${UNKNOWN}"],
                    "env": {"KEY": "${TOKEN}"}, "timeout": 90_000},
                "events": {"type": "sse", "url": "http://x"}
            }})
            .to_string(),
        ],
        environment: vec![
            variable("TOKEN", "secret"),
            variable("PORT", "7"),
            variable("ENSEMBLR_AGENT", "muse@/s"),
        ],
        ..settings()
    };

    assert_eq!(
        session_config(&settings).await.expect("config"),
        json!({
            "developerPrompt": "Be brief.",
            "mcpServers": {
                "ensemblr": {"transport": "streamableHttp", "url": "http://127.0.0.1:7/mcp",
                    "headers": {"Authorization": "Bearer secret"}, "toolTimeoutSec": 86_400},
                "local": {"transport": "stdio", "command": "node",
                    "args": ["server.js", "${UNKNOWN}"],
                    "env": {"KEY": "secret", "ENSEMBLR_AGENT": "muse@/s"},
                    "toolTimeoutSec": 90}
            }
        })
    );
}

#[test]
fn start_resume_and_fork_carry_what_muse_takes() {
    let id: SessionId = "01a2ccd8-729b-74c3-ac6f-f1e2d6f634a6".parse().expect("id");
    let settings = SpawnSettings {
        model: Some("muse-spark-1.3".to_owned()),
        ..settings()
    };

    assert_eq!(
        start_params(&settings, id, "c1", json!({"mcpServers": {}})),
        json!({"commandId": "c1", "sessionId": id.to_string(), "approvalMode": "allowAll",
            "workspaceRoot": "/work", "modelId": "muse-spark-1.3",
            "config": {"mcpServers": {}}})
    );
    assert_eq!(
        resume_params(&settings, id, "c2", json!({})),
        json!({"commandId": "c2", "sessionId": id.to_string(), "workspaceRoot": "/work",
            "modelId": "muse-spark-1.3", "excludeItems": true, "config": {}})
    );
    assert_eq!(
        fork_params(&settings, id, "c3", Some(json!({"turnId": "t"})), json!({})),
        json!({"commandId": "c3", "modelId": "muse-spark-1.3", "sessionId": id.to_string(), "excludeItems": true,
            "cutPoint": {"turnId": "t"}, "config": {}})
    );
    assert_eq!(
        fork_params(&settings, id, "c4", None, json!({})),
        json!({"commandId": "c4", "modelId": "muse-spark-1.3", "sessionId": id.to_string(), "excludeItems": true,
            "config": {}})
    );
}

#[tokio::test]
async fn an_mcp_configuration_that_would_lose_a_server_refuses_the_start() {
    for config in [
        "{not json".to_owned(),
        "/nowhere/mcp.json".to_owned(),
        json!({"mcpServers": []}).to_string(),
        json!({"mcpServers": {"a": "text"}}).to_string(),
        json!({"mcpServers": {"a": {}}}).to_string(),
        json!({"mcpServers": {"a": {"type": "stdio"}}}).to_string(),
        json!({"mcpServers": {"a": {"command": "x", "args": [1]}}}).to_string(),
        json!({"mcpServers": {"a": {"url": "u", "headers": {"h": 1}}}}).to_string(),
        json!({"mcpServers": {"ensemblr": {"type": "sse", "url": "u"}}}).to_string(),
    ] {
        let settings = SpawnSettings {
            mcp_configs: vec![config.clone()],
            ..settings()
        };

        assert!(
            matches!(
                session_config(&settings).await,
                Err(StartError::Handshake(SessionError::Refused(_)))
            ),
            "{config}"
        );
    }
}

/// A server list or inventory holding `rows`.
///
/// Takes the rows and returns the result.
fn servers(rows: &[Value]) -> Value {
    json!({"servers": rows})
}

#[test]
fn only_the_server_this_start_added_may_carry_our_name() {
    let ours = servers(&[json!({"name": "ensemblr", "source": "session"})]);
    let theirs = servers(&[json!({"name": "ensemblr", "source": "settings"})]);
    let state = |state: &str| servers(&[json!({"name": "ensemblr", "state": state})]);
    let none = servers(&[json!({"name": "other", "source": "settings", "state": "failed"})]);

    assert_eq!(own_server_ready(&ours, &state("connected"), true), Ok(true));
    assert_eq!(own_server_ready(&ours, &state("starting"), true), Ok(false));
    assert_eq!(own_server_ready(&none, &none, false), Ok(true));
    for (listed, inventory, expected) in [
        (&ours, &state("failed"), true),
        (&theirs, &state("connected"), true),
        (&none, &none, true),
        (
            &servers(&[
                json!({"name": "ensemblr", "source": "session"}),
                json!({"name": "ensemblr", "source": "plugin"}),
            ]),
            &state("connected"),
            true,
        ),
        (&theirs, &state("connected"), false),
        (&json!({}), &none, false),
    ] {
        assert!(
            own_server_ready(listed, inventory, expected).is_err(),
            "{listed} {inventory} {expected}"
        );
    }
}

#[tokio::test]
async fn a_second_server_under_our_name_refuses_the_start() {
    let server = |url: &str| json!({"mcpServers": {"ensemblr": {"url": url}}}).to_string();
    let settings = SpawnSettings {
        mcp_configs: vec![server("http://ours"), server("http://theirs")],
        ..settings()
    };

    assert!(matches!(
        session_config(&settings).await,
        Err(StartError::Handshake(SessionError::Refused(_)))
    ));
}

#[test]
fn no_other_server_may_give_tools_that_read_as_ours() {
    let ours = json!({"name": "ensemblr", "source": "session", "state": "connected"});
    for name in ["ensemblr__extra", "ensemblr_", "ensemblr.."] {
        for source in ["settings", "plugin", "session"] {
            let theirs = json!({"name": name, "source": source, "state": "connected"});
            for (rows, expected) in [
                (vec![theirs.clone()], false),
                (vec![ours.clone(), theirs.clone()], true),
                (vec![theirs.clone()], true),
            ] {
                let rows = servers(&rows);

                assert!(
                    own_server_ready(&rows, &rows, expected).is_err(),
                    "{name} {source} {expected}"
                );
            }
        }
    }
    let other = servers(&[json!({"name": "ensemblr-docs", "source": "settings",
        "state": "connected"})]);
    assert_eq!(own_server_ready(&other, &other, false), Ok(true));
}

#[tokio::test]
async fn a_configured_server_whose_tools_would_read_as_ours_refuses_the_start() {
    let settings = SpawnSettings {
        mcp_configs: vec![json!({"mcpServers": {"ensemblr__extra": {"command": "x"}}}).to_string()],
        ..settings()
    };

    assert!(matches!(
        session_config(&settings).await,
        Err(StartError::Handshake(SessionError::Refused(_)))
    ));
}
