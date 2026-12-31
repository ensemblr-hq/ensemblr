//! The command line every `claude` process starts with.
//!
//! The only place in Concierge that builds one, so the rule from ADR 0001
//! holds here or nowhere: nothing narrows what the user's own setup
//! contributes. Every Task gets their settings, `CLAUDE.md`, skills,
//! plugins, MCP servers and hooks; Concierge only appends a system prompt
//! and layers settings on top. Concierge never narrows; Ensemblr may,
//! through `SpawnSettings::setting_sources` (ADR 0104).

use std::ffi::{OsStr, OsString};

use ensemblr_base::SessionId;
use ensemblr_harness::{BranchPoint, SessionStart, SpawnSettings};
use serde_json::{Value, json};

use crate::cli::OptionalFlags;

/// Flags every process gets: print mode with stream-json both ways, partial
/// messages, replayed user messages, and permission prompts sent to us over
/// the control protocol.
///
/// `--permission-prompts host` alone is not enough: Claude Code 2.1.292
/// denies the prompt itself unless `--permission-prompt-tool stdio` names
/// stdio as the host, which is also what the TypeScript Agent SDK passes.
///
/// `--replay-user-messages` echoes each message Claude takes from stdin, so
/// a caller learns when it took one: messages written while a turn runs
/// are merged into one turn, answered by one result.
const FIXED_ARGUMENTS: [&str; 12] = [
    "-p",
    "--input-format",
    "stream-json",
    "--output-format",
    "stream-json",
    "--verbose",
    "--include-partial-messages",
    "--replay-user-messages",
    "--permission-prompts",
    "host",
    "--permission-prompt-tool",
    "stdio",
];

/// Environment every process gets on top of the daemon's own.
///
/// Claude Code skips the `CLAUDE.md` of a directory attached with
/// `--add-dir` unless the first is set, and a Folder's `CLAUDE.md` should
/// count (ADR 0006). The second asks Claude for a Markdown preview on a
/// Question's options where one helps the user choose, as the TypeScript
/// Agent SDK's `toolConfig.askUserQuestion.previewFormat` does (ADR 0038).
/// The third starts every Bash call in the working directory, so a
/// relative path in a command resolves against the directory the daemon
/// knows when it decides whether a delete stays in the Scratch (ADR 0084).
pub(crate) const ENVIRONMENT: [(&str, &str); 3] = [
    ("CLAUDE_CODE_ADDITIONAL_DIRECTORIES_CLAUDE_MD", "1"),
    ("CLAUDE_CODE_QUESTION_PREVIEW_FORMAT", "markdown"),
    ("CLAUDE_BASH_MAINTAIN_PROJECT_WORKING_DIR", "1"),
];

/// Which conversation a process opens: a new or resumed one, or a branch of
/// one (`Backend::branch`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Opening {
    /// A new or resumed session.
    Start(SessionStart),
    /// `new`, a copy of `from` up to and including the chain entry `at`.
    Fork {
        /// The session branched from.
        from: SessionId,
        /// The last entry the branch keeps.
        at: BranchPoint,
        /// The branch's id.
        new: SessionId,
    },
}

impl Opening {
    /// The id of the session the process holds.
    pub(crate) const fn session_id(&self) -> SessionId {
        match self {
            Self::Start(start) => start.session_id(),
            Self::Fork { new, .. } => *new,
        }
    }
}

impl From<SessionStart> for Opening {
    fn from(start: SessionStart) -> Self {
        Self::Start(start)
    }
}

