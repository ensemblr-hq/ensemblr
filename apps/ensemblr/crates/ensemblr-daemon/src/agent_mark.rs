//! The mark on every process an agent starts, and the check that keeps those
//! processes off the daemon's sockets (ADR 0237).
//!
//! Agents reach Ensemblr through its control tools (ADR 0111), never through
//! `daemon.sock` or `fleet.sock`, whose every request the user's app and CLI
//! may send: sign-in exports, approvals, permission modes. So the daemon marks
//! what an agent starts with [`VARIABLE`]: a Session's Harness, and the
//! terminals, scripts and queue jobs a control call starts. Each socket reads
//! a client's environment as it was when the client's program started and
//! turns it away when it carries a mark this daemon issued.
//!
//! A mark names the socket of the daemon that issued it, so a development or
//! test daemon (ADR 0218's scratch places) admits the agents of the installed
//! one. The environment is inherited, so neither a double fork nor `setsid`
//! loses the mark; deleting the variable inside a running program doesn't
//! either, since the kernel keeps the environment the program started with.
//! Only a new program started with the variable removed (`env -u`, `env -i`)
//! sheds it. A guard against the model's habits, not a boundary, as ADR 0235.
//! An environment that can't be read is admitted, with a warning.

use std::ffi::OsString;
use std::io;
use std::path::Path;

use ensemblr_control::origin::{Origin, OriginKind};
use ensemblr_core::automation::AutomationName;
use ensemblr_core::{ProjectId, SessionId};

use crate::shared::Shared;

/// The variable that marks a process an agent started:
/// `<who>@<the issuing daemon's socket>`. Its name holds none of `TOKEN`,
/// `KEY` and `SECRET`, which Codex leaves out of the shells it starts.
pub(crate) const VARIABLE: &str = "ENSEMBLR_AGENT";

/// Separates who started the process from the issuing daemon's socket.
const SEPARATOR: u8 = b'@';

/// The mark for a process `origin`'s control call starts, issued by
/// `shared`'s daemon.
///
/// # Arguments
///
/// * `shared` - The daemon, whose socket the mark names.
/// * `origin` - The caller: a Session, a Workspace's shell or the Concierge.
///
/// # Returns
///
/// The variable and its value, as an environment entry.
pub(crate) fn for_origin(shared: &Shared, origin: &Origin) -> (OsString, Option<OsString>) {
    entry(&shared.config.places.socket, &who(origin))
}

/// The mark for `session`'s Harness, or a queue job it submits, issued by
/// `shared`'s daemon.
///
/// # Arguments
///
/// * `shared` - The daemon, whose socket the mark names.
/// * `session` - The Session.
///
/// # Returns
///
/// The variable and its value, as an environment entry.
pub(crate) fn for_session(shared: &Shared, session: SessionId) -> (OsString, Option<OsString>) {
    entry(&shared.config.places.socket, &format!("session:{session}"))
}

/// The mark for an automation run, and everything its process starts,
/// issued by `shared`'s daemon: the run is an agent's, so the daemon's
/// sockets and the `ensemblr` CLI turn it away (ADR 0237, 0251).
///
/// # Arguments
///
/// * `shared` - The daemon, whose socket the mark names.
/// * `project` - The Project that declares the automation.
/// * `automation` - The automation's name.
///
/// # Returns
///
/// The variable and its value, `automation:<project id>/<name>@<socket>`,
/// as an environment entry.
pub(crate) fn for_automation(
    shared: &Shared,
    project: ProjectId,
    automation: &AutomationName,
) -> (OsString, Option<OsString>) {
    entry(
        &shared.config.places.socket,
        &format!("automation:{project}/{automation}"),
    )
}

