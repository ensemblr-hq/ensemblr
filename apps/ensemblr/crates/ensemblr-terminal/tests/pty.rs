//! Terminals on real PTYs, in temporary folders, with no inherited
//! `ENSEMBLR_*` variable. Generous deadlines, no fixed sleeps: macOS scans
//! a new executable on its first run.
#![expect(clippy::unwrap_used, reason = "a test fails on a broken fixture")]

use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

use ensemblr_core::terminal::{
    CellPx, GridSize, Input, MAX_PASTE, Mods, Redactor, Secret, TerminalId, TerminalState,
};
use ensemblr_terminal::{InputError, OnStatus, Program, SpawnError, SpawnSpec, StopHow, Terminal};

/// How long anything may take.
const PATIENCE: Duration = Duration::from_secs(20);

fn spec(cwd: &Path, program: Program, read_only: bool) -> SpawnSpec {
    let env = std::env::vars_os()
        .filter(|(name, _)| name.as_encoded_bytes().starts_with(b"ENSEMBLR_"))
        .map(|(name, _)| (name, None))
        .chain([(
            OsString::from("TERM"),
            Some(OsString::from("xterm-256color")),
        )])
        .collect();
    SpawnSpec {
        id: "0192f2a0-7c1e-7d3a-9b4e-1f2a3b4c5d6e"
            .parse::<TerminalId>()
            .unwrap(),
        program,
        cwd: cwd.to_owned(),
        env,
        size: GridSize::DEFAULT,
        scrollback_bytes: 1_000_000,
        read_only,
        detect_port: false,
        history: None,
        redactor: Redactor::none(),
    }
}

fn script(command: &str) -> Program {
    Program::Script {
        shell: PathBuf::from("/bin/sh"),
        command: command.to_owned(),
    }
}

fn quiet() -> OnStatus {
    Arc::new(|_, _| {})
}

/// Waits until `done` holds, or fails the test.
fn eventually(what: &str, mut done: impl FnMut() -> bool) {
    let deadline = Instant::now() + PATIENCE;
    while !done() {
        assert!(Instant::now() < deadline, "never: {what}");
        std::thread::yield_now();
        std::thread::sleep(Duration::from_millis(20));
    }
}

/// Whether process `pid` is still there.
fn alive(pid: i32) -> bool {
    rustix::process::Pid::from_raw(pid)
        .is_some_and(|pid| rustix::process::test_kill_process(pid).is_ok())
}

fn pid_in(file: &Path) -> i32 {
    let mut pid = None;
    eventually("the script writes its child's pid", || {
        pid = std::fs::read_to_string(file)
            .ok()
            .and_then(|text| text.trim().parse().ok());
        pid.is_some()
    });
    pid.unwrap()
}

#[test]
fn a_scripts_colours_and_exit_code_come_through() {
    let temp = tempfile::tempdir().unwrap();
    let program = script(r"printf '\033[31mred\033[0m\n'; exit 3");
    let terminal = Terminal::spawn(spec(temp.path(), program, true), quiet()).unwrap();

    assert!(terminal.wait(PATIENCE));

    assert_eq!(
        terminal.status().state,
        TerminalState::Exited {
            code: Some(3),
            signal: None
        }
    );
    assert!(
        terminal.text(true, 10).contains("\x1b[0;31mred"),
        "{:?}",
        terminal.text(true, 10)
    );
}

#[test]
fn a_resize_reaches_the_program() {
    let temp = tempfile::tempdir().unwrap();
    let program =
        script(r"trap 'stty size' WINCH; echo ready; while :; do sleep 1 & wait $!; done");
    let terminal = Terminal::spawn(spec(temp.path(), program, true), quiet()).unwrap();
    eventually("the script is ready", || {
        terminal.text(false, 5).contains("ready")
    });

    terminal.resize(
        GridSize {
            cols: 100,
            rows: 40,
        },
        CellPx::default(),
    );

    eventually("the script sees 40 100", || {
        terminal.text(false, 5).contains("40 100")
    });
    terminal.stop(StopHow::Term);
    assert!(terminal.wait(PATIENCE));
}

