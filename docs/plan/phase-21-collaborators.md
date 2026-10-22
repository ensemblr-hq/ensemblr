# Phase 21: Collaborators

- Linear: [THE-286](https://linear.app/theswisscheese/issue/THE-286)
- Milestone: M7 Sharing
- Depends on: [phase 19](phase-19-sync-through-the-server.md)
- ADRs: 0001, 0004, 0065, 0066, 0086
- Crates: `concierge-server`, `concierge-sync`, `concierge-daemon`,
  `concierge-store`, `concierge-event`, `concierge-protocol`,
  `concierge-client`, `concierge-core`, `concierge-app`, `concierge-cli`

Changed by [THE-310](https://linear.app/theswisscheese/issue/THE-310)
(ADR 0098): an invitation seals the Task's keys to the invited Account,
removing a Collaborator moves the Task to a new key, and the Collaborator
list shows each Account's key fingerprint.

Built on 2026-10-21 as ADR 0086 records:

- Who shares a Task is in its events, `CollaboratorInvited` and
  `CollaboratorRemoved`, and the server derives it from them. The daemon
  finds the invited Account on the server first.
- The server passes a shared Task's events in each pull's `shared` list,
  with a cursor per receiving Machine and Task that the next pull
  acknowledges.
- Each Machine's fold takes from another Account's events only what belongs
  to the Task; a Task another Account started folds as Sandboxed with Ask.
- One turn lease per shared Task, under the Account that started it.
- Scope added on 2026-10-21: the Task reads like a group chat. The
  composer says when someone types, through the server and never stored,
  and a turn elsewhere shows whose message it is working on.

## Goal

The user invites another Account on the same Sync server into a Task. Both
see the Task on their own Machines, and either can send its next message.

## Work

- Invite by email address from the Task. The invited Account has to exist on
  the same server. Only the Account that started the Task invites and removes
  Collaborators.
- The server passes a shared Task's events, Scratch and Claude Code session to
  each Collaborator's Machines, and nothing else from the inviting Account.
  Those events reach them with gaps in their Machines' numbering, so the
  server keeps a cursor per receiving Machine (ADR 0066).
- Each turn runs on the sender's Machine, with the sender's own Claude Code
  login, Connectors, Access level, Approval mode and Grants (ADR 0066). A
  Collaborator starts at Sandboxed with Ask.
- The history names who sent each message, and while a turn runs the Task
  shows whose it is.
- Only a Task outside every Project can have Collaborators.
- Removing a Collaborator stops the Task reaching their Machines. What they
  already received stays there.

## Done when

- Two Accounts on one server share a Task, each sends a turn from their own
  Machine, and each turn runs on that Machine's Claude Code login.
- A Collaborator's turn can't reach the inviter's Folders, and runs Sandboxed
  until the Collaborator picks another Access level.
- A removed Collaborator's Machines stop receiving the Task.
- The Invite action is unavailable for a Task in a Project.
