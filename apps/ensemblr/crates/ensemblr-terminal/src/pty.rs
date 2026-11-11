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

/// The name of process `pid`'s program (`bun`, `vim`), as `ps` shows it;
/// none once it has gone.
#[cfg(target_os = "linux")]
pub(crate) fn process_name(pid: i32) -> Option<String> {
    program_name(&std::fs::read_to_string(format!("/proc/{pid}/comm")).ok()?)
}

/// The name of process `pid`'s program (`bun`, `vim`), as `ps` shows it;
/// none once it has gone.
#[cfg(target_os = "macos")]
pub(crate) fn process_name(pid: i32) -> Option<String> {
    // shortcut: a `ps` per change of foreground job, not per poll; read
    // `proc_name` instead if the dock ever names jobs faster.
    let out = std::process::Command::new("/bin/ps")
        .args(["-o", "comm=", "-p", &pid.to_string()])
        .stderr(std::process::Stdio::null())
        .output()
        .ok()?;
    program_name(&String::from_utf8_lossy(&out.stdout))
}

/// A program's name from what `comm` holds: its path's last part, without
/// a login shell's leading `-`.
fn program_name(comm: &str) -> Option<String> {
    let name = comm.trim();
    let name = name
        .rsplit('/')
        .next()
        .unwrap_or(name)
        .trim_start_matches('-');
    (!name.is_empty()).then(|| name.to_owned())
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

#[cfg(test)]
mod tests {
    use super::program_name;

    #[test]
    fn a_programs_name_drops_its_path_and_a_login_shells_dash() {
        assert_eq!(program_name("bun\n").as_deref(), Some("bun"));
        assert_eq!(program_name("/usr/bin/timeout").as_deref(), Some("timeout"));
        assert_eq!(program_name("-zsh").as_deref(), Some("zsh"));
        assert_eq!(program_name(" \n"), None);
    }
}
