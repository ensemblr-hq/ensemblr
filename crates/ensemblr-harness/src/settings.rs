//! What a `claude` process is started with.

use std::ffi::OsString;
use std::fmt;
use std::path::{Path, PathBuf};

use ensemblr_base::{ConnectorSetting, SessionId, ThinkingLevel};
use tokio::process::Command;
use uuid::Uuid;

/// Whether Muse follows its own contributor-mode setting.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub enum ContributorMode {
    /// Keep every new session private.
    #[default]
    Off,
    /// Follow the user's Muse setting.
    AsInMuse,
}

/// How a `claude` process starts, apart from which Claude Code session it
/// holds.
///
/// All of it is fixed once the process runs, so a warm spare only fits a
/// Task whose settings are equal to the ones it was started with
/// (`ensemblr-claude`'s `WarmSpare` keys by them).
#[derive(Clone, PartialEq, Eq, Hash)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "each is one independent switch a caller sets and a driver reads"
)]
pub struct SpawnSettings {
    /// The working directory: a Project's directory, a Scratch or the home
    /// directory (ADR 0004, ADR 0006).
    pub working_directory: PathBuf,
    /// Text added after Claude Code's own system prompt, never in place of
    /// it.
    pub append_system_prompt: Option<String>,
    /// A JSON object of extra Claude Code settings layered over the user's
    /// own. Phase 6 fills it with the deny rules a Task's Access level needs.
    pub settings: Option<String>,
    /// Folders attached with `--add-dir`.
    pub additional_directories: Vec<PathBuf>,
    /// The permission mode to start in. `None` keeps the one the user's own
    /// settings pick.
    pub permission_mode: Option<PermissionMode>,
    /// The model to use. `None` keeps the user's default.
    pub model: Option<String>,
    /// How long Claude thinks, passed as `--effort`. `None` keeps Claude
    /// Code's default.
    pub effort: Option<ThinkingLevel>,
    /// Whether the caller shows what the model thought. Claude Code's
    /// print mode asks the API to leave the text out of every thinking
    /// block unless told otherwise; leaving it out starts the answer
    /// sooner, so `false`, the default, keeps that. Only Claude Code reads
    /// it.
    pub thinking_text: bool,
    /// What starts `claude`: the OS sandbox of a Task below Full access
    /// (ADR 0004). `None` starts it directly.
    pub wrapper: Option<Wrapper>,
    /// Whether Claude in Chrome is on: Browser control (ADR 0008, ADR 0022).
    /// `claude` gets `--chrome` when it is and `--no-chrome` when it isn't,
    /// so a Chrome integration the user turned on by default never reaches
    /// a Task without the Grant.
    pub chrome: bool,
    /// MCP server configurations, one `--mcp-config` each: the JSON itself,
    /// or the path of a file that holds it, which keeps a token in it off
    /// the command line. They add servers to the user's own and never
    /// replace them: Computer use attaches its server this way while the
    /// Task holds the Grant (ADR 0022).
    pub mcp_configs: Vec<String>,
    /// Where the harness keeps its own databases and logs for this Task
    /// instead of the user's. `None` uses the user's. `claude` keeps none;
    /// Codex below Full access gets a directory of the Task's own, so a
    /// sandbox never writes the databases every other Codex reads
    /// (ADR 0087).
    pub state_directory: Option<PathBuf>,
    /// Plugin directories to load beside the user's own skills. Claude Code
    /// takes each plugin, while Codex and Pi take each plugin's skills root.
    /// An empty list adds none.
    pub skills: Vec<PathBuf>,
    /// The setting each app of the user's Codex account gets, by the app's
    /// id (ADR 0096). Only Codex reads it; an app it doesn't name keeps
    /// what Codex gives it.
    pub codex_apps: Vec<(String, ConnectorSetting)>,
    /// Variables the process gets on top of everything else, applied last
    /// by every driver ([`apply_environment`]): `Some` sets one, `None`
    /// removes it. Empty changes nothing.
    pub environment: Vec<(OsString, Option<OsString>)>,
    /// Which of Claude Code's setting sources it loads (ADR 0104): `None`,
    /// the default, passes no flag, so it loads what an interactive
    /// `claude` loads. Only Claude Code reads it.
    pub setting_sources: Option<Vec<SettingSource>>,
    /// Ask the caller about every tool call before the Harness's own
    /// permission flow runs, each call arriving as
    /// [`Event::ToolGate`](crate::Event::ToolGate) (ADR 0104's mechanism;
    /// Ensemblr's gate, phase 11): Claude Code's `PreToolUse` hook over
    /// stream-json, and Codex's `PreToolUse` hook for shell and ordinary
    /// model MCP calls (ADRs 0169 and 0224).
    /// Pi ignores it: its extension already asks about every call. `false`,
    /// the default, registers no hook.
    pub gate_tool_calls: bool,
    /// With [`SpawnSettings::gate_tool_calls`], on Codex, which runs a call
    /// whose hook fails: a call whose hook can't run must not go on (ADR
    /// 0299). The session starts only once the hook was run through the
    /// wrapper, and a Codex new enough is asked to block on a failing hook.
    /// The other Harnesses ignore it. `false`, the default, starts without
    /// either check.
    pub gate_fails_closed: bool,
    /// The gate decides about the shell whole (ADR 0309): a `Bash`, `Monitor`
    /// or `PowerShell` call it passes still asks, whatever the user's rules
    /// allow, and a skill's
    /// injected commands ask it too, as
    /// [`Event::ToolGate`](crate::Event::ToolGate). Needs
    /// [`SpawnSettings::gate_tool_calls`]; without it, or on a Claude Code
    /// older than the skill hook, `Bash` goes under Claude Code's ask rules
    /// instead. Only Claude Code reads it. `false`, the default, changes
    /// nothing.
    pub gate_shell: bool,
    /// Whether the Harness keeps its own sub-agents: Claude Code's `Agent`
    /// and `Task`, Codex's multi-agent feature. `true`, the default,
    /// changes nothing; `false` takes them away, so a Session delegates
    /// only through its caller's tools (Ensemblr's control layer, phase
    /// 12). Pi has none.
    pub native_subagents: bool,
    /// Claude Code keeps its native plan tools unless the caller supplies
    /// its own plan submission tool. Defaults to keeping both tools.
    pub native_plan_mode: bool,
    /// Extensions loaded beside the driver's own, one `-e` each (Ensemblr's
    /// control extension, phase 12). Only Pi reads it; empty, the default,
    /// loads none.
    pub extensions: Vec<PathBuf>,
    /// Whether the Harness keeps its own memory. `false` once the shared
    /// memory stands in for it; `true` leaves the launch as it always was.
    pub native_memory: bool,
    /// Muse contributor mode; defaults to private sessions.
    pub contributor_mode: ContributorMode,
}

