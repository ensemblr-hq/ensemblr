//! The terminals' environment and the login-shell `PATH` rule, with a fake
//! login shell that counts its runs, and the compute queue's seam. The
//! service itself is tested through the daemon in `tests/it/terminals.rs`.

use std::collections::BTreeMap;
use std::ffi::{OsStr, OsString};
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};

use ensemblr_core::env::{DEFAULT_BRANCH, PORT, WORKSPACE_NAME};
use ensemblr_core::terminal::TerminalKind;
use ensemblr_terminal::Program;

use super::admit;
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

/// Setup and Run each count once until their PTY has settled.
#[tokio::test]
async fn setup_and_run_count_towards_restart() {
    use ensemblr_core::settings::{RunIcon, RunScript, Scripts};
    use ensemblr_protocol::StartTerminal;

    let fixture = crate::control::ops::workspace::tests::fixture::Fixture::new().await;
    let shared = &fixture.shared;
    let scripts = Scripts {
        setup: Some("exec sleep 30".into()),
        run: vec![RunScript {
            name: "fixture".into(),
            command: "exec sleep 30".into(),
            icon: RunIcon::default(),
            default: true,
            available_in: None,
        }],
        ..Scripts::default()
    };
    crate::settings::write_scripts(shared, fixture.workspace, &scripts)
        .await
        .unwrap();
    assert_eq!(super::interrupted_by_restart(shared), 0);
    for (count, request) in [
        StartTerminal::Setup,
        StartTerminal::Run {
            script: None,
            restart: false,
        },
    ]
    .into_iter()
    .enumerate()
    {
        super::start(shared, fixture.workspace, request)
            .await
            .unwrap();
        assert_eq!(super::interrupted_by_restart(shared), count + 1);
    }
    super::stopping(shared);
    assert_eq!(super::interrupted_by_restart(shared), 0);
    shared.close();
}

/// A start refused because an update is installing says so.
#[tokio::test]
async fn a_start_while_an_update_installs_names_the_update() {
    use ensemblr_protocol::{Failure, StartTerminal, UpdateState};
    use ensemblr_update::daemon::InstallAction;

    let fixture = crate::control::ops::workspace::tests::fixture::Fixture::new().await;
    let shared = &fixture.shared;
    shared.updates.set_enabled(true);
    shared.updates.set_state_for_test(UpdateState::Ready {
        version: "0.3.1".into(),
    });
    let restart = InstallAction::Restart {
        approved: 0,
        desktop: None,
    };
    assert_eq!(
        shared.updates.reserve_for_test("0.3.1", restart, || 0),
        Ok(true)
    );

    let refused = super::start(shared, fixture.workspace, StartTerminal::Shell).await;

    assert!(
        matches!(refused, Err(Failure::UpdateInProgress)),
        "{refused:?}"
    );
    shared.close();
}

