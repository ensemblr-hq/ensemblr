//! What a Session's Harness is started with (plan §3.3): the worktree as
//! its cwd, Claude Code's own `default` permission mode so the daemon
//! answers every request that matters (ADR 0109, as Concierge ADR 0084),
//! fixed ask rules and a gated shell so a mode change needs no restart, the
//! model and level,
//! and the environment: config.json's, the repository's, the Workspace's
//! own variables, and every inherited `ENSEMBLR_*` removed (ADR 0106),
//! with git told to open a bare repository only when one is named.

use std::collections::BTreeMap;
use std::ffi::{OsStr, OsString};
use std::path::PathBuf;

use ensemblr_base::ThinkingLevel;
use ensemblr_core::env::{
    ROOT_WORKTREE, WorkspaceVars, is_inherited_ensemblr, is_scrubbed, workspace_env,
};
use ensemblr_core::{WorkspaceId, WorktreeId};
use ensemblr_harness::{PermissionMode, SettingSource, SpawnSettings};
use ensemblr_protocol::{Failure, WorkState};

use crate::settings::{self, LayerData};
use crate::shared::Shared;

/// Claude Code's ask rules: every tool that writes or runs something asks,
/// even past a user's allow rule (deny > ask > allow), so the daemon
/// decides each by the Workspace's mode. The other Harnesses ignore them.
///
/// `Bash` isn't among them: a rule for it stops every skill that runs a
/// command while it loads, so the gate's hooks make its calls ask instead
/// (`SpawnSettings::gate_shell`, ADR 0309).
pub(crate) const ASK_RULES: &str = r#"{"permissions":{"ask":["Edit","Write","MultiEdit","NotebookEdit","Monitor","KillShell","EnterWorktree"]}}"#;

