# Phase 22: Harness activity, background work and the goal

- Linear: [TSC-412](https://linear.app/theswisscheese/issue/TSC-412)
- Milestone: M4 Agents and control
- Depends on: [phase 8](phase-08-timeline-and-composer.md), [phase 11](phase-11-agent-modes.md) and [phase 21](phase-21-child-worktrees.md)
- ADRs: 0210, with 0105, 0115, 0121, 0122, 0203, 0208
- Crates: `ensemblr-harness`, `ensemblr-claude`, `ensemblr-codex`, `ensemblr-fake-harness`, `ensemblr-core`, `ensemblr-protocol`, `ensemblr-client`, `ensemblr-daemon`, `ensemblr-app`

## Goal

Claude Code and Codex run work that outlives a turn: Claude's background tasks of every kind, Codex's background terminals, and the `/goal` each Harness keeps. Ensemblr shows none of it, and the user can't stop any of it. This phase gives both Harnesses one place in the UI where the user sees that work, reads a task's output, stops one task and sets, pauses or clears the goal.

The daemon holds all of it as live Session state. The app presents it.

## Decisions

The user asked, on 2026-11-27, for a way to display, monitor and cancel Claude Code's and Codex's background work and `/goal`, with a native place for both in the UI. The rest were made without the user and are in ADR 0210 and logged in `ASSUMPTIONS.md`.

## Revision 1: Claude Code reports no goal to an SDK host

The first Claude probes (CLI 2.1.332) showed that `active_goal` arrives only on Claude Code's Remote Control path. A host that drives the CLI over stream-json gets no goal frame and no hook event, even with `--include-hook-events`. So on Claude:

- Ensemblr shows no Claude goal. The daemon never builds goal state from what it sent. The strip's goal half appears for Claude only if an `active_goal` frame arrives, from Remote Control or from a later CLI, and the driver already parses that frame.
- Set Goal… and Clear Goal still work, through `/goal <objective>` and `/goal clear` as user messages (capability: slash command). The command's own output appears as a `CommandOutput` timeline entry, and that is all the user sees of a Claude goal on 2.1.332.
- With no goal shown, Set Goal… opens the editor from the strip, which appears for the editor and goes away when it closes, or from the palette. Clear Goal stays enabled on Claude because Ensemblr can't know whether a goal is set, and its tooltip says so.
- Claude's goal fields (iterations, last reason) in the Scope below describe what a reported goal would show. Codex's goal is unchanged.

## What review added

Two council loops reviewed the code and the UI. They added these rules, which the Scope and Function below already include where they change a line:

- Rows and requests carry their run. Claude Code resumes a task in the same process under the same task id with a new run id, so a task id isn't unique across runs. A row carries its run (Claude's `run_id`, Codex's process id), and `StopBackground` and `ReadBackgroundOutput` name it. The daemon's actor answers "gone" for a run that isn't current, and the Claude driver checks the expected run again when it dispatches a stop or an output read, so a request that lost the race sends nothing to Claude. A Claude request still names the raw task id, so a replacement between the driver's enqueue and Claude's handling remains possible.
- Foreground tasks stay out of the registry and the timeline. A start with `is_backgrounded: false` adds no row and no Started or Ended entry. It already shows as a tool call, and a later move to the background, or a snapshot, adds the row. The daemon lists the calls of such shells for the app, whose user can move them (ADR 0329, PS-534).
- A snapshot replaces membership only. A task that stays keeps its start time, usage, last tool, summary, command and Paused or Stopping state, unless the snapshot carries its own value. A new run is a new row.
- A stop that times out can be retried. The row leaves Stopping after 10 s and says the outcome is unknown, and Stop is enabled again. Nothing retries on its own.
- A deferred Claude Clear has a 30 s deadline. Clear while a turn runs waits for the interrupted turn's Result before `/goal clear` goes out. If the Result doesn't come in 30 s, the request fails with its typed failure.
- Entries carry the task's description, filled by the daemon, so a Started or Ended row names its task after an app restart.
- The background popover stays open after the last task ends, so its final output and Copy remain until the user closes it.
- Reading a tail never blocks the Session actor: it has a 5 s deadline and at most one read in flight per task.
- The tab strip reserves room for the overflow control's activity marks, and Stop's tooltip names its task.

Two failures on `master` surfaced while running the gates, and the user asked to fix them in this phase: the bench's JSON fixture lacked `environments`, and the vendored `gpui-fast-apple` shader had an unused `stage` that failed `just doctor`. The fixture now writes `environments`, and `vendor/gpui-fast-apple.patch` makes `stage` compile only where it is used.

## Scope

In:

1. **Background work registry**, per Session, held by the daemon: Claude Code's tasks of every `task_type` (`local_agent`, `local_bash`, Monitor, `local_workflow`, `mcp_task`, anything else as Other) and Codex's background terminals.
2. **Stop ends the turn only.** Claude: `initialize` declares `perTaskStopAffordance: true`, but only on a CLI version known to honour it. Otherwise the Session's capability says Stop also ends background work, and the Stop tooltip says so. Codex: `turn/interrupt` already spares terminals.
3. **Stop one task.** Claude `stop_task` (`Session::stop_background`), Codex `thread/backgroundTerminals/terminate`. A Codex Subagent has no stop, and its row says why.
4. **Live output tail** of one task, read only while the user looks at it: the last 8 KiB, polled at most once a second while that task's output is open, plus once when it ends. At most 16 tails per Session and 2 MiB across the daemon. Plain text with control sequences stripped.
5. **The goal**, on both Harnesses: objective, status, and what the Harness reports (Claude's iterations and last reason; Codex's tokens used, token budget and elapsed time).
   - Set from the goal editor or with `/goal <objective>` typed in the composer. Clear is always offered while a goal exists. Pause and Resume exist on Codex only.
   - Claude has no goal API, so the daemon sends `/goal <objective>` and `/goal clear` as user messages. A Clear while a turn runs interrupts the turn first. Claude Code 2.1.332 reports no goal state to an SDK host (Revision 1), so Ensemblr shows a Claude goal only if a frame reports one.
   - Codex has no slash commands, so the daemon turns a composer message that starts with `/goal` into the native call.
6. **Command output entry.** Claude's local command output becomes a bounded Markdown timeline entry, so `/goal`, `/usage`, `/context` and `/mcp` answer. This is where a Claude goal's answer shows. A long output keeps its preview and a "Show N more lines" disclosure.
7. **Timeline lifecycle.** Background work that isn't a Subagent gets its own Started and Ended entries, and a shell no longer ends as `SubagentEnded`. Goal set, cleared, reached, paused and resumed are notices. Since ADR 0330 (PS-535) an Ended entry also keeps the command, the exit code, the run time and the last 8 KiB of output, and its row opens like a tool call.
8. **Marks.** The chat tab and the Agents panel row show a background count and a goal glyph.
9. **Power.** Running background work keeps the Machine awake like a running turn.

Out, each a follow-up:

- API retry, status and warning notices.
- Codex plans, and Claude's `TaskCreate` and `TaskUpdate` tools in the task list.
- `/loop`, `ScheduleWakeup` and Cron.
- Hook events.
- MCP reconnect, sign-in and elicitation.
- Stop all.
- Move to background.
- The `ProposeGoal` card.
- A confirmation when closing a tab with work running.
- Codex's client-launched processes (`command/exec`, `process/*`).

Follow-ups that came out of the work, beside that list:

- Claude's goal progress (iterations, last reason) once Claude Code reports `active_goal` to SDK hosts. The driver already parses the frame.
- Set Goal on a Session whose Harness isn't running. Typing `/goal …` in the composer works.
- An "Open chat" link from a background Subagent row where its chat is known. A Subagent's entries live in the parent's timeline under its call, so the popover has nothing to open, and the app has no action that reveals a call in the timeline.
- A guarantee against a task replaced between the driver's enqueue and Claude's handling of a stop. It needs Claude's control protocol to accept and validate the expected run.

## Placement

An **activity strip** sits just above the composer, inside the composer's reported height, drawn like the queue strip. It stays visible when an approval or a question replaces the composer, and it is absent when there is no goal and no background work. Sub-agent tabs show it above their read-only strip.

- One line, 28 px. On the left the goal trigger: the objective on one line, then the status, with usage when there is room. On the right the background trigger: `<n> running`, or `Status unknown` after the daemon lost contact with the Harness. An empty half is absent. Nothing ticks in the collapsed line.
- At 960×600 both triggers stay. Usage drops first, then the objective truncates.
- The background trigger opens a popover anchored to it: a list of tasks (kind icon, description or command, elapsed time, last tool or one-line summary, state) and a detail area for the selected task with its output tail and a visible Stop button. The output follows new text until the user scrolls back, and has Copy.
- The goal trigger opens a popover with the objective, the exact Harness status, usage, the last reason (Claude) and the actions Edit, Clear, and Pause or Resume (Codex). Edit and Set goal open the editor form in the same popover.
- The timeline holds the Started and Ended entries, the goal notices and the command output.
- The chat tab and the Agents row show a 12 px glyph and count while background work runs, and a goal glyph while a goal is active. In the Agents row they sit before the worktree mark (ADR 0208). The sidebar shows nothing new.

## Function

- Stop (the existing binding) ends the turn only, where the capability says so.
- Stop one shows "Stopping…" until the task's end arrives or a snapshot drops it. A task that ended first shows its real outcome. A stop for an id already gone answers Done. A stop that times out leaves Stopping after 10 s: the row says the outcome is unknown and Stop is enabled for a deliberate retry. Nothing retries on its own, and the next snapshot settles the row. The actor ignores a second stop for a task already stopping. A stop or an output read names the run it acts on, and one for a run that isn't current answers "gone".
- The registry and the goal are live state and aren't logged. A daemon restart ends the Harness's process group (ADR 0203), so the registry starts empty, and timeline entries remain as history. On resume Codex re-reads the goal and the terminal list, and Claude shows only what it reports again. A recorded goal never shows as current until the Harness confirms it.
- The Codex driver lists terminals (all pages before removing absent ones) at turn end, on resume, after a stop, and every 5 s while any remain. A terminal that vanished without an outcome ends as "Ended".
- Stopping work and pausing or clearing a goal are user actions, not agent tool calls, and are allowed in every mode, AFK included. Setting or resuming a goal goes through the check a sent message goes through, so Plan Mode's review refuses it the same way. None of the new operations go on the agent control table (ADR 0122).
- Capabilities are per Session, and per task where they differ: goal (native, slash command or none), stop task, read output, and whether an interrupt spares background work. An unsupported one is absent or disabled with its reason. Pi and older CLIs are unsupported, and a Codex method that answers method-not-found turns its capability off.
- A new command table, `command/activity.rs`, with one line in `command::TABLES`: Show Background Work, Set Goal…, Clear Goal, Pause Goal, Resume Goal. No new global shortcut. In the task list ↑ and ↓ select, ↵ shows output, ⌫ stops the selected task and Esc closes and returns focus.

## Contract

Harness-neutral, in `ensemblr-harness`: `BackgroundKind`, `BackgroundStatus`, `BackgroundTask`, `Background` (Started, Progress, Updated, Snapshot, Ended), `GoalStatus`, `Goal` and `Event::Goal`. The `Session` trait keeps `stop_background` and gains `background_output` and `change_goal`, both refused by default. Existing callers of `Background::Started` and `Ended` keep compiling.

Core: `EntryKind::Background`, `EntryKind::CommandOutput` and five goal notices. Old `SubagentEnded` rows stay readable.

Protocol (the version moves): `SessionSummary.activity`, `SessionChange::Activity` and the requests `StopBackground`, `ReadBackgroundOutput` and `ChangeGoal`, failing with the existing codes (ADR 0115). The daemon coalesces progress to at most once a second per Session.

Client: one method per request. App: `model/chat/activity.rs`, and fake daemon fixtures for every state.

## Parts

Order: N0 and D1 first in the root worktree. Then N1, N2 and N3 in one child worktree, `backend`, while N4, U1 and U2 run in the root worktree. Then the merge, `just check`, the review loop, snapshots, the design review and the pull request. The briefs are in `.context/p22/` of the phase's Workspace.

| Part | Holds | Depends on |
| --- | --- | --- |
| N0 contract | The harness event and trait types, core entries, protocol, client, the app's plain model and the fake daemon's fixtures, with the smallest stubs that keep the workspace compiling. | |
| D1 docs | This file, ADR 0210, the README row, `PROGRESS.md`, `ASSUMPTIONS.md` and the Linear sub-issue. | |
| N1 Claude driver | `ensemblr-claude`: the new events, `perTaskStopAffordance`, `stop_task`, `get_task_output`, goal through `/goal` messages. | N0 |
| N2 Codex driver | `ensemblr-codex`: terminals, the output ring, `thread/goal/*`, `thread/backgroundTerminals/terminate`. | N0 |
| N3 daemon | The registry, normalize arms, the operations, power facts, coalescing, the Codex `/goal` interception, the fake Harness and its bench scripts. | N0 |
| N4 app state | `state/chat/activity.rs`, the output poll, and `command/activity.rs` with its handlers. | N0 |
| U1 strip | The strip, its two popovers and the goal editor, in the composer and the sub-agent view, with snapshot scenes. | N0, N4 |
| U2 timeline and marks | The Started, Ended and command output rows, the tab mark, the Agents row mark, with snapshot scenes. | N0 |

## Tests

- Harness: the Claude and Codex fixtures for every event, `Snapshot` replacing the set, `Updated` with an error, and a CLI that doesn't honour `perTaskStopAffordance`.
- Core: old logs without the new entries.
- Daemon: the registry's folds; stop races (the end arriving first, an id already gone, a timeout, a second stop while stopping); the output caps; a restart starting empty; power facts while only background work runs; the Codex `/goal` interception; the mode rules, with Plan Mode refusing Set and Resume and AFK allowing Stop and Clear.
- Protocol and client: the round trip of each new request and change.
- App: view-model tests for the strip's states, the marks and the command table, and the snapshot scenes.

## Done when

- A user running a Claude Code Session with a background shell and a goal sees the shell in the strip, reads its output, stops it, and sets and clears a goal with `/goal` and sees the command's answer in the timeline, without ending the turn. Claude's goal state shows in the strip only if Claude Code reports it (Revision 1).
- The same works for a Codex Session with a background terminal and a goal, including `/goal` typed in the composer.
- `just check` passes. `just mac-check` isn't run from this Mac, which ran `just check` itself; the Linux check is open for a Linux machine.
- `just bench` stays within every budget, with the fake Harness's scenario gaining background work, written up in [`bench/phase-22.md`](bench/).
- `just ui-snapshots` renders the strip, the popovers, the editor, the timeline rows and the marks at every size, light and dark, on both chromes.
- The sub-issue is In Review with what was done, the bench numbers, the snapshot paths and the assumptions made.
