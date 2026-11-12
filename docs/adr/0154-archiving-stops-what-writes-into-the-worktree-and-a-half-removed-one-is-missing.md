# Archiving stops what writes into the worktree, and a half-removed one is Missing

Archiving a Workspace removes its worktree once its work is kept (Ensemblr 0.2 ADR 0027, phase 4). Phase 5 left the Workspace's Sessions running through it and only logged that they did, and nothing stopped its compute-queue jobs. On 2026-11-10 the owner archived `short-names` in Concierge while its agent's queued `cargo` build was still writing `target/`. The snapshot and `.context/` were kept, then `git worktree remove` deleted the checkout's `.git` and its admin folder and failed with "Directory not empty". The daemon put the Workspace back to Ready, so it was live with a folder git no longer knew: archiving again failed at the snapshot, restoring refused it as not archived, and a daemon restart called it Ready again because the folder was there. Another archived Workspace, `couperin`, got a `.context/compute-queue/` folder written into its removed path by a job's log. The app showed none of it: it never read the Workspace's `WorkState`, so the user could keep working in a Workspace that was being archived.

## Decision

**Archiving and deleting quiesce the Workspace before they touch its worktree.** Right after the state turns `Archiving` (or `Deleting`), the daemon stops the setup script, stops the Harness of each of the Workspace's Sessions without closing them (each stop waits at most ten seconds), cancels the Workspace's compute-queue jobs, and closes its terminals and their control token. A Session's next message after a restore resumes its conversation, as after a daemon restart.

**Nothing starts in a Workspace that is going.** Starting a Session's Harness is refused with `WorkspaceBusy` while the Workspace is `Archiving` or `Deleting`, and with `NoLiveWorkspace` while it is `Missing`. Terminals and the compute queue already refused both.

**A worktree is a folder whose `.git` leads to a git directory.** `workspaces::is_worktree` is the one test. A live Workspace without one is `Missing` when the daemon starts and whenever it checks again, whether the folder is gone or only its `.git` is.

**git's partial removal is not a failed archive.** git deletes the checkout's `.git` and admin folder even when a write into the folder fails the rest of `git worktree remove`. When the command fails but the folder is no longer a worktree, the daemon sweeps what is left and records the archive. When an archive or delete fails with the worktree gone anyway, the Workspace is `Missing`, never `Ready`, and the archive folder nothing recorded is removed.

**A `Missing` Workspace archives.** There is no checkout to snapshot, so archiving runs no archive script and keeps no files. It records the archive ref an earlier attempt left at `refs/ensemblr/archived/<id>` when the branch stays, so a restore applies that snapshot if the branch still ends where it started. The residue in the folder is swept and counted in the bytes reclaimed.

**The daemon sweeps an archived Workspace's residue as it starts**, through the same `sweep`, which never touches a folder that still holds a `.git` or lies outside the root's `workspaces/`.

## Considered options

- **Move the worktree aside before removing it.** A rename is atomic, so `git worktree remove` would never see a write. But a build that keeps running writes to absolute paths and puts its output back at the old place, and an agent keeps editing files that are about to go. It also does nothing about the user working in a Workspace being archived.
- **Close the Sessions instead of stopping their Harnesses.** Closing records them closed and drops their queues, so a restored Workspace would come back with every chat tab ended. Stopping keeps them as they were.
- **Refuse to archive while an agent works.** Safe, but the archive-on-merge close-out runs when a merge is noticed and can't wait for the user to stop the agent, and the user who asks to archive has decided the work is done.

## Consequences

- `sessions::keep_running` is gone; `sessions::stop_workspace` and `compute_queue::workspace_closed` replace it. Archive-on-merge quiesces the same way, since it calls the same `archive`.
- An agent working in a Workspace when it is archived loses the turn it was in. Its conversation stays and resumes after a restore.
- The app has to show `Archiving`, `Restoring`, `Deleting`, `Creating` and `Missing` and keep the user out of a Workspace that isn't Ready; ADR 0155 covers that.
- A Workspace left like `short-names` by an older build becomes `Missing` at the next daemon start, and archives or restores from there. The archive folder the failed attempt kept stays where it was, unrecorded.

Update (ADR 0173): archiving takes the snapshot even when it deletes the branch, so a Missing Workspace records the ref an earlier attempt left whether or not the branch goes, and restore recreates a deleted branch from the snapshot's parent.