/// The arguments for `settings` and the session `opening`. `flags` says which optional flags
/// this `claude` has; one would refuse to start with a flag it doesn't
/// know.
///
/// Values go in `--flag=value` form, so a value that starts with `-` stays
/// a value instead of turning into a flag.
///
/// Why some flags are as they are:
///
/// - `--resume-session-at` is hidden in 2.1.309's `--help` ("only messages
///   up to and including the chain entry with <message.id>"). A `claude`
///   without it exits at once, so a branch fails rather than keeping the
///   wrong messages.
/// - Without `--thinking-display`, 2.1.329's print mode asks the API to omit
///   the thinking's text, and `showThinkingSummaries` only counts
///   interactively. It is hidden from `--help`, so no probe sees it, but it
///   came in 2.1.112, long before `OLDEST_SUPPORTED`.
/// - What a Subagent writes comes along with its tool calls, each with the
///   call of the Subagent it belongs to.
/// - `--setting-sources` goes only when the caller narrows on purpose (ADR
///   0104). Concierge never does, so its sessions load what an interactive
///   `claude` loads.
/// - Each MCP config adds servers to the user's own. Nothing passes
///   `--strict-mcp-config`, which would drop theirs (ADR 0001).
/// - A plugin dir holds the caller's skills for this session only; the
///   user's own skills and plugins load as always (ADR 0090).
/// - One of the two Chrome flags goes whenever `claude` has them, so the
///   user's own Chrome default never decides for a Task. It turns a
///   capability on or off without narrowing where settings are read from
///   (ADR 0001, ADR 0022). A `claude` without them has no Claude in Chrome,
///   and `CheckGrants` reports Browser control unavailable.
pub(crate) fn arguments(
    settings: &SpawnSettings,
    opening: impl Into<Opening>,
    flags: OptionalFlags,
) -> Vec<OsString> {
    let mut arguments: Vec<OsString> = FIXED_ARGUMENTS.iter().map(OsString::from).collect();
    if flags.forward_subagent_text {
        arguments.push("--forward-subagent-text".into());
    }
    let session: Vec<OsString> = match opening.into() {
        Opening::Start(SessionStart::New(id)) => vec![format!("--session-id={id}").into()],
        Opening::Start(SessionStart::Resume(id)) => vec![format!("--resume={id}").into()],
        Opening::Fork { from, at, new } => vec![
            format!("--resume={from}").into(),
            "--fork-session".into(),
            format!("--session-id={new}").into(),
            flag("--resume-session-at", at.0.as_ref()),
        ],
    };
    arguments.extend(session);
    if let Some(mode) = settings.permission_mode {
        arguments.push(format!("--permission-mode={mode}").into());
    }
    if let Some(model) = &settings.model {
        arguments.push(flag("--model", model.as_ref()));
    }
    if let Some(effort) = settings.effort {
        arguments.push(flag("--effort", effort.word().as_ref()));
    }
    if settings.thinking_text {
        arguments.push(flag("--thinking-display", "summarized".as_ref()));
    }
    if let Some(sources) = &settings.setting_sources {
        let words: Vec<&str> = sources.iter().map(|source| source.as_str()).collect();
        arguments.push(flag("--setting-sources", words.join(",").as_ref()));
    }
    if let Some(prompt) = &settings.append_system_prompt {
        arguments.push(flag("--append-system-prompt", prompt.as_ref()));
    }
    if let Some(extra) = &settings.settings {
        arguments.push(flag("--settings", extra.as_ref()));
    }
    for directory in &settings.additional_directories {
        arguments.push(flag("--add-dir", directory.as_os_str()));
    }
    for config in &settings.mcp_configs {
        arguments.push(flag("--mcp-config", config.as_ref()));
    }
    for skills in &settings.skills {
        arguments.push(flag("--plugin-dir", skills.as_os_str()));
    }
    if let Some(tools) = disallowed_tools(settings) {
        arguments.push(flag("--disallowed-tools", tools.as_ref()));
    }
    if flags.chrome {
        arguments.push(
            if settings.chrome {
                "--chrome"
            } else {
                "--no-chrome"
            }
            .into(),
        );
    }
    arguments
}

/// `settings` with `Bash` under its `--settings` JSON's `permissions.ask`,
/// beside what the caller already asks about, for a `claude` whose hooks
/// can't gate the shell ([`crate::shell::ShellGate::AskRule`]). Its
/// `sandbox.autoAllowBashIfSandboxed` turns off, the rest of `sandbox`
/// staying as the caller set it: with it on, Claude Code's sandbox runs a
/// command the ask rule names without asking. Returns `None` when the
/// caller's settings aren't the JSON object both can join.
pub(crate) fn asking_about_bash(settings: &SpawnSettings) -> Option<SpawnSettings> {
    let text = settings.settings.as_deref().unwrap_or("{}");
    let mut merged: Value = serde_json::from_str(text).ok()?;
    let object = merged.as_object_mut()?;
    object
        .entry("sandbox")
        .or_insert_with(|| json!({}))
        .as_object_mut()?
        .insert("autoAllowBashIfSandboxed".to_owned(), false.into());
    let ask = object
        .entry("permissions")
        .or_insert_with(|| json!({}))
        .as_object_mut()?
        .entry("ask")
        .or_insert_with(|| json!([]))
        .as_array_mut()?;
    if !ask.iter().any(|rule| rule == "Bash") {
        ask.push("Bash".into());
    }
    Some(SpawnSettings {
        settings: Some(merged.to_string()),
        ..settings.clone()
    })
}

fn flag(name: &str, value: &OsStr) -> OsString {
    let mut argument = OsString::from(name);
    argument.push("=");
    argument.push(value);
    argument
}