/// Dock work counts after Return even while the shell still owns the foreground.
#[tokio::test]
async fn a_submitted_dock_line_counts_before_it_runs() {
    use std::sync::Arc;
    use std::time::Duration;

    use ensemblr_core::terminal::{GridSize, Input, Key, Mods, Redactor, TerminalId};
    use ensemblr_protocol::TerminalOp;
    use ensemblr_terminal::{SpawnSpec, Terminal};

    let fixture = crate::control::ops::workspace::tests::fixture::Fixture::new().await;
    let shared = &fixture.shared;
    let terminal = TerminalId::from_uuid(uuid::Uuid::now_v7());
    let handle = Terminal::spawn(
        SpawnSpec {
            id: terminal,
            program: Program::Script {
                shell: "/bin/sh".into(),
                command: "IFS= read -r line; IFS= read -r next".into(),
            },
            cwd: fixture.worktree.clone(),
            env: Vec::new(),
            size: GridSize::DEFAULT,
            scrollback_bytes: 4096,
            read_only: false,
            detect_port: false,
            history: None,
            redactor: Redactor::none(),
        },
        Arc::new(|_, _| {}),
    )
    .unwrap();
    super::lock(&shared.terminals.registry).insert(
        terminal,
        super::registry::Entry {
            workspace: fixture.workspace,
            worktree: None,
            kind: TerminalKind::Shell { ordinal: 1 },
            terminal: handle,
            restored: false,
            permit: None,
        },
    );
    let input = |input| super::ops::run(shared, terminal, TerminalOp::Input { input }).unwrap();
    input(Input::Text("queued command".into()));
    assert_eq!(super::interrupted_by_restart(shared), 0);
    input(Input::Key {
        key: Key::Enter,
        mods: Mods::default(),
    });
    assert_eq!(super::interrupted_by_restart(shared), 1);
    tokio::time::timeout(Duration::from_secs(6), async {
        while super::interrupted_by_restart(shared) != 0 {
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
    })
    .await
    .expect("a submitted line must expire");
    input(Input::Text("finish\r".into()));
    super::stopping(shared);
    shared.close();
}

#[test]
fn a_terminal_gets_the_reserved_variables_and_none_of_the_daemons_own() {
    let env = build(
        &BTreeMap::new(),
        Some("/login/bin".into()),
        OsStr::new("/daemon/bin"),
        &[],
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

    let env = build(&variables, None, OsStr::new("/daemon/bin"), &[], reserved());

    assert_eq!(value(&env, "PORT_HINT"), Some(OsStr::new("1")));
    assert_eq!(value(&env, PORT), Some(OsStr::new("41007")));
    assert_eq!(value(&env, "PATH"), Some(OsStr::new("/daemon/bin")));
}

#[test]
fn a_terminal_gets_the_login_shells_ssh_agent_unless_a_layer_names_one() {
    let agent: Vec<Var> = vec![
        ("SSH_AUTH_SOCK".into(), Some("/agent.sock".into())),
        ("SSH_AGENT_PID".into(), None),
    ];
    let named = BTreeMap::from([("SSH_AUTH_SOCK".to_owned(), "/mine.sock".to_owned())]);

    let env = build(
        &BTreeMap::new(),
        None,
        OsStr::new("/daemon/bin"),
        &agent,
        reserved(),
    );
    let overridden = build(&named, None, OsStr::new("/daemon/bin"), &agent, reserved());

    assert_eq!(
        value(&env, "SSH_AUTH_SOCK"),
        Some(OsStr::new("/agent.sock"))
    );
    assert!(removed(&env, "SSH_AGENT_PID"));
    assert_eq!(
        value(&overridden, "SSH_AUTH_SOCK"),
        Some(OsStr::new("/mine.sock"))
    );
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
    let env = build(&set, login, OsStr::new("/daemon/bin"), &[], reserved());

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

#[tokio::test]
async fn a_login_path_that_was_missed_is_asked_for_again_and_a_found_one_kept() {
    let root = tempfile::tempdir().unwrap();
    let shell = root.path().join("shell");
    let runs_file = root.path().join("runs");
    // The first run prints no markers; later runs print the PATH.
    let body = format!(
        "#!/bin/sh\nif [ ! -e '{r}' ]; then echo run >> '{r}'; exit 0; fi\necho run >> '{r}'\nprintf '%s\\n' __CONCIERGE_LOGIN_PATH__ /from/login/bin __CONCIERGE_LOGIN_PATH__\n",
        r = runs_file.display()
    );
    fs::write(&shell, body).unwrap();
    fs::set_permissions(&shell, fs::Permissions::from_mode(0o755)).unwrap();
    let paths = LoginPaths::default();

    let first = paths.get(&shell, root.path()).await;
    let second = paths.get(&shell, root.path()).await;
    let third = paths.get(&shell, root.path()).await;

    assert_eq!(first, None);
    assert_eq!(second.as_deref(), Some(OsStr::new("/from/login/bin")));
    assert_eq!(third, second);
    assert_eq!(runs(&runs_file), 2);
}

#[tokio::test]
async fn starts_that_come_together_share_one_missed_login_path() {
    let root = tempfile::tempdir().unwrap();
    let shell = root.path().join("shell");
    let runs_file = root.path().join("runs");
    // Slow enough for the second start to come while the first asks, and
    // no markers: a miss.
    let body = format!(
        "#!/bin/sh\necho run >> '{}'\nsleep 0.3\n",
        runs_file.display()
    );
    fs::write(&shell, body).unwrap();
    fs::set_permissions(&shell, fs::Permissions::from_mode(0o755)).unwrap();
    let paths = LoginPaths::default();

    let (first, second) = tokio::join!(
        paths.get(&shell, root.path()),
        paths.get(&shell, root.path())
    );

    assert_eq!((first, second), (None, None));
    assert_eq!(runs(&runs_file), 1);
}

#[tokio::test]
async fn a_forgotten_worktrees_login_path_is_asked_for_again() {
    let root = tempfile::tempdir().unwrap();
    let (shell, counted) = counting_shell(root.path());
    let paths = LoginPaths::default();

    drop(paths.get(&shell, root.path()).await);
    paths.forget(root.path());
    drop(paths.get(&shell, root.path()).await);

    assert_eq!(runs(&counted), 2);
}

#[tokio::test]
async fn a_heavy_script_holds_a_slot_of_the_compute_queue_and_nothing_else_does() {
    let top = tempfile::tempdir().unwrap();
    let shared = crate::shared::Shared::open(crate::config::Config {
        harnesses: false,
        ..crate::config::Config::new(ensemblr_core::paths::Places::under(
            &top.path().join("dirs"),
        ))
        .without_file_watching()
    })
    .unwrap();
    let run = TerminalKind::Run {
        script: "check".to_owned(),
    };
    let script = |command: &str| Program::Script {
        shell: "/bin/sh".into(),
        command: command.to_owned(),
    };
    let shell = Program::LoginShell {
        shell: "/bin/sh".into(),
    };

    let heavy = admit(&shared, &run, &script("cargo test"));
    let light = admit(&shared, &run, &script("ls -la"));
    let typed = admit(&shared, &TerminalKind::Shell { ordinal: 1 }, &shell);

    assert!(heavy.slot.is_some(), "cargo test is heavy");
    assert!(light.slot.is_none() && typed.slot.is_none());
    shared.close();
}
