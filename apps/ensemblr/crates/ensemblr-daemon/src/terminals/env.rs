//! The environment of everything a Workspace's terminals start, and of
//! its archive script (Ensemblr 0.2's terminals guide; ADR 0106, 0114).
//! Over the daemon's own, later winning:
//!
//! 1. every inherited `ENSEMBLR_*` goes, and so do the variables phase 4's
//!    `spawn::command` adds for the daemon's own git and gh, which would
//!    stop a script's `git` asking for a password;
//! 2. `config.json`'s `environment`, its repository rules' or defaults'
//!    `environmentVariables`, then the Project's personal ones (phase 14
//!    puts env files and Infisical below, secrets above);
//! 3. `PATH`: a layer's, even an empty one, else the worktree's login-shell
//!    `PATH`, else the daemon's;
//! 4. `TERM`, `COLORTERM`, and a UTF-8 `LANG` when no locale is set;
//! 5. the five reserved variables, which no layer can set.

use std::collections::BTreeMap;
use std::ffi::{OsStr, OsString};
use std::future::Future;
use std::path::PathBuf;

use ensemblr_core::WorkspaceId;
use ensemblr_core::env::{DEFAULT_BRANCH, is_inherited_ensemblr};

use super::login_path;
use crate::settings::{self, LayerData};
use crate::shared::Shared;
use crate::{spawn, workspaces};

/// The locale a terminal gets when none is set.
#[cfg(target_os = "macos")]
const LANG: &str = "en_US.UTF-8";
#[cfg(not(target_os = "macos"))]
const LANG: &str = "C.UTF-8";

/// The variables that say a locale.
const LOCALE: [&str; 3] = ["LC_ALL", "LC_CTYPE", "LANG"];

/// One variable: `Some` sets it, `None` removes it.
pub(crate) type Var = (OsString, Option<OsString>);

/// `workspace`'s worktree and the environment its terminals get. Waits,
/// the first time for a worktree, for its login shell's `PATH`.
pub(crate) async fn environment(
    shared: &Shared,
    workspace: WorkspaceId,
) -> Option<(PathBuf, Vec<Var>)> {
    let (worktree, reserved) = workspaces::environment(shared, workspace)?;
    let layers = settings::workspace_layers(shared, workspace).ok()?;
    let variables = variables(&layers);
    let login = unless_set(&variables, || login_path::get(shared, &worktree)).await;
    let env = build(&variables, login, &shared.config.path, reserved);
    Some((worktree, env))
}

/// What `ask` answers, asked only when no layer sets `PATH`, even empty:
/// a `PATH` the user set wins, and the login shell never starts for it.
pub(super) async fn unless_set<F: Future<Output = Option<OsString>>>(
    variables: &BTreeMap<String, String>,
    ask: impl FnOnce() -> F,
) -> Option<OsString> {
    if variables.contains_key("PATH") {
        None
    } else {
        ask().await
    }
}

/// The layers' variables, later layers winning.
fn variables(layers: &LayerData) -> BTreeMap<String, String> {
    let config = &layers.config;
    let user = config
        .repository_rules
        .iter()
        .rev()
        .filter(|rule| rule.applies_to(&layers.project_path))
        .find_map(|rule| rule.settings.environment_variables.as_ref())
        .or(config.repository_defaults.environment_variables.as_ref());
    let mut variables = config.environment.clone();
    for layer in [user, layers.personal.environment_variables.as_ref()]
        .into_iter()
        .flatten()
    {
        variables.extend(
            layer
                .iter()
                .map(|(name, value)| (name.clone(), value.clone())),
        );
    }
    variables
}

/// The environment from `variables`, the worktree's `login_path`, the
/// daemon's `fallback` `PATH` and the `reserved` variables.
pub(super) fn build(
    variables: &BTreeMap<String, String>,
    login_path: Option<OsString>,
    fallback: &OsStr,
    reserved: Vec<(&'static str, OsString)>,
) -> Vec<Var> {
    let inherited = std::env::vars_os()
        .filter(|(name, _)| is_inherited_ensemblr(name))
        .map(|(name, _)| (name, None));
    let daemon_only = spawn::QUIET
        .iter()
        .map(|(name, _)| (OsString::from(name), None));
    let layered = variables
        .iter()
        .filter(|(name, _)| !is_inherited_ensemblr(OsStr::new(name.as_str())))
        .map(|(name, value)| (OsString::from(name), Some(OsString::from(value))));
    let mut env: Vec<Var> = inherited.chain(daemon_only).chain(layered).collect();
    if !variables.contains_key("PATH") {
        let path = login_path.unwrap_or_else(|| fallback.to_owned());
        env.push(("PATH".into(), Some(path)));
    }
    env.push(("TERM".into(), Some("xterm-256color".into())));
    env.push(("COLORTERM".into(), Some("truecolor".into())));
    let has_locale = LOCALE.iter().any(|name| {
        variables.contains_key(*name)
            || std::env::var_os(name).is_some_and(|value| !value.is_empty())
    });
    if !has_locale {
        env.push(("LANG".into(), Some(LANG.into())));
    }
    if !reserved.iter().any(|(name, _)| *name == DEFAULT_BRANCH) {
        tracing::debug!("no Base branch is known; ENSEMBLR_DEFAULT_BRANCH is left unset");
        env.push((DEFAULT_BRANCH.into(), None));
    }
    env.extend(
        reserved
            .into_iter()
            .map(|(name, value)| (name.into(), Some(value))),
    );
    env
}