/// Returns the one disallowed-tools list for the requested native tool settings.
fn disallowed_tools(settings: &SpawnSettings) -> Option<&'static str> {
    match (settings.native_subagents, settings.native_plan_mode) {
        (true, true) => None,
        (false, true) => Some("Agent,Task"),
        (true, false) => Some("EnterPlanMode,ExitPlanMode"),
        (false, false) => Some("Agent,Task,EnterPlanMode,ExitPlanMode"),
    }
}

#[cfg(test)]
mod tests {
    use std::ffi::OsString;

    use ensemblr_base::{ConnectorSetting, SessionId, ThinkingLevel};
    use ensemblr_harness::{
        BranchPoint, PermissionMode, SessionStart, SettingSource, SpawnSettings,
    };
    use uuid::Uuid;

    use super::{Opening, arguments, asking_about_bash};
    use crate::cli::OptionalFlags;

    /// A `claude` with every optional flag.
    const EVERY_FLAG: OptionalFlags = OptionalFlags {
        chrome: true,
        forward_subagent_text: true,
    };

    /// Flags that cut the user's own setup out of a Task (ADR 0001).
    /// `--bare` and `--safe-mode` drop customizations, `--setting-sources`
    /// and `--restricted` skip settings files, `--strict-mcp-config` skips
    /// the user's MCP servers.
    const NARROWING_FLAGS: [&str; 5] = [
        "--bare",
        "--safe-mode",
        "--setting-sources",
        "--strict-mcp-config",
        "--restricted",
    ];

    fn session() -> SessionId {
        SessionId::from_uuid(Uuid::from_u128(1))
    }

