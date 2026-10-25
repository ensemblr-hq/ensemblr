//! The terminals' environment and the login-shell `PATH` rule, with a fake
//! login shell that counts its runs. The service itself is tested through
//! the daemon in `tests/terminals.rs`.

use std::collections::BTreeMap;
use std::ffi::{OsStr, OsString};
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};

use ensemblr_core::env::{DEFAULT_BRANCH, PORT, WORKSPACE_NAME};

use super::env::{Var, build, unless_set};
use super::login_path::LoginPaths;

/// The value `env` leaves `name` with, if it sets it.
fn value<'a>(env: &'a [Var], name: &str) -> Option<&'a OsStr> {
    env.iter()
        .rev()
        .find(|(entry, _)| entry == name)
        .and_then(|(_, value)| value.as_deref())
}

/// Whether `env` leaves `name` unset.
fn removed(env: &[Var], name: &str) -> bool {
    env.iter()
        .rev()
        .find(|(entry, _)| entry == name)
        .is_some_and(|(_, value)| value.is_none())
}

fn reserved() -> Vec<(&'static str, OsString)> {
    vec![(WORKSPACE_NAME, "spruce".into()), (PORT, "41007".into())]
}

#[test]
fn a_terminal_gets_the_reserved_variables_and_none_of_the_daemons_own() {
    let env = build(
        &BTreeMap::new(),
        Some("/login/bin".into()),
        OsStr::new("/daemon/bin"),
        reserved(),
    );

    assert_eq!(value(&env, "PATH"), Some(OsStr::new("/login/bin")));
    assert!(removed(&env, "NO_COLOR"));
    assert!(removed(&env, "GIT_TERMINAL_PROMPT"));
    assert_eq!(value(&env, "TERM"), Some(OsStr::new("xterm-256color")));
    assert_eq!(value(&env, WORKSPACE_NAME), Some(OsStr::new("spruce")));
    assert!(removed(&env, DEFAULT_BRANCH));
}

#[test]
fn a_layer_sets_what_it_names_but_never_a_reserved_variable() {
    let variables = BTreeMap::from([
        ("PORT_HINT".to_owned(), "1".to_owned()),
        (PORT.to_owned(), "1".to_owned()),
    ]);

    let env = build(&variables, None, OsStr::new("/daemon/bin"), reserved());

    assert_eq!(value(&env, "PORT_HINT"), Some(OsStr::new("1")));
    assert_eq!(value(&env, PORT), Some(OsStr::new("41007")));
    assert_eq!(value(&env, "PATH"), Some(OsStr::new("/daemon/bin")));
}

/// A fake login shell in `root` that counts its runs and says its `PATH`
/// as `ensemblr_harness::login_path` asks.
fn counting_shell(root: &Path) -> (PathBuf, PathBuf) {
    let shell = root.join("shell");
    let runs = root.join("runs");
    let body = format!(
        "#!/bin/sh\necho run >> '{}'\nprintf '%s\\n' __CONCIERGE_LOGIN_PATH__ /from/login/bin __CONCIERGE_LOGIN_PATH__\n",
        runs.display()
    );
    fs::write(&shell, body).unwrap();
    fs::set_permissions(&shell, fs::Permissions::from_mode(0o755)).unwrap();
    (shell, runs)
}

fn runs(file: &Path) -> usize {
    fs::read_to_string(file).map_or(0, |runs| runs.lines().count())
}

#[tokio::test]
async fn a_path_in_any_layer_even_empty_keeps_the_login_shell_from_starting() {
    let root = tempfile::tempdir().unwrap();
    let (shell, counted) = counting_shell(root.path());
    let paths = LoginPaths::default();
    let set = BTreeMap::from([("PATH".to_owned(), String::new())]);

    let login = unless_set(&set, || paths.get(&shell, root.path())).await;
    let env = build(&set, login, OsStr::new("/daemon/bin"), reserved());

    assert_eq!(value(&env, "PATH"), Some(OsStr::new("")));
    assert_eq!(runs(&counted), 0);
}

#[tokio::test]
async fn a_worktrees_login_path_is_asked_for_once() {
    let root = tempfile::tempdir().unwrap();
    let (shell, counted) = counting_shell(root.path());
    let paths = LoginPaths::default();
    let none = BTreeMap::new();

    let first = unless_set(&none, || paths.get(&shell, root.path())).await;
    let again = unless_set(&none, || paths.get(&shell, root.path())).await;

    assert_eq!(first.as_deref(), Some(OsStr::new("/from/login/bin")));
    assert_eq!(again, first);
    assert_eq!(runs(&counted), 1);
}
