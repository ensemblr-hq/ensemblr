//! The PTY a terminal runs in, through `portable-pty`: its program started
//! in a session of its own with the PTY as its controlling terminal
//! (`setsid`), the slave dropped once it has it, and signals to its
//! process groups through rustix.

use std::io::{Read, Write};
use std::os::unix::process::ExitStatusExt;

use ensemblr_core::terminal::{GridSize, TerminalState};
use portable_pty::{Child, CommandBuilder, MasterPty, PtySize, native_pty_system};
use rustix::io::Errno;
use rustix::process::{Pid, Signal, WaitId, WaitIdOptions, kill_process_group, waitid};

use crate::{Program, SpawnError, SpawnSpec};

/// A started program and the PTY's ends.
pub(crate) struct Opened {
    pub(crate) master: Box<dyn MasterPty + Send>,
    pub(crate) child: Box<dyn Child + Send + Sync>,
    pub(crate) reader: Box<dyn Read + Send>,
    pub(crate) writer: Box<dyn Write + Send>,
}

/// Opens a PTY of `size` and starts `spec`'s program in it.
pub(crate) fn open(spec: &SpawnSpec, size: GridSize) -> Result<Opened, SpawnError> {
    let pair = native_pty_system()
        .openpty(pty_size(size, 0, 0))
        .map_err(|error| SpawnError::Pty(error.to_string()))?;
    let child = pair
        .slave
        .spawn_command(command(spec)?)
        .map_err(|error| SpawnError::Exec(error.to_string()))?;
    // Else the reader never sees the end of the output.
    drop(pair.slave);
    let reader = pair
        .master
        .try_clone_reader()
        .map_err(|error| SpawnError::Pty(error.to_string()))?;
    let writer = pair
        .master
        .take_writer()
        .map_err(|error| SpawnError::Pty(error.to_string()))?;
    Ok(Opened {
        master: pair.master,
        child,
        reader,
        writer,
    })
}

/// The PTY's size: `size` in cells, `cell` pixels each.
pub(crate) const fn pty_size(size: GridSize, cell_width: u16, cell_height: u16) -> PtySize {
    PtySize {
        rows: size.rows,
        cols: size.cols,
        pixel_width: size.cols.saturating_mul(cell_width),
        pixel_height: size.rows.saturating_mul(cell_height),
    }
}

fn command(spec: &SpawnSpec) -> Result<CommandBuilder, SpawnError> {
    let present = |shell: &std::path::Path| {
        if shell.is_file() {
            Ok(())
        } else {
            Err(SpawnError::ShellMissing {
                shell: shell.to_owned(),
            })
        }
    };
    let mut command = match &spec.program {
        Program::LoginShell { shell } => {
            present(shell)?;
            // Started as `-zsh`, a login shell; it runs `SHELL`.
            let mut command = CommandBuilder::new_default_prog();
            command.env("SHELL", shell);
            command
        }
        Program::Script {
            shell,
            command: script,
        } => {
            present(shell)?;
            let mut command = CommandBuilder::new(shell);
            command.args(["-c", script.as_str()]);
            command
        }
        Program::Argv(argv) if !argv.is_empty() => CommandBuilder::from_argv(argv.clone()),
        Program::Argv(_) => return Err(SpawnError::Exec("nothing to run".to_owned())),
    };
    command.cwd(&spec.cwd);
    for (name, value) in &spec.env {
        match value {
            Some(value) => command.env(name, value),
            None => command.env_remove(name),
        }
    }
    Ok(command)
}

/// Waits for process `pid` to end and says how, leaving it to be reaped by
/// [`wait`]: until then its pid, and so its process group's id, can't be
/// anyone else's. `None` when it can't be waited for that way.
pub(crate) fn wait_exit(pid: i32) -> Option<TerminalState> {
    let pid = Pid::from_raw(pid)?;
    loop {
        match waitid(
            WaitId::Pid(pid),
            WaitIdOptions::EXITED | WaitIdOptions::NOWAIT,
        ) {
            Ok(Some(status)) => {
                return Some(TerminalState::Exited {
                    code: status.exit_status(),
                    signal: status.terminating_signal(),
                });
            }
            Err(Errno::INTR) => {}
            Ok(None) | Err(_) => return None,
        }
    }
}

/// Waits for `child` to end and reaps it: its exit status, or the signal
/// that ended it.
pub(crate) fn wait(child: Box<dyn Child + Send + Sync>) -> TerminalState {
    let child: Box<dyn Child> = child;
    match child.downcast::<std::process::Child>() {
        Ok(mut child) => match child.wait() {
            Ok(status) => TerminalState::Exited {
                code: status.code(),
                signal: status.signal(),
            },
            Err(error) => lost(&error),
        },
        Err(mut child) => match child.wait() {
            Ok(status) => TerminalState::Exited {
                code: i32::try_from(status.exit_code()).ok(),
                signal: None,
            },
            Err(error) => lost(&error),
        },
    }
}

fn lost(error: &std::io::Error) -> TerminalState {
    tracing::warn!(%error, "lost a terminal's process");
    TerminalState::Exited {
        code: None,
        signal: None,
    }
}

/// Sends `signal` to each of `groups`. One that has gone is no error.
pub(crate) fn signal(groups: impl IntoIterator<Item = i32>, signal: Signal) {
    for group in groups {
        // Never 0 or 1: they'd reach the daemon's own group or init.
        let Some(pid) = Pid::from_raw(group).filter(|pid| pid.as_raw_nonzero().get() > 1) else {
            continue;
        };
        if let Err(error) = kill_process_group(pid, signal)
            && error != Errno::SRCH
        {
            tracing::warn!(%error, group, "couldn't signal a terminal's process group");
        }
    }
}