/// Who `origin` is, as a mark names it.
///
/// # Arguments
///
/// * `origin` - A control call's caller.
///
/// # Returns
///
/// `session:<id>`, `workspace:<id>` for a Workspace's shell, `concierge`, or
/// `automation:<project id>/<name>` for an automation run.
fn who(origin: &Origin) -> String {
    match &origin.kind {
        OriginKind::Session { session, .. } => format!("session:{session}"),
        OriginKind::Terminal { .. } => origin
            .workspace
            .map_or_else(|| "workspace".to_owned(), |id| format!("workspace:{id}")),
        OriginKind::Concierge { .. } | OriginKind::Bridge => "concierge".to_owned(),
        OriginKind::Automation {
            project,
            automation,
            ..
        } => format!("automation:{project}/{automation}"),
    }
}

/// The environment entry marking a process `who` started, for the daemon
/// listening on `socket`.
///
/// # Arguments
///
/// * `socket` - The issuing daemon's socket.
/// * `who` - Who started the process.
///
/// # Returns
///
/// [`VARIABLE`] and `<who>@<socket>`.
fn entry(socket: &Path, who: &str) -> (OsString, Option<OsString>) {
    let mut value = OsString::from(who);
    value.push("@");
    value.push(socket.as_os_str());
    (OsString::from(VARIABLE), Some(value))
}

/// Who started the client process `pid`, when its environment carries a mark
/// `shared`'s daemon issued: the reason to turn it away.
///
/// # Arguments
///
/// * `shared` - The daemon.
/// * `pid` - The client's process, as the socket reported it; `None` when
///   it didn't.
///
/// # Returns
///
/// The mark's `who`; `None` for an unmarked client, one another daemon
/// marked, one with no pid, and one whose environment can't be read.
///
/// The read runs on a blocking thread, from the connection's own task: a
/// client stuck in uninterruptible sleep holds up only its own connection,
/// never the accept loop.
pub(crate) async fn agent_of(shared: &Shared, pid: Option<i32>) -> Option<String> {
    let pid = pid?;
    let socket = shared.config.places.socket.clone();
    match tokio::task::spawn_blocking(move || marked_by(pid, &socket)).await {
        Ok(agent) => agent,
        Err(error) => {
            tracing::warn!(%error, pid, "reading a client's environment failed; admitting it");
            None
        }
    }
}

/// [`agent_of`] against the daemon listening on `socket`.
///
/// # Arguments
///
/// * `pid` - The client's process.
/// * `socket` - The daemon's socket.
///
/// # Returns
///
/// As [`agent_of`].
fn marked_by(pid: i32, socket: &Path) -> Option<String> {
    match environment(pid) {
        Ok(environment) => issued_by(&environment, socket),
        Err(error) => {
            tracing::warn!(%error, pid, "couldn't read a client's environment; admitting it");
            None
        }
    }
}

/// Who the first mark in `environment` that names `socket` says started the
/// process.
///
/// # Arguments
///
/// * `environment` - `NAME=VALUE` entries, each ended by a NUL.
/// * `socket` - The daemon's socket.
///
/// # Returns
///
/// The mark's `who`, or `None` when no mark names `socket`.
fn issued_by(environment: &[u8], socket: &Path) -> Option<String> {
    let prefix = [VARIABLE.as_bytes(), b"="].concat();
    let socket = socket.as_os_str().as_encoded_bytes();
    environment
        .split(|&byte| byte == 0)
        .filter_map(|entry| entry.strip_prefix(prefix.as_slice()))
        .find_map(|value| {
            let mut parts = value.splitn(2, |&byte| byte == SEPARATOR);
            let who = parts.next()?;
            (parts.next()? == socket).then(|| String::from_utf8_lossy(who).into_owned())
        })
}

/// The environment process `pid` started with, from `/proc/<pid>/environ`.
///
/// # Arguments
///
/// * `pid` - The process.
///
/// # Returns
///
/// Its `NAME=VALUE` entries, each ended by a NUL.
///
/// # Errors
///
/// The read's error: the process is gone, say.
#[cfg(target_os = "linux")]
fn environment(pid: i32) -> io::Result<Vec<u8>> {
    std::fs::read(format!("/proc/{pid}/environ"))
}