impl fmt::Debug for SpawnSettings {
    /// Writes the settings to `formatter` with the system prompt and the
    /// settings JSON redacted, as they may hold what a log mustn't.
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let append_system_prompt = self.append_system_prompt.as_ref().map(|_| "<redacted>");
        let settings = self.settings.as_ref().map(|_| "<redacted>");
        let wrapper = self.wrapper.as_ref().map(SafeWrapper);
        let environment: Vec<&OsString> = self.environment.iter().map(|(name, _)| name).collect();
        formatter
            .debug_struct("SpawnSettings")
            .field("working_directory", &self.working_directory)
            .field("append_system_prompt", &append_system_prompt)
            .field("settings", &settings)
            .field("additional_directories", &self.additional_directories)
            .field("permission_mode", &self.permission_mode)
            .field("model", &self.model)
            .field("effort", &self.effort)
            .field("thinking_text", &self.thinking_text)
            .field("wrapper", &wrapper)
            .field("chrome", &self.chrome)
            .field("mcp_configs", &self.mcp_configs.len())
            .field("state_directory", &self.state_directory)
            .field("skills", &self.skills)
            .field("codex_apps", &self.codex_apps)
            .field("environment", &environment)
            .field("setting_sources", &self.setting_sources)
            .field("gate_tool_calls", &self.gate_tool_calls)
            .field("gate_fails_closed", &self.gate_fails_closed)
            .field("gate_shell", &self.gate_shell)
            .field("native_subagents", &self.native_subagents)
            .field("native_plan_mode", &self.native_plan_mode)
            .field("extensions", &self.extensions)
            .field("native_memory", &self.native_memory)
            .field("contributor_mode", &self.contributor_mode)
            .finish()
    }
}

/// The non-secret part of a process wrapper in [`SpawnSettings`]' Debug.
struct SafeWrapper<'a>(&'a Wrapper);

