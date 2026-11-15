# A Workspace syncs as a whole, leased to one Machine, with its code in a git bundle

Superseded by ADR 0189. A Workspace now lives on one Environment and changes Environment only by a Move the user asks for, and Ensemblr no longer uses the Sync server, a lease or Collaborators. The text below is kept as the record of the earlier decision.

The user wants to start work on one Machine, carry on with it on another, and share it with Collaborators. Concierge already syncs a Task: events through the Sync server (ADR 0073), Scratch and transcripts as blobs (ADR 0074), and a turn leased to one Machine (ADR 0077). A Workspace is harder: several sessions share one worktree, and code that isn't on origin has to move with it. Concierge never moves Folders (ADR 0076), and Ensemblr 0.2 ruled sync out (Ensemblr 0.2 ADR 0019).

## Decision

**What another Machine needs is an event; everything else stays local.** If another Machine needs a piece of state to carry on with the workspace, it is an event in the event log both apps share (phase 3): the workspace's record, branches, board column, names, linked issue, pull request, review comments, sessions and their settings. A user's personal `settings.toml` overrides, the Infisical account they picked, terminal and run state, and caches stay in the Machine's local store.

**One Machine holds a Workspace's lease.** The server leases the whole Workspace, not a single turn, because every session in it writes to the same worktree. While a Machine holds the lease, its turns, terminals and run scripts are the only ones that change the worktree. Every other Machine shows the workspace as working on that Machine.

**A message from another Machine waits, then the lease moves.** It waits until the holder is idle: no turn running, no queued job. Then the holder releases the lease, the sender's Machine claims it, and the message goes out from there. A user who wants it sooner can stop the holder's work from any Machine.

**The code travels as a git bundle.** On release, the holder commits the worktree's uncommitted and untracked files to a private ref and writes a bundle of everything origin doesn't have: unpushed commits, that ref, and `refs/ensemblr/checkpoints/*`. The bundle goes up as blobs (ADR 0074). The claimer fetches it into its own clone and restores the worktree, leaving the WIP as uncommitted changes again. Sync never pushes to origin.

**`.context/` travels like a Scratch.** Plans, attachments and the compute-queue logs go up and come down as ADR 0074 describes.

**Some things stay on their Machine.** Gitignored files (`.env`, `node_modules`, build output), terminals and running processes don't move. The setup script rebuilds what's missing on the new Machine, and run scripts restart there.

**Each Machine maps a Project to its own clone.** It uses the clone the user mapped, as ADR 0076 maps Folders, or clones from the remote on first use.

**An offline holder never loses work.** If the holder stops answering, the server releases the lease after a timeout, as ADR 0077 does for a turn. When that Machine comes back, whatever it changed after the lease left is kept as a separate snapshot ref, never written over.

**Credentials never travel** (ADR 0066). Each Machine signs in to Linear, Infisical and its Harnesses for itself.

**One Sync server and one Account serve both apps.** Collaborators join a Workspace through its events, as ADR 0086 has them join a Task.

This supersedes Ensemblr 0.2 ADR 0019 and the cloud workspaces part of ADR 0020.

## Considered options

- **Lease each session's turn, as Concierge does.** Two Machines could then run turns in one worktree at once, and neither copy would be right.
- **Push WIP to a hidden ref on origin.** It is simpler, but it puts unfinished work on GitHub and needs a remote. The user chose the bundle on 2026-10-23.
- **Sync the worktree file by file.** It would copy `node_modules` and build output, and race with a running build.

## Consequences

- Moving a workspace costs one bundle upload and download, sized by the work that isn't on origin.
- `.env` files don't travel. A workspace that depends on one needs it on each Machine, or the value comes from Infisical.
- The shared event log, the server's lease and blobs all have to accept a Workspace as their subject, not only a Task (phase 3, phase 16).
