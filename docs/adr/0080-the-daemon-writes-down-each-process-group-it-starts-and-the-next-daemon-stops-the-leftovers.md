# The daemon writes down each process group it starts, and the next daemon stops the leftovers

The phase 12 crash-recovery run (THE-247) found that a daemon killed mid-turn on macOS leaves that Task's `claude` running (THE-288). `claude` starts in a process group of its own, so that stopping a session also stops what it started. On Linux, systemd kills the unit's whole cgroup when the daemon dies, and below Full access bubblewrap's `--die-with-parent` stops the sandbox as well. launchd only kills the job's own process group, and Seatbelt has nothing like `--die-with-parent`. An orphaned `claude` in Auto mode keeps running tools and calling the API with nobody watching. Its reply never reaches Concierge's history, and a message sent meanwhile starts a second `claude` on the same Claude Code session. A Connector's program the daemon hosts outside the sandbox (ADR 0056) runs in a group of its own too, and outlives the daemon the same way.

## Decision

**Every process group the daemon starts is written down while it runs.** `concierge-claude` reports each `claude` session's group to a ledger the daemon gives it, right after the spawn and before the handshake, and takes it off when the child is reaped or the session is dropped. That covers Task sessions and the warm spare alike, since every `claude` goes through the same path. Hosted programs report theirs the same way. The daemon keeps one file per running group in `process-groups/` beside the sandbox sessions: the runtime directory on Linux, the data directory on macOS. Each file names the group, its leader's start time and the boot it started in. It is written through a temporary file, synced to disk and renamed, so a crash or a power cut leaves either a whole record or none.

**A starting daemon stops what a dead one left.** Right after it takes the socket, so that only one daemon ever sweeps, and before any Task can run, the daemon reads every record. A record from another boot is removed and nothing is signalled: its processes died with that boot, and its pid may now be anyone's. A group whose leader still runs with the recorded start time is the dead daemon's. So is a group whose leader the system says is gone but which still has members, because no new process gets a pid equal to a live group's id. Both get `SIGTERM`, then `SIGKILL` for whatever is left after three seconds. A leader that runs with another start time is a different process that reused the pid, and is left alone. A leader whose start time can't be read is left alone too, and its record is kept for the next start: the sweep never signals a group it can't vouch for. Every other record is removed once it is dealt with.

**The start time and the boot come from the system, without `unsafe`.** On Linux the start time is field 22 of `/proc/<pid>/stat`, and the boot is `/proc/sys/kernel/random/boot_id`. On macOS the start time is `ps -o lstart=`, read in UTC with the C locale, to the second, and the boot is `kern.bootsessionuuid`, which the daemon already reads to notice a wake (ADR 0021). Unlike `kern.boottime`, it doesn't move when the clock is set. Reading them runs off the daemon's async threads.

## Considered options

- **Kill every process whose command line looks like `claude`.** It would also kill the user's own `claude` in a terminal.
- **Rely on the service manager.** Linux already does, and launchd has no equivalent of a cgroup kill for an agent.
- **Have `claude` watch its parent and exit when it dies.** That would need a wrapper process around every `claude`, which ADR 0001 keeps out: the daemon drives the user's own `claude` directly.

## Consequences

- A daemon start may wait up to about four seconds when it finds leftovers, and takes milliseconds otherwise.
- ADR 0071 records the turn the orphan was working on as cut off, as it does after any crash. The reply the orphan may have written to Claude Code's session before it was stopped is still not in Concierge's history, but the next turn resumes that session and Claude reads it there.
- The macOS start time has a one-second resolution. A pid reused within the same second by a new group leader would be stopped. That is vanishingly rare at a daemon's start.
