//! Finding and killing the shell of one relay hook, as an agent could.
//!
//! `muse` itself carries the relay's command in its `-c hooks=` argument, so a
//! process counts as the hook only when it is a shell running that relay's
//! directory.
//!
//! It needs only `std`, so another crate's tests can include it with
//! `#[path]`.
#![allow(dead_code, reason = "each test binary uses its own part")]

use std::process::Command;

/// The word before the relay's directory in the hook's command line.
const RELAY: &str = "ensemblr-gate";

/// The shells a hook's command line may run under.
const SHELLS: [&str; 3] = ["sh", "bash", "dash"];

/// One process, as `ps` lists it.
#[derive(Debug, Clone)]
struct Process {
    pid: u32,
    parent: u32,
    group: u32,
    executable: String,
    command: String,
}

impl Process {
    /// The file name of the program it was started as.
    fn program(&self) -> &str {
        self.executable.rsplit('/').next().unwrap_or_default()
    }

    /// Whether it is a shell.
    fn is_shell(&self) -> bool {
        SHELLS.contains(&self.program())
    }
}

/// This test's process group and every process below it.
///
/// # Panics
///
/// When `ps` fails or doesn't list this process.
fn descendants() -> (u32, Vec<Process>) {
    let listing = Command::new("ps")
        .args(["-A", "-ww", "-o", "pid=,ppid=,pgid=,comm=,command="])
        .output()
        .expect("ps");
    assert!(listing.status.success(), "ps: {listing:?}");
    let all: Vec<Process> = String::from_utf8_lossy(&listing.stdout)
        .lines()
        .filter_map(|line| {
            let mut rest = line.trim_start();
            let mut number = || {
                let (word, tail) = rest.split_once(char::is_whitespace)?;
                rest = tail.trim_start();
                word.parse::<u32>().ok()
            };
            let (pid, parent, group) = (number()?, number()?, number()?);
            let (executable, command) = rest.split_once(char::is_whitespace)?;
            Some(Process {
                pid,
                parent,
                group,
                executable: executable.to_owned(),
                command: command.trim_start().to_owned(),
            })
        })
        .collect();
    let ours = std::process::id();
    let parent = |pid: u32| {
        all.iter()
            .find(|process| process.pid == pid)
            .map(|process| process.parent)
    };
    let own_group = all
        .iter()
        .find(|process| process.pid == ours)
        .expect("this process in ps")
        .group;
    let below = all
        .iter()
        .filter(|process| {
            std::iter::successors(parent(process.pid), |pid| parent(*pid))
                .take(all.len())
                .any(|ancestor| ancestor == ours)
        })
        .cloned()
        .collect();
    (own_group, below)
}

/// The relay directory quoted in `command`: a `HookRelay::command`, or a
/// command line holding one.
pub(crate) fn relay_directory(command: &str) -> Option<&str> {
    let (_, rest) = command.split_once(&format!("{RELAY} '"))?;
    rest.split_once('\'').map(|(directory, _)| directory)
}

/// Returns the relay directory under `private_data_root` in a descendant Muse’s arguments.
///
/// # Panics
///
/// When no `muse` names one, or two name different ones.
pub(crate) fn muse_relay_directory(private_data_root: &std::path::Path) -> String {
    let (_, processes) = descendants();
    let mut directories: Vec<&str> = processes
        .iter()
        .filter(|process| !process.is_shell())
        .filter_map(|process| relay_directory(&process.command))
        .filter(|directory| std::path::Path::new(directory).starts_with(private_data_root))
        .collect();
    directories.sort_unstable();
    directories.dedup();
    let [directory] = directories[..] else {
        panic!("not one relay below this test: {directories:?}");
    };
    directory.to_owned()
}

/// SIGKILLs the process group of the hook shells running the relay in
/// `directory`. Muse gives each hook a group of its own.
///
/// # Panics
///
/// Before signalling anything, unless exactly one group below this test holds
/// such a shell and that group holds neither this test nor a `muse`. Also when
/// `kill` fails.
pub(crate) fn kill_relay_shell(directory: &str) {
    let (own_group, processes) = descendants();
    let running = [
        format!("{RELAY} {directory} "),
        format!("{RELAY} '{directory}' "),
    ];
    let mut groups: Vec<u32> = processes
        .iter()
        .filter(|process| {
            process.is_shell() && running.iter().any(|words| process.command.contains(words))
        })
        .map(|process| process.group)
        .collect();
    groups.sort_unstable();
    groups.dedup();
    let [group] = groups[..] else {
        panic!("not one hook group for {directory}: {groups:?} in {processes:#?}");
    };
    assert_ne!(group, own_group, "the hook shares this test's group");
    assert!(
        !processes
            .iter()
            .any(|process| process.group == group && process.program().starts_with("muse")),
        "the hook shares muse's group: {processes:#?}"
    );
    let status = Command::new("/bin/sh")
        .args(["-c", &format!("kill -9 -{group}")])
        .status()
        .expect("kill");
    assert!(status.success(), "kill -9 -{group}: {status}");
}
