//! The environment of everything a Workspace's terminals start, and of
//! its archive script (Ensemblr 0.2's terminals guide; ADR 0106, 0114).
//! Over the daemon's own, later winning:
//!
//! 1. every inherited `ENSEMBLR_*` goes, and so do the variables phase 4's
//!    `spawn::command` adds for the daemon's own git and gh, which would
//!    stop a script's `git` asking for a password; the login shell's SSH
//!    agent comes in instead of the daemon's, as `spawn::command` gives it;
//! 2. Infisical's values for the Workspace's Secrets link, resolved live
//!    as the process launches (phase 14); then `config.json`'s
//!    `environment`, its repository rules' or defaults'
//!    `environmentVariables`, then the Project's personal ones; then the
//!    Secret rows, the app's, the repository's and the Workspace's (phase
//!    15's env files will go below Infisical). Every secret value goes into
//!    the redaction set its output is scrubbed with;
//! 3. `PATH`: a layer's, even an empty one, else the worktree's login-shell
//!    `PATH`, else the daemon's, with `~/.local/bin` last on either;
//! 4. `TERM`, `COLORTERM`, and a UTF-8 `LANG` when no locale is set;
//! 5. the five reserved variables, which no layer can set.

use std::collections::BTreeMap;
use std::ffi::{OsStr, OsString};
use std::future::Future;
use std::path::{Path, PathBuf};

use ensemblr_core::env::{DEFAULT_BRANCH, is_inherited_ensemblr, is_scrubbed};
use ensemblr_core::settings::RepoSettings;
use ensemblr_core::{ProjectId, WorkspaceId, WorktreeId};
use ensemblr_protocol::Failure;

use super::login_path;
use crate::integrations::secrets::{self, Layers};
use crate::settings;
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
    environment_in(shared, workspace, None).await.ok()
}

/// [`environment`] for a process in the Child worktree `worktree` names
/// (`None`: the root): its folder, with the path variables naming the
/// child and `ENSEMBLR_ROOT_WORKTREE` the root (ADR 0205).
///
/// # Errors
///
/// `unknown_workspace`, or `worktree_not_found` for a child that isn't live.
pub(crate) async fn environment_in(
    shared: &Shared,
    workspace: WorkspaceId,
    worktree: Option<WorktreeId>,
) -> Result<(PathBuf, Vec<Var>), Failure> {
    let unknown = || Failure::UnknownWorkspace { workspace };
    let (worktree, reserved) = match worktree {
        None => workspaces::environment(shared, workspace).ok_or_else(unknown)?,
        Some(_) => crate::sessions::launch::workspace_vars(shared, workspace, worktree)?,
    };
    let layers = settings::workspace_layers(shared, workspace).map_err(|_| unknown())?;
    let secrets = secrets::for_process(shared, workspace).await;
    let variables = layered(secrets, crate::sessions::launch::plain_variables(&layers));
    // `~/.local/bin` last, so what the Installs put there is found whether or
    // not the login shell's startup files list it (ADR 0199).
    let home = &shared.config.harness_homes.home;
    let login = unless_set(&variables, || login_path::get(shared, &worktree))
        .await
        .map(|path| ensemblr_harness::with_local_bin(&path, home));
    let fallback = ensemblr_harness::with_local_bin(&shared.config.path, home);
    let agent = shared.config.ssh_agent.get().map_or(&[][..], Vec::as_slice);
    let env = build(&variables, login, &fallback, agent, reserved);
    Ok((worktree, env))
}

/// The environment of an automation run and the secrets in it.
#[derive(Debug)]
pub(crate) struct ProjectEnvironment {
    /// The variables to set and remove, the five reserved ones left out:
    /// a run belongs to no Workspace.
    pub(crate) env: Vec<Var>,
    /// The secret layers' values, for the run's redactor.
    pub(crate) secrets: Layers,
}