/// The reserved variables a Workspace's processes get.
pub(crate) type Vars = Vec<(&'static str, OsString)>;

/// The control layer's variables (phase 12), which the daemon sets last.
const CONTROL_PREFIX: &str = "ENSEMBLR_CONTROL_";

/// What a Session's Harness is started with, besides the Workspace.
#[derive(Debug, Clone, Default)]
pub(crate) struct Launch {
    /// The model the Harness is told, without a `<harness>/` prefix.
    pub(crate) model: Option<String>,
    /// The thinking level.
    pub(crate) thinking: Option<ThinkingLevel>,
    /// The Session's linked directories (phase 11): Claude Code's
    /// `--add-dir`, from `crate::links::for_launch`.
    pub(crate) linked: Vec<PathBuf>,
    /// The Session whose Harness it starts, as the control layer mints
    /// its token (phase 12).
    pub(crate) control: Option<crate::control::launch::Caller>,
    /// The Child worktree it runs in; `None` is the root worktree
    /// (ADR 0205).
    pub(crate) worktree: Option<WorktreeId>,
}

/// Claude Code's own checkpoints stay off: Ensemblr's are the daemon's
/// (phase 11; Claude Code 2.1.309 checks it beside
/// `fileCheckpointingEnabled`). Codex 0.163 removed its own, and Pi has
/// none.
const NO_HARNESS_CHECKPOINTS: (&str, &str) = ("CLAUDE_CODE_DISABLE_FILE_CHECKPOINTING", "1");

const GIT_CONFIG_PARAMETERS: &str = "GIT_CONFIG_PARAMETERS";

/// `safe.bareRepository=explicit`, appended to the `GIT_CONFIG_PARAMETERS`
/// already `set`: git then opens a bare repository only through
/// `--git-dir` or `GIT_DIR`, never one it finds from the cwd, so a bare
/// repository committed into a checkout can't hand a Read only git read its
/// config (ADR 0121). An environment entry is command-line scope, which git
/// honours for this protected setting. Git reads these parameters after
/// `GIT_CONFIG_COUNT`'s entries and the last one wins, so neither undoes
/// it; and the name holds no `KEY`, which Codex's shell environment policy
/// may strip (a count left without its `GIT_CONFIG_KEY_0` fails every git
/// command).
fn explicit_bare_repositories(set: Option<&str>) -> (OsString, Option<OsString>) {
    const ENTRY: &str = "'safe.bareRepository'='explicit'";
    let value = match set {
        Some(set) if !set.trim().is_empty() => format!("{set} {ENTRY}"),
        _ => ENTRY.to_owned(),
    };
    (
        OsString::from(GIT_CONFIG_PARAMETERS),
        Some(OsString::from(value)),
    )
}

/// The settings `workspace`'s Session starts its Harness with.
///
/// Every call goes through the gate (phase 11, ADR 0121), and a Codex whose
/// hook can't run doesn't start, as Codex would run the call (ADR 0299). It
/// asks for the thinking text, which the timeline's thinking lines open to,
/// and puts the control layer's environment last, over every layer (phase 12).
///
/// # Errors
///
/// `unknown_workspace`, or `no_live_workspace` for one without a
/// worktree.
pub(crate) fn settings(
    shared: &Shared,
    workspace: WorkspaceId,
    launch: Launch,
) -> Result<SpawnSettings, Failure> {
    let (worktree, own) = workspace_vars(shared, workspace, launch.worktree)?;
    let caller = launch.control;
    let layers = settings::workspace_layers(shared, workspace)?;
    let variables = plain_variables(&layers);
    let git_configs = variables
        .get(GIT_CONFIG_PARAMETERS)
        .cloned()
        .or_else(|| std::env::var(GIT_CONFIG_PARAMETERS).ok());
    let mut environment = environment(std::env::vars_os().map(|(name, _)| name), variables, own);
    let (name, value) = NO_HARNESS_CHECKPOINTS;
    environment.push((OsString::from(name), Some(OsString::from(value))));
    environment.push(explicit_bare_repositories(git_configs.as_deref()));
    let settings = SpawnSettings {
        native_memory: !crate::memory::on(shared)?,
        permission_mode: Some(PermissionMode::Default),
        settings: Some(ASK_RULES.to_owned()),
        model: launch.model,
        effort: launch.thinking,
        thinking_text: true,
        contributor_mode: super::contributor_mode(shared, Some(&layers)),
        environment,
        setting_sources: setting_sources(workspace),
        additional_directories: launch.linked,
        gate_tool_calls: true,
        gate_fails_closed: true,
        gate_shell: true,
        ..SpawnSettings::new(worktree)
    };
    Ok(crate::control::launch::decorate(
        shared, workspace, caller, settings,
    ))
}

/// Returns the plain variables of `layers`, lowest first as the settings pane
/// shows them: the defaults in `config.json`, `repositoryDefaults`, the last
/// matching rule, the personal layer, the committed one. Terminals, scripts
/// and Sessions all start from it.
pub(crate) fn plain_variables(layers: &LayerData) -> BTreeMap<String, String> {
    plain_variable_layers(layers)
        .flat_map(Clone::clone)
        .collect()
}

/// Returns the plain-variable maps in `layers`, lowest first, before any
/// higher layer can replace a Contributor mode opt-out.
pub(super) fn plain_variable_layers(
    layers: &LayerData,
) -> impl Iterator<Item = &BTreeMap<String, String>> {
    let config = &layers.config;
    let rule = config.rule_value(&layers.project_path, |settings| {
        settings.environment_variables.as_ref()
    });
    [
        Some(&config.environment),
        config.repository_defaults.environment_variables.as_ref(),
        rule,
        layers.personal.environment_variables.as_ref(),
        layers.committed.environment_variables.as_ref(),
    ]
    .into_iter()
    .flatten()
}

/// Which of Claude Code's setting sources a Session loads (ADR 0104): all
/// of them, as an interactive `claude` does. The hook the app may narrow
/// later.
const fn setting_sources(workspace: WorkspaceId) -> Option<Vec<SettingSource>> {
    let _ = workspace;
    None
}

/// The live Workspace's worktree, or its live Child worktree `worktree`
/// names, and the variables its processes get. In a child the path
/// variables name the child and [`ROOT_WORKTREE`] names the root.
///
/// # Errors
///
/// `unknown_workspace`, `no_live_workspace`, `workspace_busy`, or
/// `worktree_not_found` for a child that isn't live (merged, discarded, or
/// its folder gone).
pub(crate) fn workspace_vars(
    shared: &Shared,
    workspace: WorkspaceId,
    worktree: Option<WorktreeId>,
) -> Result<(PathBuf, Vars), Failure> {
    let root = crate::root::current(shared);
    let (name, base, port, folder, live_child) = {
        let records = shared.state.records();
        let entry = records
            .workspaces
            .get(&workspace)
            .ok_or(Failure::UnknownWorkspace { workspace })?;
        if entry.workspace.lifecycle != ensemblr_core::Lifecycle::Live
            || entry.work == WorkState::Missing
        {
            return Err(Failure::NoLiveWorkspace);
        }
        // Archiving stops its Harnesses; none may start again in a worktree
        // that is going (ADR 0154).
        if matches!(entry.work, WorkState::Archiving | WorkState::Deleting) {
            return Err(Failure::WorkspaceBusy { workspace });
        }
        let live_child =
            worktree.is_none_or(|id| entry.workspace.live_children().any(|child| child.id == id));
        (
            entry.workspace.name.as_str().to_owned(),
            entry
                .workspace
                .base
                .as_ref()
                .map(|base| base.as_str().to_owned()),
            entry.place.port,
            entry.place.path.clone(),
            live_child,
        )
    };
    let path = match worktree {
        None => folder.clone(),
        Some(_) if !live_child => return Err(Failure::WorktreeNotFound),
        Some(id) => crate::workspaces::children::path(shared, workspace, id)
            .ok_or(Failure::WorktreeNotFound)?,
    };
    let vars = WorkspaceVars {
        name: &name,
        path: &path,
        root: &root,
        default_branch: base.as_deref(),
        port,
    };
    let mut env = workspace_env(&vars);
    if worktree.is_some() {
        env.push((ROOT_WORKTREE, folder.into_os_string()));
    }
    Ok((path, env))
}

/// The environment entries a Harness gets, applied in order: every
/// `inherited` `ENSEMBLR_*` and AppImage runtime variables removed, then the user's and the repository's
/// `variables`, then the Workspace's `own`. An `ENSEMBLR_*` among
/// `variables` is dropped: only the daemon sets those, and a control
/// variable a layer sets is logged as dropped (phase 12), never its value.
fn environment(
    inherited: impl Iterator<Item = OsString>,
    variables: BTreeMap<String, String>,
    own: Vars,
) -> Vec<(OsString, Option<OsString>)> {
    let removed = inherited
        .filter(|name| is_scrubbed(name))
        .map(|name| (name, None));
    let set = variables
        .into_iter()
        .filter(|(name, _)| {
            if name.starts_with(CONTROL_PREFIX) {
                tracing::warn!(
                    variable = name.as_str(),
                    "a settings layer sets a control variable, which only the daemon sets: it is dropped"
                );
            }
            !is_inherited_ensemblr(OsStr::new(name))
        })
        .map(|(name, value)| (OsString::from(name), Some(OsString::from(value))));
    let own = own
        .into_iter()
        .map(|(name, value)| (OsString::from(name), Some(value)));
    removed.chain(set).chain(own).collect()
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;
    use std::ffi::OsString;

    use std::path::PathBuf;

    use super::{ASK_RULES, environment, explicit_bare_repositories, plain_variables};
    use crate::settings::LayerData;

    #[test]
    fn the_shell_is_gated_and_not_in_the_ask_rules() {
        let rules: serde_json::Value = serde_json::from_str(ASK_RULES).unwrap();

        let asked = rules["permissions"]["ask"].as_array().unwrap();
        assert!(asked.iter().all(|tool| tool != "Bash"));
        assert!(asked.iter().any(|tool| tool == "Write"));
    }

    #[test]
    fn bare_repositories_open_only_when_named_after_the_configs_already_set() {
        let set = "'safe.bareRepository'='all'";
        let (name, value) = explicit_bare_repositories(Some(set));
        assert_eq!(name, OsString::from("GIT_CONFIG_PARAMETERS"));
        assert_eq!(
            explicit_bare_repositories(Some(" ")).1,
            Some(OsString::from("'safe.bareRepository'='explicit'"))
        );
        // A conflicting counted entry and parameter come before it in git.
        let output = std::process::Command::new("git")
            .args(["config", "--get", "safe.bareRepository"])
            .env("GIT_CONFIG_COUNT", "1")
            .env("GIT_CONFIG_KEY_0", "safe.bareRepository")
            .env("GIT_CONFIG_VALUE_0", "all")
            .env(&name, value.unwrap())
            .output()
            .unwrap();
        assert_eq!(String::from_utf8_lossy(&output.stdout).trim(), "explicit");
    }

    #[test]
    fn inherited_ensemblr_variables_go_and_the_workspaces_own_come_last() {
        let inherited = ["PATH", "ENSEMBLR_CONTROL_TOKEN", "ENSEMBLR_DIRS"].map(OsString::from);
        let variables = BTreeMap::from([
            ("RUST_LOG".to_owned(), "debug".to_owned()),
            ("ENSEMBLR_PORT".to_owned(), "1".to_owned()),
            (
                "ENSEMBLR_CONTROL_URL".to_owned(),
                "http://127.0.0.1:9".to_owned(),
            ),
        ]);
        let own = vec![("ENSEMBLR_PORT", OsString::from("4000"))];

        let entries = environment(inherited.into_iter(), variables, own);

        let os = |text: &str| OsString::from(text);
        assert_eq!(
            entries,
            [
                (os("ENSEMBLR_CONTROL_TOKEN"), None),
                (os("ENSEMBLR_DIRS"), None),
                (os("RUST_LOG"), Some(os("debug"))),
                (os("ENSEMBLR_PORT"), Some(os("4000"))),
            ]
        );
    }

    #[test]
    fn the_appimage_runtimes_variables_never_reach_a_harness() {
        let inherited =
            ["ARGV0", "APPIMAGE", "APPDIR", "OWD", "NO_CLEANUP", "PATH"].map(OsString::from);
        let entries = environment(inherited.into_iter(), BTreeMap::new(), Vec::new());
        let removed: Vec<_> = entries
            .iter()
            .map(|(name, value)| (name.to_str().unwrap(), value.is_none()))
            .collect();
        assert_eq!(
            removed,
            [
                ("ARGV0", true),
                ("APPIMAGE", true),
                ("APPDIR", true),
                ("OWD", true),
                ("NO_CLEANUP", true)
            ]
        );
    }

    #[test]
    fn plain_variables_merge_the_layers_in_the_order_the_settings_pane_shows() {
        let vars = |pairs: &[(&str, &str)]| {
            Some(
                pairs
                    .iter()
                    .map(|(name, value)| ((*name).to_owned(), (*value).to_owned()))
                    .collect::<BTreeMap<_, _>>(),
            )
        };
        let mut layers = LayerData {
            committed: ensemblr_core::settings::RepoSettings::default(),
            personal: ensemblr_core::layers::PersonalSettings::default(),
            config: ensemblr_core::config::UserConfig::default(),
            project_path: PathBuf::from("/repos/api"),
        };
        layers.config.environment = BTreeMap::from([("APP".to_owned(), "app".to_owned())]);
        layers.config.repository_defaults.environment_variables = vars(&[
            ("ONLY_DEFAULT", "d"),
            ("RULED", "default"),
            ("APP", "default"),
        ]);
        layers
            .config
            .repository_rules
            .push(ensemblr_core::config::RepoRule {
                matches: ensemblr_core::config::RuleMatch::All,
                settings: ensemblr_core::config::RepoLayer {
                    environment_variables: vars(&[("ONLY_RULE", "r"), ("RULED", "rule")]),
                    ..Default::default()
                },
            });
        layers.committed.environment_variables =
            vars(&[("COMMITTED", "c"), ("RULED", "committed")]);

        let variables = plain_variables(&layers);

        assert_eq!(
            variables,
            BTreeMap::from(
                [
                    ("APP", "default"),
                    ("ONLY_DEFAULT", "d"),
                    ("ONLY_RULE", "r"),
                    ("COMMITTED", "c"),
                    ("RULED", "committed"),
                ]
                .map(|(name, value)| (name.to_owned(), value.to_owned()))
            )
        );
    }
}