/// The environment process `pid` started with, from `KERN_PROCARGS2`.
///
/// # Arguments
///
/// * `pid` - The process.
///
/// # Returns
///
/// Its `NAME=VALUE` entries, each ended by a NUL.
///
/// # Errors
///
/// `sysctl`'s error: the process is gone, say.
#[cfg(target_os = "macos")]
fn environment(pid: i32) -> io::Result<Vec<u8>> {
    procargs(pid).map(|arguments| procargs_environment(&arguments))
}

/// `KERN_PROCARGS2` of process `pid`: its argument count, executable path,
/// arguments and environment.
///
/// # Arguments
///
/// * `pid` - The process.
///
/// # Returns
///
/// The bytes the kernel wrote.
///
/// # Errors
///
/// `sysctl`'s error.
#[cfg(target_os = "macos")]
#[expect(unsafe_code, reason = "sysctl has no safe binding for KERN_PROCARGS2")]
fn procargs(pid: i32) -> io::Result<Vec<u8>> {
    let mut name = [libc::CTL_KERN, libc::KERN_PROCARGS2, pid];
    let length = libc::c_uint::try_from(name.len()).map_err(io::Error::other)?;
    let mut size: libc::size_t = 0;
    // SAFETY: a null buffer asks only for the size, which the kernel writes to `size`.
    let probed = unsafe {
        libc::sysctl(
            name.as_mut_ptr(),
            length,
            std::ptr::null_mut(),
            &raw mut size,
            std::ptr::null_mut(),
            0,
        )
    };
    if probed != 0 {
        return Err(io::Error::last_os_error());
    }
    let mut buffer = vec![0_u8; size];
    // SAFETY: `buffer` is writable for `size` bytes; the kernel writes at most that and stores the length it wrote in `size`.
    let read = unsafe {
        libc::sysctl(
            name.as_mut_ptr(),
            length,
            buffer.as_mut_ptr().cast(),
            &raw mut size,
            std::ptr::null_mut(),
            0,
        )
    };
    if read != 0 {
        return Err(io::Error::last_os_error());
    }
    buffer.truncate(size);
    Ok(buffer)
}

/// The environment in a `KERN_PROCARGS2` answer: past the argument count,
/// the executable path and the NULs that pad it, and the arguments, up to
/// the first empty string.
///
/// # Arguments
///
/// * `arguments` - What `KERN_PROCARGS2` returned.
///
/// # Returns
///
/// The `NAME=VALUE` entries, each ended by a NUL; empty when `arguments` is
/// too short to hold any.
#[cfg(any(target_os = "macos", test))]
fn procargs_environment(arguments: &[u8]) -> Vec<u8> {
    let Some((count, rest)) = arguments.split_first_chunk::<4>() else {
        return Vec::new();
    };
    let count = usize::try_from(i32::from_ne_bytes(*count)).unwrap_or(0);
    let mut strings = rest.split(|&byte| byte == 0).skip(1);
    let first = strings.by_ref().find(|string| !string.is_empty());
    let environment: Vec<&[u8]> = first
        .into_iter()
        .chain(strings)
        .skip(count)
        .take_while(|string| !string.is_empty())
        .collect();
    environment
        .iter()
        .flat_map(|string| string.iter().copied().chain([0]))
        .collect()
}

#[cfg(test)]
mod tests {
    use std::path::Path;
    use std::process::{Command, Stdio};
    use std::time::{Duration, Instant};

    use super::{VARIABLE, entry, issued_by, marked_by, procargs_environment};

    /// The environment bytes of `entries`, each ended by a NUL.
    fn environ(entries: &[&str]) -> Vec<u8> {
        entries
            .iter()
            .flat_map(|entry| entry.bytes().chain([0]))
            .collect()
    }

    #[test]
    fn a_mark_this_daemon_issued_names_who_started_the_process() {
        let socket = Path::new("/run/user/1000/ensemblr/daemon.sock");
        let (name, value) = entry(socket, "session:abc");
        let line = format!(
            "{}={}",
            name.to_string_lossy(),
            value.unwrap().to_string_lossy()
        );

        let found = issued_by(&environ(&["PATH=/bin", &line, "HOME=/h"]), socket);

        assert_eq!(found.as_deref(), Some("session:abc"));
    }