/// The environment of an automation run of `project` in `checkout`: what a
/// Workspace's processes get ([`environment_in`]) with the Project's Secret
/// rows and Secrets link and no Workspace layer. `committed` stands for a
/// worktree's settings: the settings blob at the revision the checkout was
/// verified at, one parse that the run's variables, its `[infisical]` under
/// ADR 0175's distrust and everything else it reads share; the checkout's
/// working tree, which a run may have edited, is never read. `mark` is the
/// run's agent mark, which the login shell that probes `PATH` carries too.
///
/// # Errors
///
/// `unknown_project` when the Project is gone.
pub(crate) async fn project_environment(
    shared: &Shared,
    project: ProjectId,
    checkout: &Path,
    committed: RepoSettings,
    mark: &Var,
) -> Result<ProjectEnvironment, Failure> {
    let infisical = committed.infisical.clone();
    let layers = settings::layer_data(shared, project, committed)?;
    let secrets = secrets::for_project_process(shared, project, infisical).await;
    let variables = layered(
        Layers {
            infisical: secrets.infisical.clone(),
            rows: secrets.rows.clone(),
        },
        crate::sessions::launch::plain_variables(&layers),
    );
    let home = &shared.config.harness_homes.home;
    let probe: Vec<(OsString, OsString)> = mark
        .1
        .iter()
        .map(|value| (mark.0.clone(), value.clone()))
        .collect();
    let login = unless_set(&variables, || {
        login_path::get_with(shared, checkout, &probe)
    })
    .await
    .map(|path| ensemblr_harness::with_local_bin(&path, home));
    let fallback = ensemblr_harness::with_local_bin(&shared.config.path, home);
    let agent = shared.config.ssh_agent.get().map_or(&[][..], Vec::as_slice);
    let env = build(&variables, login, &fallback, agent, Vec::new());
    Ok(ProjectEnvironment { env, secrets })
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

/// `plain` between the secret layers: Infisical's below, the Secret rows
/// above (G11's order). Skips secret names and values with NUL bytes,
/// which a process environment cannot carry.
fn layered(secrets: Layers, plain: BTreeMap<String, String>) -> BTreeMap<String, String> {
    let text = |(name, value): (String, ensemblr_secrets::Secret)| {
        let value = value.as_str()?;
        if name.contains('\0') || value.contains('\0') {
            tracing::warn!(%name, "skipping an environment variable that contains a NUL byte");
            return None;
        }
        Some((name, value.to_owned()))
    };
    let mut variables: BTreeMap<String, String> =
        secrets.infisical.into_iter().filter_map(text).collect();
    variables.extend(plain);
    variables.extend(secrets.rows.into_iter().filter_map(text));
    variables
}

/// The environment from `variables`, the worktree's `login_path`, the
/// daemon's `fallback` `PATH`, the login shell's SSH `agent` and the
/// `reserved` variables.
pub(super) fn build(
    variables: &BTreeMap<String, String>,
    login_path: Option<OsString>,
    fallback: &OsStr,
    agent: &[Var],
    reserved: Vec<(&'static str, OsString)>,
) -> Vec<Var> {
    let inherited = std::env::vars_os()
        .filter(|(name, _)| is_scrubbed(name))
        .map(|(name, _)| (name, None));
    let daemon_only = spawn::QUIET
        .iter()
        .map(|(name, _)| (OsString::from(name), None));
    let layered = variables
        .iter()
        .filter(|(name, _)| !is_inherited_ensemblr(OsStr::new(name.as_str())))
        .map(|(name, value)| (OsString::from(name), Some(OsString::from(value))));
    let mut env: Vec<Var> = inherited
        .chain(daemon_only)
        .chain(agent.iter().cloned())
        .chain(layered)
        .collect();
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

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use ensemblr_secrets::Secret;

    use super::layered;
    use crate::integrations::secrets::Layers;

    /// A NUL in a secret name or value drops only the offending entry.
    #[test]
    fn nul_bytes_are_skipped_in_secret_layers() {
        let secret = |name: &str, value: &str| (name.to_owned(), Secret::from(value.to_owned()));
        let secrets = Layers {
            infisical: vec![secret("BAD_VALUE", "A\0B"), secret("GOOD", "i")],
            rows: vec![secret("BAD\0NAME", "row")],
        };

        assert_eq!(
            layered(secrets, BTreeMap::new()),
            BTreeMap::from([("GOOD".to_owned(), "i".to_owned())])
        );
    }

    #[test]
    fn infisical_is_below_the_plain_rows_and_the_secret_rows_above() {
        let secret = |name: &str, value: &str| (name.to_owned(), Secret::from(value.to_owned()));
        let secrets = Layers {
            infisical: vec![secret("SHARED", "infisical"), secret("ONLY_INFISICAL", "i")],
            rows: vec![secret("SHARED_ROW", "row")],
        };
        let plain = BTreeMap::from([
            ("SHARED".to_owned(), "plain".to_owned()),
            ("SHARED_ROW".to_owned(), "plain".to_owned()),
        ]);

        let variables = layered(secrets, plain);

        assert_eq!(variables["SHARED"], "plain");
        assert_eq!(variables["SHARED_ROW"], "row");
        assert_eq!(variables["ONLY_INFISICAL"], "i");
    }
}
