# Background work and the goal are live Session state the daemon holds, and Stop ends the turn only

Amended by ADR 0247: a user's Stop holds until the next message, so no run the Harness starts by itself goes on after it. Background work still survives Stop.

Amended by ADR 0329: the user can move a shell command that holds the turn to the background.

Amended by ADR 0329: when a task ends, the daemon reads its output once more and keeps the end of it in the timeline.

Builds on ADR 0105, 0121 and 0203. Claude Code's background tasks and Codex's background terminals outlive a turn, and both Harnesses keep a `/goal`. Until now the daemon dropped the events that describe them, so the app showed a Session as idle while work ran, and the user had no way to read, stop or set any of it.

## Decision

The daemon keeps, for each running Session, a registry of its background work and the Harness's goal. The Harness drivers report both through harness-neutral events, and the app shows them in an activity strip above the composer, in new timeline entries, and in a count and a glyph on the chat tab and the Agents row.

Stop ends the turn only. Background work keeps running until the user stops that task, one at a time, from the strip. Where a Harness's interrupt also ends its background work, the Session's capability says so and the Stop tooltip says what it will end. Claude Code gets `perTaskStopAffordance: true` in `initialize` only on a CLI version known to honour it.

A task's output is read on request and only while the user looks at it, as a tail of at most 8 KiB, with caps per Session and across the daemon. The goal is set, cleared, paused and resumed through the Harness's own means: Codex's native calls, and for Claude `/goal` sent as a user message, because Claude has no goal API.

The registry and the goal are live state. They aren't written to the event log. A recorded goal never shows as current until the Harness confirms it. Timeline entries for Started, Ended and goal changes are logged, as history.

Stopping work and pausing or clearing a goal are user actions and are allowed in every mode. Setting or resuming a goal is a message to the agent and goes through the same check as sending one. None of this is on the agent control table.

## Why

Most of the work a user hands a coding agent now runs after the turn that started it: a dev server, a test watcher, a Monitor, a workflow. A user who presses Stop wants the agent to stop talking, not the build to die. Making Stop end only the turn matches what Codex's interrupt already does, and it matches what the word means in a chat.

The registry is rebuilt from the Harness every time it reports, and a daemon restart ends the Harness's process group (ADR 0203). A logged registry would show tasks that no longer exist, and the daemon would have to guess which of them survived. Live state stays true or absent.

A user action isn't an agent tool call, so the gate (ADR 0121) has nothing to decide on a stop. Refusing it in Plan Mode or Read only would leave the user unable to end a runaway process.

## Alternatives weighed

- **Stop ends everything.** Simplest for the user to predict, but it kills work the user started on purpose and makes a Session's background server die whenever they interrupt a sentence. Rejected for Harnesses that can spare the work. Kept as the stated behaviour only where a CLI can't.
- **Tasks in the Dock or the Agents panel.** The Dock holds terminals the user or a run script started. A task belongs to one Session, and the user looks for it while reading that Session. The Agents panel lists Sessions and is already dense. Rejected for a strip that sits with the composer, where Stop is.
- **Logging the registry.** Replays could show past tasks, but a restart makes every one of them wrong, and each progress tick would add a log event. Rejected. The timeline's Started and Ended entries are the history.

## Consequence

A Session that is idle can still show running work, so idle means the turn ended and the marks say what else runs. Running background work keeps the Machine awake like a running turn.

After a daemon restart the strip is empty until the Harness reports again. Codex's driver re-reads the goal and the terminal list on resume, and Claude shows only what it reports again.

There is no Stop all in this phase. A user with many tasks stops them one by one. Closing a tab with work running asks nothing.

Claude's Clear while a turn runs interrupts the turn before it sends `/goal clear` ahead of the queue, because the goal's Stop hook would keep the turn going otherwise.

Pi and Claude Code versions without these events show no strip, and the controls that need them are absent or disabled with their reason.

## Addendum: Claude's goal state, and runs

Revision 1, 2026-11-27. Claude Code 2.1.332 sends `active_goal` only on its Remote Control path. A host that drives the CLI over stream-json gets no goal state. So Ensemblr shows no Claude goal on that version: the daemon never builds goal state from what it sent, and the strip's goal half appears for Claude only when an `active_goal` frame arrives. Set and Clear still work through `/goal` messages, and the command's output is a timeline entry. Showing Claude's goal progress once Claude Code reports it to SDK hosts is a follow-up. The Decision's "A recorded goal never shows as current until the Harness confirms it" holds with more force: for Claude nothing confirms it today.

A task id isn't unique across runs. Claude Code resumes a task in the same process under the same task id with a new run id, and Codex's process id plays the same part. A row carries its run, and a stop or an output read names it. The daemon answers "gone" for a run that isn't current, and the Claude driver checks the expected run again at dispatch. A snapshot replaces membership only, keyed on the task id and the run, so a new run is a new row and doesn't inherit the old row's details. Claude's control requests still take the raw task id, so a replacement between the driver's enqueue and Claude's handling can't be ruled out without Claude validating the run.