impl fmt::Debug for SafeWrapper<'_> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let environment: Vec<&OsString> = self.0.environment.iter().map(|(name, _)| name).collect();
        formatter
            .debug_struct("Wrapper")
            .field("program", &self.0.program)
            .field("argument_count", &self.0.arguments.len())
            .field("environment", &environment)
            .finish()
    }
}

/// One of the places Claude Code reads settings from, as
/// `--setting-sources` names them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SettingSource {
    /// The user's own, `~/.claude/settings.json`.
    User,
    /// The project's, `.claude/settings.json`.
    Project,
    /// The project's local ones, `.claude/settings.local.json`.
    Local,
}

impl SettingSource {
    /// The word `--setting-sources` takes.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::User => "user",
            Self::Project => "project",
            Self::Local => "local",
        }
    }
}

/// Applies `environment` to `command`, in order: `Some` sets a variable,
/// `None` removes it. Every driver calls it last, after its own variables,
/// so the caller's word stands.
pub fn apply_environment(command: &mut Command, environment: &[(OsString, Option<OsString>)]) {
    for (name, value) in environment {
        match value {
            Some(value) => command.env(name, value),
            None => command.env_remove(name),
        };
    }
}

impl SpawnSettings {
    /// Settings that run `claude` in `working_directory` and change nothing
    /// else about the user's setup.
    #[must_use]
    pub fn new(working_directory: impl Into<PathBuf>) -> Self {
        Self {
            working_directory: working_directory.into(),
            append_system_prompt: None,
            settings: None,
            additional_directories: Vec::new(),
            permission_mode: None,
            model: None,
            effort: None,
            thinking_text: false,
            wrapper: None,
            chrome: false,
            mcp_configs: Vec::new(),
            state_directory: None,
            skills: Vec::new(),
            codex_apps: Vec::new(),
            environment: Vec::new(),
            setting_sources: None,
            gate_tool_calls: false,
            gate_fails_closed: false,
            gate_shell: false,
            native_memory: true,
            contributor_mode: ContributorMode::Off,
            native_subagents: true,
            native_plan_mode: true,
            extensions: Vec::new(),
        }
    }

    /// The directories of [`SpawnSettings::skills`] that each hold one
    /// `<name>/SKILL.md` per Skill, the root Codex and Pi load them from.
    #[must_use]
    pub fn skill_roots(&self) -> Vec<PathBuf> {
        self.skills
            .iter()
            .map(|plugin| plugin.join(SKILLS_DIRECTORY))
            .collect()
    }
}

/// The directory of a Claude Code plugin that holds its skills, which
/// [`SpawnSettings::skill_roots`] names.
pub const SKILLS_DIRECTORY: &str = "skills";

/// A program that starts `claude` for the daemon, such as an OS sandbox.
///
/// The process runs `program` with `arguments`, then `claude`'s own path and
/// command line. The wrapper decides where and how `claude` runs, never what
/// it's told: the command line after it is the one every `claude` gets.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Wrapper {
    /// The program that runs first.
    pub program: PathBuf,
    /// Its arguments, before `claude`'s path.
    pub arguments: Vec<OsString>,
    /// Variables set on top of everything else the process gets.
    pub environment: Vec<(OsString, OsString)>,
}

/// A command that runs the Harness's binary `program` through `wrapper`, when
/// there is one, with `environment`, without the AppImage runtime's variables,
/// `extra` on top of it, and the wrapper's variables on top of both. Arguments
/// added to it go to `program`.
#[must_use]
pub fn wrapped_command(
    program: &Path,
    environment: &[(OsString, OsString)],
    wrapper: Option<&Wrapper>,
    extra: &[(OsString, OsString)],
) -> Command {
    let mut command = match wrapper {
        Some(wrapper) => {
            let mut command = Command::new(&wrapper.program);
            command.args(&wrapper.arguments).arg(program);
            command
        }
        None => Command::new(program),
    };
    command.envs(environment.iter().map(|(name, value)| (name, value)));
    ensemblr_base::appimage::scrub(command.as_std_mut());
    command.envs(extra.iter().map(|(name, value)| (name, value)));
    if let Some(wrapper) = wrapper {
        command.envs(
            wrapper
                .environment
                .iter()
                .map(|(name, value)| (name, value)),
        );
    }
    command
}

