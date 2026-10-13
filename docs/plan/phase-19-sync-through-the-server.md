# Phase 19: Machines sync through the Sync server

- Linear: [THE-284](https://linear.app/theswisscheese/issue/THE-284)
- Milestone: M6 Machines sync
- Depends on: [phase 18](phase-18-machines-sync.md)
- ADRs: 0006, 0007, 0011, 0014, 0065, 0066, 0073–0079
- Crates: `concierge-daemon`, `concierge-store`, `concierge-sync`,
  `concierge-server`, `concierge-core`, `concierge-app`

Built on 2026-10-13 as ADRs 0073 to 0079 record:

- Events replicate in rounds through `/v1/events`, and a late event rebuilds
  only the Task, Project, Automation or Run it touches (ADR 0073).
- Scratch files and Claude Code transcripts travel as blobs that a new
  `files` group of events names. A transcript goes up as the parts appended
  to it (ADR 0074).
- Instructions and Memory merge three ways, with `diffy`, and a conflict
  keeps the older version as a Conflict copy (ADR 0075).
- Each Machine maps a Folder to its own path with a `FolderMapped` event
  (ADR 0076).
- The server leases a Task's turn to one Machine, with a lease number per
  grant, and a message written elsewhere waits in memory (ADR 0077).
- An Automation's Home machine was already part of the Automation; "Run now"
  elsewhere goes through `/v1/runs` (ADR 0078).
- Removing a Task from the server for good is decided in ADR 0079 and built
  in [phase 20](phase-20-published-copies.md).

## Goal

An Account's Machines keep Projects, Instructions, Memory, Automations, Task
history and every Task's Scratch in sync through the Sync server, and any of
them can send the next message in any Task.

## Work

- Replicate the event log from [phase 3](phase-03-task-history-store.md)
  through the server. Each Machine says what it holds as one number per
  Machine, and the server sends the rest. Refuse events stamped too far ahead
  of the server's clock. When an event sorts before ones already applied,
  re-apply the projections from that point (ADR 0011).
- Scratch: upload new and changed files as content-addressed blobs when a turn
  ends, and fetch them on the other Machines. A file over the server's limit
  stays where it is, and the other Machines show it as being there.
- Claude Code sessions: sync each Task's transcript and put it where the local
  `claude` looks for it. Claude Code files sessions under a path built from
  the working directory, and that path differs between Machines.
- Instructions and Memory: try a 3-way merge first. When the same lines
  changed on both sides, the newer version wins, the other is saved as
  `CLAUDE.conflict-<machine>.md`, and the Project shows a badge.
- Folders: each Project, and each Task that attached a Folder itself, maps its
  Folders to a path per Machine. An Output in an unmapped Folder shows which
  Machine it is on, with no preview. The Composer warns about an unmapped
  Folder before sending: map it, or send without it.
- Turns: the next turn runs on the Machine that sent its message (ADR 0066).
  The server gives a Task's turn to one Machine at a time, and lets it go
  after a timeout when that Machine stops answering. The other Machines show
  the Task at work there and hold their messages until the turn ends.
- Automations run only on their Home machine. "Run now" from another Machine
  goes through the server.
- Remove `Pairing` from `concierge-core`.
- Decide, in a new ADR, how the user removes a Task from the server for good,
  since the log never deletes (ADR 0065).

## Done when

- Two Linux Machines on one Account sync a Project with its Memory, resolve a
  conflicting Instructions edit as described above, and each continues a
  Task the other started, Scratch included.
- A Machine that was offline for a day catches up when it comes back.
- A message sent while the other Machine runs a turn waits, then runs on the
  Machine that sent it.
- The same checks pass between a Mac and a Linux Machine.
