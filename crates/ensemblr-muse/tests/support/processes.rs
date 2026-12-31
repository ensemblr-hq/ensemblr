//! Finding and killing the shell of a relay hook, as an agent could.
//!
//! It needs only `std`, so another crate's tests can include it with
//! `#[path]`.
#![allow(dead_code, reason = "each test binary uses its own part")]

use std::process::Command;

/// The word in the relay hook's command line.
const RELAY: &str = "ensemblr-gate";

/// SIGKILLs the process group of every relay hook running below this test's
/// process. Muse gives each hook a group of its own.
///
/// Returns how many groups it killed.
///
/// # Panics
///
/// When `ps` or `kill` fails.
pub(crate) fn kill_relay_shells() -> usize {
    let listing = Command::new("ps")
        .args(["-A", "-o", "pid=,ppid=,pgid=,command="])
        .output()
        .expect("ps");
    let listing = String::from_utf8_lossy(&listing.stdout);
    let rows: Vec<(u32, u32, u32, &str)> = listing
        .lines()
        .filter_map(|line| {
            let mut rest = line.trim_start();
            let mut number = || {
                let (word, tail) = rest.split_once(char::is_whitespace)?;
                rest = tail.trim_start();
                word.parse::<u32>().ok()
            };
            Some((number()?, number()?, number()?, rest))
        })
        .collect();
    let parent = |pid: u32| rows.iter().find(|row| row.0 == pid).map(|row| row.1);
    let ours = std::process::id();
    let below_us = |pid: u32| {
        std::iter::successors(parent(pid), |pid| parent(*pid))
            .take(rows.len())
            .any(|ancestor| ancestor == ours)
    };
    let own_group = rows.iter().find(|row| row.0 == ours).map(|row| row.2);
    let mut groups: Vec<u32> = rows
        .iter()
        .filter(|row| row.3.contains(RELAY) && Some(row.2) != own_group && below_us(row.0))
        .map(|row| row.2)
        .collect();
    groups.sort_unstable();
    groups.dedup();
    for group in &groups {
        let status = Command::new("/bin/sh")
            .args(["-c", &format!("kill -9 -{group}")])
            .status()
            .expect("kill");
        assert!(status.success(), "kill -9 -{group}: {status}");
    }
    groups.len()
}