#[test]
fn a_background_process_holding_the_pty_doesnt_keep_a_script_running() {
    let temp = tempfile::tempdir().unwrap();
    let pid_file = temp.path().join("pid");
    let ready_file = temp.path().join("ready");
    // The job ignores the hangup the shell's exit sends its group, so it
    // stays and holds the PTY whatever the timing.
    let program = script(&format!(
        "(trap '' HUP; : > '{}'; exec sleep 60) & child=$!; \
         while [ ! -f '{}' ]; do :; done; echo \"$child\" > '{}'; exit 0",
        ready_file.display(),
        ready_file.display(),
        pid_file.display()
    ));
    let terminal = Terminal::spawn(spec(temp.path(), program, true), quiet()).unwrap();

    assert!(terminal.wait(PATIENCE));
    assert_eq!(
        terminal.status().state,
        TerminalState::Exited {
            code: Some(0),
            signal: None
        }
    );
    let sleeper = pid_in(&pid_file);
    assert!(alive(sleeper));

    terminal.stop(StopHow::Term);
    if cfg!(target_os = "macos") {
        // macOS revokes the PTY as the shell, its session leader, exits, so
        // the job holds nothing and stop leaves it be.
        if let Some(pid) = rustix::process::Pid::from_raw(sleeper) {
            let _gone = rustix::process::kill_process(pid, rustix::process::Signal::KILL);
        }
    } else {
        eventually("stop ends what the script left", || !alive(sleeper));
    }
}

#[test]
fn stopping_a_terminal_ends_its_whole_process_group() {
    let temp = tempfile::tempdir().unwrap();
    let pid_file = temp.path().join("pid");
    let program = script(&format!(
        "sleep 100 & echo $! > '{}'; wait",
        pid_file.display()
    ));
    let terminal = Terminal::spawn(spec(temp.path(), program, true), quiet()).unwrap();
    let sleeper = pid_in(&pid_file);

    terminal.stop(StopHow::Term);

    assert!(terminal.wait(PATIENCE));
    assert!(matches!(
        terminal.status().state,
        TerminalState::Exited {
            signal: Some(_),
            ..
        }
    ));
    eventually("the grandchild goes too", || !alive(sleeper));
    let mut exited = terminal.exited();
    assert_ne!(*exited.borrow_and_update(), TerminalState::Running);
}

