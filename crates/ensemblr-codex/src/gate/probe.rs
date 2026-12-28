//! Running the hook once before a session takes its first message.
//!
//! Codex lists a hook as trusted whether or not it can run, and a Codex older
//! than [`FAILURE_POLICY_SINCE`](super::FAILURE_POLICY_SINCE) runs a call
//! whose hook can't. So a session that has to fail closed runs the hook
//! itself, the way Codex will, inside the same sandbox: its shell, its
//! programs and its FIFOs all have to work there.

use std::process::{Output, Stdio};
use std::time::Duration;

use ensemblr_harness::{Event, PermissionDecision};
use rustix::process::{Pid, Signal, kill_process_group};
use tokio::io::AsyncWriteExt;
use tokio::process::Command;
use tokio::time;

use super::Relay;

/// The flag Codex hands its shell the hook's command with: not a login shell.
pub(crate) const SHELL_FLAG: &str = "-c";
/// How long the probe's hook may take: a shell reading its profile on a busy
/// machine.
pub(crate) const PROBE_WAIT: Duration = Duration::from_mins(1);
/// What the probe's hook is given, as Codex would give it a command.
const INPUT: &str =
    r#"{"tool_name":"Bash","tool_use_id":"ensemblr-probe","tool_input":{"command":"true"}}"#;
/// The most of the hook's own words an error quotes.
const QUOTED: usize = 500;

/// Runs `relay`'s hook as `shell <flag> <command>`, lets its call go on, and
/// reports whether Codex would read the outcome as a hook that ran. `wait`
/// bounds the whole run.
///
/// # Errors
///
/// Why the hook can't be relied on, as the start's failure says it.
pub(crate) async fn run(
    relay: &mut Relay,
    mut shell: Command,
    flag: &str,
    wait: Duration,
) -> Result<(), String> {
    shell
        .arg(flag)
        .arg(relay.command_with(wait))
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .process_group(0)
        .kill_on_drop(true);
    let mut child = shell
        .spawn()
        .map_err(|error| failed(&format!("its shell couldn't start: {error}")))?;
    if let Some(mut stdin) = child.stdin.take()
        && let Err(error) = stdin.write_all(INPUT.as_bytes()).await
    {
        tracing::debug!(%error, "the probe's hook ended before reading its input");
    }
    let mut started = Started(
        child
            .id()
            .and_then(|pid| i32::try_from(pid).ok())
            .and_then(Pid::from_raw),
    );
    let output = child.wait_with_output();
    tokio::pin!(output);
    let ran = async {
        let mut reached = false;
        loop {
            tokio::select! {
                output = &mut output => return (output, reached),
                event = relay.next_event() => if let Event::ToolGate(request) = event {
                    reached = relay.answer(&request.id, &PermissionDecision::allow());
                },
            }
        }
    };
    match time::timeout(wait, ran).await {
        Err(_) => Err(failed("it didn't answer in time")),
        Ok((Err(error), _)) => Err(failed(&format!("it couldn't be waited for: {error}"))),
        Ok((Ok(output), reached)) => {
            started.0 = None;
            judge(&output, reached)
        }
    }
}

/// The process group of the probe's shell, while the shell may still run.
/// Dropped then, it ends the group, since killing the shell alone would leave
/// its children running: on the probe's own time limit, and when a caller
/// with a shorter one drops the probe.
struct Started(Option<Pid>);

impl Drop for Started {
    /// Ends the group's processes, unless the shell already ended.
    fn drop(&mut self) {
        if let Some(group) = self.0
            && let Err(error) = kill_process_group(group, Signal::KILL)
        {
            tracing::debug!(%error, "couldn't end the probe's processes");
        }
    }
}

/// Reads `output` as Codex would, `reached` saying whether the hook's call
/// came through the relay.
///
/// # Errors
///
/// Why the hook can't be relied on.
fn judge(output: &Output, reached: bool) -> Result<(), String> {
    if output.status.success() && !reached {
        return Err(failed("its shell ended before the hook ran"));
    }
    if !output.status.success() {
        let said = String::from_utf8_lossy(&output.stderr);
        let said: String = said.trim().chars().take(QUOTED).collect();
        return Err(failed(&format!(
            "it ended with {} and said \"{said}\"",
            output.status
        )));
    }
    let printed = String::from_utf8_lossy(&output.stdout);
    if printed.trim_start().starts_with(['{', '[']) {
        return Err(failed(
            "your shell profile prints output that Codex reads as the hook's answer",
        ));
    }
    Ok(())
}

/// The start's failure for a hook that can't be relied on because of `why`.
fn failed(why: &str) -> String {
    format!("Codex can't run the tool approval hook here, so no command would be checked: {why}.")
}
