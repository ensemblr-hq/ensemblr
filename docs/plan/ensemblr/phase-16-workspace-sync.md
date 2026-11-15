# Phase 16: Workspaces sync between Machines

> Removed in phase 19 (ADR 0189). Kept as history.

- Linear: [TSC-328](https://linear.app/theswisscheese/issue/TSC-328)
- Milestone: M6 Sync
- Depends on: [phase 3](phase-03-shared-event-log.md), [phase 6](phase-06-agent-sessions.md), [phase 10](phase-10-review-and-prs.md)
- ADRs: 0102, 0104, 0106, 0108, 0113, 0116, 0123
- Concierge ADRs: 0011, 0065, 0066, 0070, 0073, 0074, 0076, 0077, 0079, 0086, 0087, 0089
- Crates:
  - Shared: `ensemblr-event`, `ensemblr-sync`, `ensemblr-server`, `ensemblr-crypto`
  - Ensemblr: `ensemblr-daemon`, `ensemblr-core`, `ensemblr-app`
  - Concierge: its daemon and store must keep working against the server once it's generalized

## Goal

The user starts work in a workspace on one Machine and continues it on another, with the same branch, the same uncommitted files and the same agent sessions. Another Account can collaborate on a workspace. Ensemblr and Concierge share one Sync server and one Account.

## Work

- **Generalize the server and the client** (ADR 0113).
  - Events and leases are keyed on a subject (kind plus id) instead of `TaskId`. Concierge keeps Task subjects.
  - Write a migration for existing servers, and test it against a copy of a database from Concierge's phase 19 fixtures.
  - Blobs are already per Account and stay as they are.
- **One Account for both apps.** The Ensemblr daemon is a Machine of its own. It signs in with the mailed code (Concierge ADR 0070), against the same server Concierge uses.
- **What becomes an event** (ADR 0113's rule: anything another Machine needs to continue the workspace).
  - Events: the workspace record, board column, names, branch and base, linked issue, PR link, review comments, Viewed marks, chat tabs and their session ids, Plan Mode and AFK per chat, and unread marks.
  - Local to the Machine: terminals, run state, personal overrides, Linear and Infisical accounts, caches.
- **The lease.**
  - One Machine holds a workspace at a time.
  - Sending a message from another Machine claims it. While the holder has a turn or a run script going, the message waits (Concierge ADR 0077). Once the holder is idle, it releases.
  - If the holder stops answering, the server lets the lease go after a timeout. Whatever that Machine changed afterwards is kept as an Orphaned ref, `refs/ensemblr/orphaned/<workspace>/<machine>/<utc>`, and is never overwritten.
- **Release.**
  - Build one git bundle. It holds the commits that aren't on origin, a WIP commit for uncommitted and untracked files (built with a temporary index, skipping gitignored files), and the checkpoint refs.
  - Upload it as blobs (Concierge ADR 0074), within the server's per-file limits. A workspace that can't fit can't move, and says why.
  - Write a `WorkspaceReleased` event naming the blobs, the base commit and the branch.
- **Claim.**
  - Fetch the blobs.
  - Make sure the Project exists on this Machine: map it to a local clone (Concierge ADR 0076), or clone it from its remote into the root on first use.
  - Create or refresh the worktree for the branch, apply the bundle, restore the WIP as unstaged changes, and restore the checkpoint refs.
  - If this Machine's own copy has changes that never went up, snapshot them first.
- **`.context/`** travels like Concierge's Scratch (Concierge ADR 0074): as blobs plus events, with the same size limits and path safety.
- **Sessions.**
  - Claude Code transcripts move as Concierge ADR 0074 describes, Codex rollouts as ADR 0087 describes, and Pi sessions as ADR 0089 describes.
  - Each one lands in the session directory for this Machine's worktree path.
  - If the shared Pi driver doesn't move sessions yet, build that there, for both apps.
- **Collaborators** (Concierge ADR 0086).
  - Invite another Account by email address. The invited Account has to exist on the same server.
  - A Collaborator's turns run on their own Machines, with their own Harness logins, and start in Approval required. They share the workspace lease.
- **UI.**
  - A workspace shows which Machine holds it, with a **Move here** action and the lease state. Sync status sits in the sidebar footer.
  - New actions go into the command table so the macOS menu bar stays complete.

## Done when

- **Move between Machines.** In an integration test, two daemons and one server run in temp dirs.
  - On Machine A, a fake-harness turn edits files and leaves some of them uncommitted.
  - Machine B claims the workspace and has identical files, branch, checkpoint refs and session.
  - B's next turn resumes the same session.
- **Busy holder.** A message sent from B while A is busy waits, then runs on B after A releases.
- **Timeout.** When the lease times out, A's later changes end up as an Orphaned ref and nothing is lost.
- **Concierge.** All of Concierge's sync and collaborator tests still pass against the generalized server, and so does the migration test.
- **Shared gates.**
  - `nix develop -c just check` is green for both apps, and `just mac-check` passes on the Mac.
  - `just bench` is within every ADR 0108 budget while sync rounds run, with the summary in `docs/plan/ensemblr/bench/phase-16.md`.
  - On loopback, releasing and claiming a workspace with 1,000 changed files takes under 10 seconds.
- **UI checks.**
  - Every new view went through the `design-taste-frontend` skill, and its findings are fixed.
  - `just ui-snapshots` covers those views at the minimum size, 1280x800, 1440x900, 1920x1080 and 2560x1440, in light and dark, with Linux and macOS chrome.
- **Isolation.** Tests run in temp dirs and against servers in temp dirs. Nothing touches `~/Ensemblr`, `~/.config/ensemblr`, Concierge's state or the user's real Sync server.
- **Linear issue.** TSC-328 is In Review, never Done, with a comment listing what's done, the bench numbers, the snapshot paths and the assumptions made.
