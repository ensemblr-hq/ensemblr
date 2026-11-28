//! The panel's rows from each Harness's report, each source, and the
//! user's choices.

use ensemblr_core::HarnessId;
use ensemblr_core::connector::{
    ConnectorChoices, ConnectorKind, ConnectorLock, ConnectorSetting, ConnectorSource,
    ConnectorStatus,
};
use ensemblr_harness::{McpServerConfig, McpServerState, McpServerStatus, McpTool};
use ensemblr_protocol::McpServerInfo;

use super::{of_init, of_listed, of_status, rules};
use crate::connectors::config::Listed;

fn tool(name: &str) -> McpTool {
    McpTool {
        name: name.to_owned(),
        description: None,
        read_only: false,
        destructive: false,
    }
}

fn status(
    name: &str,
    state: McpServerState,
    scope: Option<&str>,
    source: Option<&str>,
    config: McpServerConfig,
    tools: usize,
) -> McpServerStatus {
    McpServerStatus {
        name: name.to_owned(),
        error: (state == McpServerState::Failed).then(|| "spawn ENOENT".to_owned()),
        state,
        error_code: None,
        scope: scope.map(str::to_owned),
        source: source.map(str::to_owned),
        config,
        tools: (0..tools).map(|index| tool(&format!("t{index}"))).collect(),
    }
}

fn stdio() -> McpServerConfig {
    McpServerConfig::Stdio {
        command: "x".to_owned(),
        args: Vec::new(),
        env: Vec::new(),
    }
}

fn http(url: &str) -> McpServerConfig {
    McpServerConfig::Http {
        url: url.to_owned(),
    }
}

fn claude_report() -> Vec<McpServerStatus> {
    vec![
        status(
            "linear",
            McpServerState::NeedsAuth,
            Some("user"),
            Some("user"),
            http("https://mcp.linear.app/mcp"),
            0,
        ),
        status(
            "docs",
            McpServerState::Connected,
            Some("project"),
            Some("project"),
            stdio(),
            3,
        ),
        status(
            "broken",
            McpServerState::Failed,
            Some("project"),
            Some("project"),
            http("http://127.0.0.1:9/mcp"),
            0,
        ),
        status(
            "plugin:hm:mail",
            McpServerState::Connected,
            Some("user"),
            Some("plugin"),
            stdio(),
            2,
        ),
        status(
            "claude.ai Slack",
            McpServerState::Pending,
            Some("claudeai"),
            Some("claudeai"),
            McpServerConfig::ClaudeAiProxy { url: None },
            0,
        ),
        status(
            "ensemblr",
            McpServerState::Connected,
            Some("dynamic"),
            Some("dynamic"),
            http("http://127.0.0.1:1/mcp"),
            9,
        ),
    ]
}

fn rows(infos: &[McpServerInfo]) -> Vec<(&str, ConnectorSource, ConnectorStatus, Option<u32>)> {
    infos
        .iter()
        .map(|info| (info.name.as_str(), info.source, info.state, info.tools))
        .collect()
}

#[test]
fn claude_codes_report_lists_each_source_with_its_status_and_tools() {
    let infos = of_status(
        HarnessId::ClaudeCode,
        &claude_report(),
        &ConnectorChoices::new(),
    );
    assert_eq!(
        rows(&infos),
        [
            (
                "broken",
                ConnectorSource::Project,
                ConnectorStatus::Failed,
                None
            ),
            (
                "docs",
                ConnectorSource::Project,
                ConnectorStatus::Connected,
                Some(3)
            ),
            (
                "linear",
                ConnectorSource::User,
                ConnectorStatus::NeedsAuth,
                None
            ),
            (
                "plugin:hm:mail",
                ConnectorSource::Plugin,
                ConnectorStatus::Connected,
                Some(2)
            ),
            (
                "claude.ai Slack",
                ConnectorSource::ClaudeAi,
                ConnectorStatus::Pending,
                None
            ),
        ],
        "Ensemblr's own server isn't listed"
    );
    let broken = &infos[0];
    assert_eq!(broken.error.as_deref(), Some("spawn ENOENT"));
    assert_eq!(broken.status, "failed");
    assert_eq!(broken.kind, ConnectorKind::AppOnThisComputer);
    assert_eq!(infos[2].kind, ConnectorKind::OnlineService);
    assert!(infos.iter().all(|info| info.lock.is_none()));
}