    #[test]
    fn another_daemons_mark_or_none_admits_the_process() {
        let socket = Path::new("/run/ensemblr/daemon.sock");
        let scratch = format!("{VARIABLE}=session:abc@/tmp/scratch/daemon.sock");
        let prefix_only = format!("{VARIABLE}=session:abc@/run/ensemblr/daemon.sock.old");

        assert_eq!(issued_by(&environ(&["PATH=/bin"]), socket), None);
        assert_eq!(issued_by(&environ(&[&scratch]), socket), None);
        assert_eq!(issued_by(&environ(&[&prefix_only]), socket), None);
        assert_eq!(
            issued_by(&environ(&[&format!("{VARIABLE}=no-separator")]), socket),
            None
        );
    }

    #[test]
    fn a_socket_path_with_the_separator_in_it_still_matches() {
        let socket = Path::new("/home/a@b/ensemblr/daemon.sock");
        let line = format!("{VARIABLE}=workspace:w@/home/a@b/ensemblr/daemon.sock");

        assert_eq!(
            issued_by(&environ(&[&line]), socket).as_deref(),
            Some("workspace:w")
        );
    }

    #[test]
    fn procargs_yield_the_environment_past_the_path_and_arguments() {
        let mut arguments = 2_i32.to_ne_bytes().to_vec();
        arguments.extend_from_slice(b"/usr/bin/env\0\0\0\0");
        arguments.extend_from_slice(b"env\0-v\0");
        arguments.extend_from_slice(b"A=1\0ENSEMBLR_AGENT=x@/s\0\0");
        arguments.extend_from_slice(b"executable_path=/usr/bin/env\0");

        assert_eq!(
            procargs_environment(&arguments),
            b"A=1\0ENSEMBLR_AGENT=x@/s\0".to_vec()
        );
        assert_eq!(procargs_environment(&[1, 2]), Vec::<u8>::new());
    }

    #[test]
    fn a_double_forked_orphan_keeps_the_mark_of_the_process_that_started_it() {
        let socket = Path::new("/tmp/agent-mark-test/daemon.sock");
        let (name, value) = entry(socket, "session:orphan");
        let detach = if cfg!(target_os = "linux") {
            "setsid "
        } else {
            ""
        };
        let mut outer = Command::new("/bin/sh")
            .arg("-c")
            .arg(format!(
                "{detach}/bin/sh -c 'echo $$; exec sleep 30' </dev/null &"
            ))
            .env(name, value.unwrap())
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        let mut reader = std::io::BufReader::new(outer.stdout.take().unwrap());
        let mut line = String::new();
        std::io::BufRead::read_line(&mut reader, &mut line).unwrap();
        let pid: i32 = line.trim().parse().unwrap();
        let _outer_gone = outer.wait();

        let deadline = Instant::now() + Duration::from_secs(10);
        let mut found = marked_by(pid, socket);
        while found.is_none() && Instant::now() < deadline {
            std::thread::sleep(Duration::from_millis(20));
            found = marked_by(pid, socket);
        }
        let _killed = Command::new("kill").arg(pid.to_string()).status();

        assert_eq!(found.as_deref(), Some("session:orphan"));
    }

    #[test]
    fn a_process_started_with_the_mark_removed_is_admitted() {
        let socket = Path::new("/tmp/agent-mark-test/daemon.sock");
        let (name, value) = entry(socket, "session:scrubbed");
        let mut child = Command::new("/bin/sh")
            .arg("-c")
            .arg(format!("exec env -u {VARIABLE} sleep 30"))
            .env(name, value.unwrap())
            .spawn()
            .unwrap();
        let pid = i32::try_from(child.id()).unwrap();
        let deadline = Instant::now() + Duration::from_secs(10);
        let mut found = marked_by(pid, socket);
        while found.is_some() && Instant::now() < deadline {
            std::thread::sleep(Duration::from_millis(20));
            found = marked_by(pid, socket);
        }
        child.kill().unwrap();
        let _reaped = child.wait();

        assert_eq!(found, None);
    }
}