#[test]
fn a_password_prompt_is_answered_once_with_its_echo_masked() {
    let temp = tempfile::tempdir().unwrap();
    let program = script(r#"printf 'Password: '; read -r x; echo "got:${#x}""#);
    let terminal = Terminal::spawn(spec(temp.path(), program, true), quiet()).unwrap();
    eventually("the prompt shows", || terminal.status().prompt.is_some());

    assert!(terminal.answer_prompt(Secret::new("hunter2".to_owned())));
    assert!(!terminal.answer_prompt(Secret::new("again".to_owned())));

    assert!(terminal.wait(PATIENCE));
    eventually("the answer is read", || {
        terminal.text(false, 5).contains("got:7")
    });
    let text = terminal.text(false, 5);
    assert!(!text.contains("hunter2"), "the echo shows: {text}");
    assert_eq!(terminal.status().prompt, None);
}

#[test]
fn a_script_takes_no_typing() {
    let temp = tempfile::tempdir().unwrap();
    let terminal = Terminal::spawn(spec(temp.path(), script("sleep 30"), true), quiet()).unwrap();

    assert_eq!(
        terminal.input(Input::Text("x".to_owned())),
        Err(InputError::ReadOnly)
    );
    terminal.stop(StopHow::Term);
    assert!(terminal.wait(PATIENCE));
    assert_eq!(
        terminal.input(Input::Text("x".to_owned())),
        Err(InputError::ReadOnly)
    );
}

#[test]
fn the_wheel_scrolls_a_script_that_left_mouse_reporting_on() {
    let temp = tempfile::tempdir().unwrap();
    let program = script(r"printf '\033[?1000h'; seq 1 200; echo ready; sleep 30");
    let terminal = Terminal::spawn(spec(temp.path(), program, true), quiet()).unwrap();
    eventually("the script is ready", || {
        terminal.text(false, 5).contains("ready")
    });
    let watcher = terminal.watch(GridSize::DEFAULT, CellPx::default(), Arc::new(|| {}));

    terminal.wheel(3, 0, 0, Mods::default());

    assert_eq!(watcher.take_frame().unwrap().scroll.offset, 3);
    terminal.stop(StopHow::Term);
    assert!(terminal.wait(PATIENCE));
}

#[test]
fn a_paste_over_the_limit_is_refused_whole() {
    let temp = tempfile::tempdir().unwrap();
    let shell = Program::LoginShell {
        shell: "/bin/sh".into(),
    };
    let terminal = Terminal::spawn(spec(temp.path(), shell, false), quiet()).unwrap();

    let refused = terminal.input(Input::Paste("x".repeat(MAX_PASTE + 1)));

    assert_eq!(refused, Err(InputError::TooLarge));
    terminal.stop(StopHow::Hangup);
    assert!(terminal.wait(PATIENCE));
    assert_eq!(
        terminal.input(Input::Text("x".to_owned())),
        Err(InputError::Exited)
    );
}

/// Names the foreground program and distinguishes it from an idle shell.
#[test]
fn a_shell_names_the_program_it_runs_in_its_foreground() {
    let temp = tempfile::tempdir().unwrap();
    let shell = Program::LoginShell {
        shell: "/bin/sh".into(),
    };
    let terminal = Terminal::spawn(spec(temp.path(), shell, false), quiet()).unwrap();
    assert_eq!(terminal.status().command, None);
    assert!(!terminal.has_foreground_job());

    terminal
        .input(Input::Text("sleep 30\r".to_owned()))
        .unwrap();
    eventually("the shell's tab names sleep", || {
        terminal.status().command.as_deref() == Some("sleep")
    });
    assert!(terminal.has_foreground_job());
    terminal.input(Input::Text("\u{3}".to_owned())).unwrap();
    eventually("the shell is back in front", || {
        terminal.status().command.is_none()
    });
    assert!(!terminal.has_foreground_job());

    terminal.stop(StopHow::Hangup);
    assert!(terminal.wait(PATIENCE));
}

#[test]
fn a_missing_shell_is_its_own_failure() {
    let temp = tempfile::tempdir().unwrap();
    let program = Program::Script {
        shell: temp.path().join("no-such-shell"),
        command: "true".to_owned(),
    };

    let failed = Terminal::spawn(spec(temp.path(), program, true), quiet());

    assert!(matches!(failed, Err(SpawnError::ShellMissing { .. })));
}

/// Keeps Restart guarded after a foreground job consumes a newly submitted line.
#[test]
fn a_line_submitted_during_a_job_still_guards_restart_after_it_ends() {
    let temp = tempfile::tempdir().unwrap();
    let terminal = Terminal::spawn(
        spec(
            temp.path(),
            Program::LoginShell {
                shell: "/bin/sh".into(),
            },
            false,
        ),
        quiet(),
    )
    .unwrap();
    terminal
        .input(Input::Text(
            "mkfifo gate; sh -c 'echo ready; read line; echo consumed; cat gate >/dev/null'\r"
                .to_owned(),
        ))
        .unwrap();
    eventually("the job is waiting for input", || {
        terminal
            .text(false, 10)
            .lines()
            .any(|line| line.trim() == "ready")
            && terminal.has_foreground_job()
    });
    terminal.input(Input::Text("pending\r".to_owned())).unwrap();
    eventually("the job consumed the line", || {
        terminal
            .text(false, 10)
            .lines()
            .any(|line| line.trim() == "consumed")
    });
    assert!(terminal.has_foreground_job());
    std::fs::write(temp.path().join("gate"), "release\n").unwrap();
    eventually("the shell owns the foreground again", || {
        !terminal.has_foreground_job()
    });
    assert!(terminal.has_restart_work());
    terminal.stop(StopHow::Hangup);
    assert!(terminal.wait(PATIENCE));
}