#[test]
fn the_users_choices_set_each_row_and_make_the_gates_rules() {
    let choices = ConnectorChoices::from([
        ("docs".to_owned(), ConnectorSetting::Off),
        ("plugin:hm:mail".to_owned(), ConnectorSetting::AskFirst),
        ("linear".to_owned(), ConnectorSetting::Allowed),
    ]);
    let infos = of_status(HarnessId::ClaudeCode, &claude_report(), &choices);
    let setting = |name: &str| {
        infos
            .iter()
            .find(|info| info.name == name)
            .map(|info| info.setting)
    };
    assert_eq!(setting("docs"), Some(ConnectorSetting::Off));
    assert_eq!(setting("plugin:hm:mail"), Some(ConnectorSetting::AskFirst));
    assert_eq!(setting("broken"), Some(ConnectorSetting::Allowed));

    let rules = rules(HarnessId::ClaudeCode, &choices);
    let prefixes: Vec<(&str, ConnectorSetting)> = rules
        .iter()
        .map(|rule| (rule.prefix.as_str(), rule.setting))
        .collect();
    assert_eq!(
        prefixes,
        [
            ("mcp__docs__", ConnectorSetting::Off),
            ("mcp__plugin_hm_mail__", ConnectorSetting::AskFirst),
        ]
    );
}

#[test]
fn codexs_servers_list_read_only_and_make_no_rules() {
    let report = [status(
        "github",
        McpServerState::Connected,
        None,
        None,
        http("https://api.githubcopilot.com/mcp/"),
        4,
    )];
    let choices = ConnectorChoices::from([("github".to_owned(), ConnectorSetting::Off)]);
    let infos = of_status(HarnessId::Codex, &report, &choices);
    assert_eq!(
        rows(&infos),
        [(
            "github",
            ConnectorSource::Codex,
            ConnectorStatus::Connected,
            Some(4)
        )]
    );
    assert_eq!(infos[0].lock, Some(ConnectorLock::HarnessSkipsGate));
    assert_eq!(infos[0].setting, ConnectorSetting::Allowed);
    assert_eq!(rules(HarnessId::Codex, &choices), Vec::new());
}

#[test]
fn an_init_counts_each_servers_tools_and_keeps_what_was_known() {
    let before = of_listed(
        HarnessId::ClaudeCode,
        vec![Listed {
            name: "docs".to_owned(),
            source: ConnectorSource::Project,
            kind: ConnectorKind::ProgramOnThisComputer,
        }],
        &ConnectorChoices::new(),
    );
    assert_eq!(before[0].state, ConnectorStatus::Unknown);
    assert_eq!(before[0].status, "unknown");
    let init = [
        McpServerInfo::named("docs", "connected"),
        McpServerInfo::named("broken", "failed"),
        McpServerInfo::named("ensemblr", "connected"),
    ];
    let tools: Vec<String> = ["Read", "mcp__docs__a", "mcp__docs__b", "mcp__ensemblr__x"]
        .map(str::to_owned)
        .to_vec();
    let infos = of_init(
        HarnessId::ClaudeCode,
        &init,
        Some(&tools),
        &before,
        &ConnectorChoices::new(),
    );
    assert_eq!(
        rows(&infos),
        [
            (
                "docs",
                ConnectorSource::Project,
                ConnectorStatus::Connected,
                Some(2)
            ),
            (
                "broken",
                ConnectorSource::Other,
                ConnectorStatus::Failed,
                None
            ),
        ]
    );
}

#[test]
fn pi_and_the_fake_harness_follow_their_own_rules() {
    // Pi reports no servers of its own: nothing is listed, nothing locked.
    assert_eq!(
        of_status(HarnessId::Pi, &[], &ConnectorChoices::new()),
        Vec::new()
    );
    // The fake stands in for Claude Code: its Connectors can be set.
    let choices = ConnectorChoices::from([("docs".to_owned(), ConnectorSetting::Off)]);
    assert_eq!(rules(HarnessId::Fake, &choices).len(), 1);
    assert_eq!(rules(HarnessId::Pi, &choices).len(), 1);
}

/// Checks that a fresh Init error replaces the earlier probe's error.
#[test]
fn an_init_error_takes_precedence_over_the_previous_error() {
    let before = [McpServerInfo {
        error: Some("previous error".to_owned()),
        ..McpServerInfo::named("docs", "failed")
    }];
    let init = [McpServerInfo {
        error: Some("fresh error".to_owned()),
        ..McpServerInfo::named("docs", "failed")
    }];
    let infos = of_init(
        HarnessId::Codex,
        &init,
        None,
        &before,
        &ConnectorChoices::new(),
    );

    assert_eq!(
        infos.first().and_then(|info| info.error.as_deref()),
        Some("fresh error")
    );
}