    /// Returns settings with every field set. `codex_apps` is read by Codex
    /// alone, as is `gate_fails_closed`, and `extensions` by Pi alone;
    /// `gate_tool_calls` goes in the initialize request, not the command line; `native_subagents` keeps the
    /// default, Claude Code's own sub-agents.
    fn everything_set() -> SpawnSettings {
        SpawnSettings {
            working_directory: "/home/user/project".into(),
            append_system_prompt: Some("You are Concierge.".to_owned()),
            settings: Some(r#"{"permissions":{"deny":["Bash"]}}"#.to_owned()),
            additional_directories: vec!["/home/user/a".into(), "/home/user/b".into()],
            permission_mode: Some(PermissionMode::Default),
            model: Some("opus".to_owned()),
            effort: Some(ThinkingLevel::Xhigh),
            thinking_text: true,
            wrapper: None,
            chrome: true,
            mcp_configs: vec![r#"{"mcpServers":{}}"#.to_owned()],
            state_directory: Some("/home/user/state".into()),
            skills: vec!["/data/skills".into()],
            codex_apps: vec![("connector_76".to_owned(), ConnectorSetting::Off)],
            environment: vec![("ENSEMBLR_CONTROL_TOKEN".into(), None)],
            setting_sources: None,
            gate_tool_calls: true,
            gate_fails_closed: true,
            gate_shell: true,
            native_memory: true,
            native_subagents: true,
            native_plan_mode: true,
            contributor_mode: ensemblr_harness::ContributorMode::Off,
            extensions: Vec::new(),
        }
    }

    fn strings(arguments: &[OsString]) -> Vec<&str> {
        arguments.iter().map(|a| a.to_str().unwrap()).collect()
    }

    #[test]
    fn no_command_line_narrows_the_users_own_setup() {
        let cases = [
            SpawnSettings::new("/home/user"),
            everything_set(),
            SpawnSettings {
                // Values that look like the flags must stay values.
                append_system_prompt: Some("--bare".to_owned()),
                settings: Some("--setting-sources".to_owned()),
                model: Some("--safe-mode".to_owned()),
                additional_directories: vec!["--strict-mcp-config".into()],
                mcp_configs: vec!["--strict-mcp-config".to_owned()],
                ..SpawnSettings::new("/home/user")
            },
        ];
        for settings in &cases {
            for start in [
                SessionStart::New(session()),
                SessionStart::Resume(session()),
            ] {
                let built = arguments(settings, start, EVERY_FLAG);
                for argument in strings(&built) {
                    for narrowing in NARROWING_FLAGS {
                        assert!(
                            argument != narrowing
                                && !argument.starts_with(&format!("{narrowing}=")),
                            "{argument} narrows the user's setup in {built:?}"
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn every_process_speaks_stream_json_and_asks_us_for_permission() {
        let built = arguments(
            &SpawnSettings::new("/home/user"),
            SessionStart::New(session()),
            EVERY_FLAG,
        );

        assert_eq!(
            strings(&built),
            [
                "-p",
                "--input-format",
                "stream-json",
                "--output-format",
                "stream-json",
                "--verbose",
                "--include-partial-messages",
                "--replay-user-messages",
                "--permission-prompts",
                "host",
                "--permission-prompt-tool",
                "stdio",
                "--forward-subagent-text",
                "--session-id=00000000-0000-0000-0000-000000000001",
                "--no-chrome",
            ]
        );
    }

    #[test]
    fn resuming_passes_the_session_to_resume_instead_of_a_new_id() {
        let built = arguments(
            &SpawnSettings::new("/home/user"),
            SessionStart::Resume(session()),
            EVERY_FLAG,
        );
        let built = strings(&built);

        assert!(built.contains(&"--resume=00000000-0000-0000-0000-000000000001"));
        assert!(!built.iter().any(|a| a.starts_with("--session-id")));
    }

    /// Checks that all configured optional values reach Claude without changing their meaning.
    #[test]
    fn optional_settings_become_flags_with_attached_values() {
        let built = arguments(&everything_set(), SessionStart::New(session()), EVERY_FLAG);

        assert_eq!(
            strings(&built)[14..],
            [
                "--permission-mode=default",
                "--model=opus",
                "--effort=xhigh",
                "--thinking-display=summarized",
                "--append-system-prompt=You are Concierge.",
                r#"--settings={"permissions":{"deny":["Bash"]}}"#,
                "--add-dir=/home/user/a",
                "--add-dir=/home/user/b",
                r#"--mcp-config={"mcpServers":{}}"#,
                "--plugin-dir=/data/skills",
                "--chrome",
            ]
        );
    }

    #[test]
    fn every_mcp_config_is_its_own_flag_and_the_users_servers_stay() {
        let built = arguments(
            &SpawnSettings {
                mcp_configs: vec!["{\"a\":1}".to_owned(), "{\"b\":2}".to_owned()],
                ..SpawnSettings::new("/home/user")
            },
            SessionStart::New(session()),
            EVERY_FLAG,
        );
        let built = strings(&built);

        let configs: Vec<&str> = built
            .iter()
            .copied()
            .filter(|argument| argument.starts_with("--mcp-config"))
            .collect();
        assert_eq!(
            configs,
            [r#"--mcp-config={"a":1}"#, r#"--mcp-config={"b":2}"#]
        );
        assert!(!built.contains(&"--strict-mcp-config"), "{built:?}");
        assert_eq!(built.last(), Some(&"--no-chrome"));
    }

    #[test]
    fn chrome_is_on_only_with_the_grant_and_explicitly_off_without_it() {
        let without = arguments(
            &SpawnSettings::new("/home/user"),
            SessionStart::New(session()),
            EVERY_FLAG,
        );
        let with = arguments(
            &SpawnSettings {
                chrome: true,
                ..SpawnSettings::new("/home/user")
            },
            SessionStart::Resume(session()),
            EVERY_FLAG,
        );

        assert!(strings(&without).contains(&"--no-chrome"));
        assert!(!strings(&without).contains(&"--chrome"));
        assert!(strings(&with).contains(&"--chrome"));
        assert!(!strings(&with).contains(&"--no-chrome"));
    }

    #[test]
    fn a_claude_without_chrome_gets_neither_chrome_flag() {
        for chrome in [false, true] {
            let built = arguments(
                &SpawnSettings {
                    chrome,
                    ..SpawnSettings::new("/home/user")
                },
                SessionStart::New(session()),
                OptionalFlags {
                    chrome: false,
                    ..EVERY_FLAG
                },
            );
            let built = strings(&built);
            assert!(
                !built.iter().any(|argument| argument.contains("chrome")),
                "{built:?}"
            );
        }
    }

    #[test]
    fn subagent_text_is_forwarded_only_by_a_claude_that_can() {
        let without = arguments(
            &SpawnSettings::new("/home/user"),
            SessionStart::New(session()),
            OptionalFlags {
                forward_subagent_text: false,
                ..EVERY_FLAG
            },
        );
        let with = arguments(
            &SpawnSettings::new("/home/user"),
            SessionStart::New(session()),
            EVERY_FLAG,
        );

        assert!(!strings(&without).contains(&"--forward-subagent-text"));
        assert!(strings(&with).contains(&"--forward-subagent-text"));
    }

    #[test]
    fn a_narrower_set_passes_setting_sources() {
        let built = arguments(
            &SpawnSettings {
                effort: Some(ThinkingLevel::High),
                setting_sources: Some(vec![SettingSource::User, SettingSource::Project]),
                ..SpawnSettings::new("/home/user")
            },
            SessionStart::New(session()),
            EVERY_FLAG,
        );
        let built = strings(&built);

        let effort = built.iter().position(|a| *a == "--effort=high").unwrap();
        assert_eq!(built[effort + 1], "--setting-sources=user,project");
    }

    /// Checks the exact disallowed-tools argument for both independent settings.
    #[test]
    fn disallowed_tools_follow_the_native_tool_settings() {
        for (subagents, plan, expected) in [
            (true, true, None),
            (false, true, Some("--disallowed-tools=Agent,Task")),
            (
                true,
                false,
                Some("--disallowed-tools=EnterPlanMode,ExitPlanMode"),
            ),
            (
                false,
                false,
                Some("--disallowed-tools=Agent,Task,EnterPlanMode,ExitPlanMode"),
            ),
        ] {
            let settings = SpawnSettings {
                native_subagents: subagents,
                native_plan_mode: plan,
                ..SpawnSettings::new("/home/user")
            };
            let built = arguments(&settings, SessionStart::New(session()), EVERY_FLAG);
            let flags: Vec<_> = strings(&built)
                .into_iter()
                .filter(|arg| arg.starts_with("--disallowed-tools"))
                .collect();
            assert_eq!(flags, expected.into_iter().collect::<Vec<_>>());
        }
    }

    #[test]
    fn a_branch_resumes_the_session_it_forks_up_to_the_branch_point() {
        let new = SessionId::from_uuid(Uuid::from_u128(2));
        let built = arguments(
            &SpawnSettings::new("/home/user"),
            Opening::Fork {
                from: session(),
                at: BranchPoint("5704ac0f-51c0-4575-b5ec-ff3a8c43ee1b".to_owned()),
                new,
            },
            EVERY_FLAG,
        );

        assert_eq!(
            strings(&built)[13..17],
            [
                "--resume=00000000-0000-0000-0000-000000000001",
                "--fork-session",
                "--session-id=00000000-0000-0000-0000-000000000002",
                "--resume-session-at=5704ac0f-51c0-4575-b5ec-ff3a8c43ee1b",
            ]
        );
    }

    /// Passes each plugin directory once and leaves an empty list without plugin flags.
    #[test]
    fn every_plugin_directory_gets_its_own_flag() {
        for paths in [vec![], vec!["/one"], vec!["/one", "/two"]] {
            let settings = SpawnSettings {
                skills: paths.iter().map(std::path::PathBuf::from).collect(),
                ..SpawnSettings::new("/workspace")
            };
            let args = arguments(
                &settings,
                SessionStart::new_session(),
                OptionalFlags {
                    chrome: false,
                    forward_subagent_text: false,
                },
            );
            let plugins: Vec<_> = args
                .iter()
                .filter_map(|arg| arg.to_str()?.strip_prefix("--plugin-dir="))
                .collect();
            assert_eq!(plugins, paths);
        }
    }

    /// The `--settings` JSON `asking_about_bash` leaves for `settings`.
    fn asked_about(settings: Option<&str>) -> Option<serde_json::Value> {
        let settings = SpawnSettings {
            settings: settings.map(str::to_owned),
            ..SpawnSettings::new("/work")
        };
        let asked = asking_about_bash(&settings)?;
        serde_json::from_str(&asked.settings?).ok()
    }

    #[test]
    fn the_ask_rule_joins_the_callers_own_settings() {
        let own = r#"{"permissions":{"ask":["Edit"],"deny":["Read"]},"env":{},
            "sandbox":{"enabled":true,"autoAllowBashIfSandboxed":true}}"#;

        assert_eq!(
            asked_about(Some(own)),
            Some(serde_json::json!({
                "permissions": {"ask": ["Edit", "Bash"], "deny": ["Read"]},
                "env": {},
                "sandbox": {"enabled": true, "autoAllowBashIfSandboxed": false},
            }))
        );
        assert_eq!(
            asked_about(None),
            Some(serde_json::json!({
                "permissions": {"ask": ["Bash"]},
                "sandbox": {"autoAllowBashIfSandboxed": false},
            }))
        );
    }

    #[test]
    fn settings_that_cant_take_the_rule_are_refused() {
        for settings in [
            "/path/to/settings.json",
            "[]",
            r#"{"permissions":1}"#,
            r#"{"sandbox":1}"#,
        ] {
            assert_eq!(asked_about(Some(settings)), None, "{settings}");
        }
    }
}