/// Which Claude Code session a process holds.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SessionStart {
    /// A new session under this id (`--session-id`), so the daemon knows the
    /// id before Claude Code writes anything.
    New(SessionId),
    /// An existing session to continue (`--resume`).
    Resume(SessionId),
}

impl SessionStart {
    /// A new session under a freshly generated id.
    #[must_use]
    pub fn new_session() -> Self {
        Self::New(SessionId::from_uuid(Uuid::new_v4()))
    }

    /// The id of the session, new or resumed.
    #[must_use]
    pub const fn session_id(self) -> SessionId {
        match self {
            Self::New(id) | Self::Resume(id) => id,
        }
    }
}

/// Claude Code's permission modes, which decide what a tool call may do
/// without asking. Only the one the daemons start with is listed.
///
/// This is the CLI's own setting, not the Glossary's Approval mode.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PermissionMode {
    /// Ask before anything the user's rules don't already allow.
    Default,
}

impl PermissionMode {
    /// The name the CLI uses on the command line and in the control
    /// protocol. Checked against Claude Code 2.1.292, whose `--help` calls
    /// `default` "manual" but whose stream still says `default`.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Default => "default",
        }
    }
}

impl fmt::Display for PermissionMode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

#[cfg(test)]
mod tests {
    use std::ffi::OsString;
    use std::path::PathBuf;

    use super::{SessionStart, SpawnSettings, Wrapper};

    const SECRET: &str = "debug-must-never-show-this-secret";

    #[test]
    fn new_settings_change_nothing_but_the_working_directory() {
        let settings = SpawnSettings::new("/home/user");

        assert_eq!(settings.working_directory.to_str(), Some("/home/user"));
        assert_eq!(settings.append_system_prompt, None);
        assert_eq!(settings.settings, None);
        assert_eq!(settings.additional_directories, Vec::<PathBuf>::new());
        assert_eq!(settings.permission_mode, None);
        assert_eq!(settings.model, None);
        assert_eq!(settings.wrapper, None);
        assert_eq!(settings.mcp_configs, Vec::<String>::new());
        assert!(!settings.gate_tool_calls);
        assert!(!settings.gate_shell);
        assert!(settings.native_memory);
        assert_eq!(settings.contributor_mode, super::ContributorMode::Off);
    }

    #[test]
    fn debug_redacts_opaque_text_and_environment_values() {
        let mut settings = SpawnSettings::new("/home/user/work");
        settings.append_system_prompt = Some(SECRET.to_owned());
        settings.settings = Some(SECRET.to_owned());
        settings.model = Some("safe-model".to_owned());
        settings.mcp_configs.push(SECRET.to_owned());
        settings.environment.push((
            OsString::from("SAFE_VARIABLE_NAME"),
            Some(OsString::from(SECRET)),
        ));
        settings.wrapper = Some(Wrapper {
            program: "/usr/bin/sandbox".into(),
            arguments: vec![OsString::from(SECRET)],
            environment: vec![(
                OsString::from("SAFE_WRAPPER_VARIABLE_NAME"),
                OsString::from(SECRET),
            )],
        });

        let debug = format!("{settings:?}");

        assert!(!debug.contains(SECRET), "{debug}");
        assert!(debug.contains("append_system_prompt: Some(\"<redacted>\")"));
        assert!(debug.contains("settings: Some(\"<redacted>\")"));
        assert!(debug.contains("model: Some(\"safe-model\")"));
        assert!(debug.contains("mcp_configs: 1"));
        assert!(debug.contains("SAFE_VARIABLE_NAME"));
        assert!(debug.contains("SAFE_WRAPPER_VARIABLE_NAME"));
        assert!(debug.contains("argument_count: 1"));
    }

    #[test]
    fn every_new_session_gets_its_own_id() {
        assert_ne!(
            SessionStart::new_session().session_id(),
            SessionStart::new_session().session_id()
        );
    }

    /// Keeps every supplied plugin root in caller order, including the empty case.
    #[test]
    fn skill_roots_keep_every_plugin() {
        let settings = SpawnSettings::new("/workspace");
        assert_eq!(settings.skill_roots(), Vec::<PathBuf>::new());
        let settings = SpawnSettings {
            skills: vec!["/one".into(), "/two".into()],
            ..settings
        };
        assert_eq!(
            settings.skill_roots(),
            vec![PathBuf::from("/one/skills"), PathBuf::from("/two/skills")]
        );
    }
}
