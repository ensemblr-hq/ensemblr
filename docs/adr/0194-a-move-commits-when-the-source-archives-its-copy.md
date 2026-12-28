# A Move commits when the source archives its copy

Amended 2026-12-28: a Move back puts the kept files back. See [A Move back](#a-move-back).

Builds on ADR 0189 and ADR 0193.

ADR 0189 says a Workspace lives on one Environment, and that a Move sends it to another: its Workspace bundle and its Sessions, with the copy left behind archived. Daemons never talk to each other, so the app holds a client for each side and drives the Move. Between "the target has the files" and "the source has let go" there is a step where either side can fail, or the app can lose a connection. A Move must never lose a Workspace, and it must never leave two live copies that the user would work on both of.

## Decision

**The source's `Finish` is the commit point.** A Move runs Check, Prepare, Receive, Read and Write in a loop, Apply, Finish, Commit. Before `Finish`, any failure rolls back: the app calls `Discard` on the target and `Abandon` on the source, and the source is live as it was. After `Finish`, the Move only rolls forward. The target holds everything it staged on disk, and `Commit` is idempotent, so the app retries it, or another app connected to both Environments asks the source's `Status` and finishes it. Apply makes the worktree, the refs, `.context/` and the transcripts but writes nothing to the log, so a staged arrival isn't a Workspace yet.

**Why the source goes first.** If the target committed first and the source archived second, a failure between them would leave two live copies. With the source first, the same failure leaves one archived copy, which the user can restore, and one staged copy that the next connection finishes. The window costs a delay, never a duplicate.

**The source holds the Workspace from Prepare until `Finish` or `Abandon`.** A held Workspace has `WorkState::Moving` and refuses what would change its files or start work in it with `MoveFailure::Moving`: sending a message, starting a Session, starting a terminal, restoring a checkpoint, archive, restore and continue. Reads pass. The hold is checked in two places, in `ops::answer` before routing and at the choke points a turn, a terminal or a compute-queue job goes through, so a turn started from inside the daemon is refused as well. It is set before the busy check, under the Workspace lock, so a message can't slip in between, and lifted if the check finds work. It expires after ten minutes without a `Read`, `Status` or `Finish` for that Move, which abandons it; a late `Finish` answers `MoveFailure::Expired`.

**What refuses a Move.** A turn that is starting, running or waiting for an approval or an answer; messages queued for a Session; a run script; the setup script; a compute-queue job. The dialog lists each reason and offers no button to stop it. Terminals that are shells stay open and don't move. What is typed into one after Prepare isn't moved, and `Finish`'s archive still snapshots it on the source.

**The package is one file.** The source writes `<data>/moves/out/<mv>.pack`, readable by the user alone, and answers its size and SHA-256. It holds the Workspace bundle, the files of `.context/` with links, sockets and pipes left out and listed in the manifest, the Sessions' transcripts, and `state.json` with the Workspace's events and local rows. One file keeps the transfer to one offset and one hash, and it resumes by offset. The format is the daemon's own, about 150 lines, so no `tar` or `zstd` dependency is added. Its reader refuses an absolute name, `..`, an empty component, a name over 4096 bytes, a name that comes twice and a truncated file, and everything it places goes through the bundle code's path checks.

**Size and transfer.** A package may be at most 4 GiB; Prepare refuses above it and names the five biggest parts so the dialog can say what to clean up. The target refuses a package when its free space is under twice the size plus 512 MiB. `Read` and `Write` move at most 8 MiB as base64, one frame each, so the app holds one chunk at a time and memory doesn't grow with the package.

**The target never moves a branch it has commits on.** Before it writes anything, Apply refuses a branch that is checked out in another worktree and a branch that isn't an ancestor of the bundle's head. The archive a Move makes keeps the branch, whatever the settings say about deleting cut branches.

**Events and rows travel with the Workspace.** The source exports every event of the Workspace's Subject unchanged. The target takes them in with `Continuity::Gaps` and appends its own `Arrived { project, from, mv }`, which comes last, so the fold takes the target's Project from there. The source writes `MovedAway { to, machine, mv }` in the same transaction as its ledger entry. `Restored` and `Arrived` clear `Workspace.moved_to`. The rows of `timeline`, `branch_points`, `session_allowances`, `session_connectors`, parked `queued_messages` and `comment_positions` go in with the events in one transaction at `Commit`. Places, setup marks, terminals, archives, Session links, pull request caches and the control layer's ledger stay behind.

**A moved-away copy can be restored.** The target may be gone for good, so Restore is allowed after a question. It appends `Restored` and marks the Move `Reclaimed` in the same transaction, so a later `finish_pending` discards the target's staged arrival instead of making a second live copy. A move back puts the files the archived copy kept into the Workspace again, then removes that copy's local leftovers; its events stay in the log. See [A Move back](#a-move-back).

**Both ledgers survive a restart.** `moves_out` and `moves_in` keep each Move's state, so `Status` still answers. A target that restarts discards an arrival it was applying, using the list of what Apply made, and sweeps one still receiving after an hour. An applied arrival waits for an app however long it takes.

**The wire is protocol 29.** One new request, `Request::Move(MoveRequest)`, with its answer `Response::Move(MoveResponse)` and refusal `Failure::Move(MoveFailure)`, plus `WorkState::Moving` and `WorkspaceSummary.moved_to`. The client's orchestration, `ensemblr_client::move_workspace::{move_workspace, finish_pending}`, lives beside `across` so it is tested against two real daemons without GPUI. The CLI holds one daemon and gets no Move command in this phase.

## Considered options

- **The target commits first, then the source archives.** Simpler to describe, but a failure between the two leaves two live copies of one Workspace.
- **Two-phase commit between the daemons.** It would need the daemons to reach each other, which ADR 0189 rules out.
- **A tar stream per part.** Three hashes and three offsets to resume, and a dependency for a format this small.
- **Moving the source's events by their sync wire.** The Sync server is Concierge's alone since ADR 0189, and a Move sends one Subject, so a local import with gaps is enough.
- **Stopping what is busy for the user.** It is more convenient, and it would kill work the user may want. The dialog says what runs and the user decides.

## Consequences

- Until `Commit`, the Workspace is archived on the source and absent on the target. A user who closes the app in that window sees it in History with a "waiting for the other Machine" mark, and the next connection to both Environments finishes it.
- The source's work between Prepare and `Finish` is limited to reads. A Move of a large Workspace over SSH holds it for as long as the transfer takes, up to the ten-minute silence limit between chunks.
- A hold can lift during a very slow transfer between two chunks. A `Read` refreshes it.
- Claude Code and Codex record the old worktree's path inside their transcripts. Resuming under a new path works for Claude Code by its entry name; neither has been checked against a real Harness here, and the live smoke tests should gain a Move case after this part.
- A Workspace that depends on a gitignored file, an `.env` for one, needs it on the target or through Infisical. The dialog says what doesn't move.
- Claude Code's `file-history` and `todos` stay behind. Ensemblr's own checkpoints are git refs, which the bundle carries.
- The target runs the setup script and copies files after `Commit`, as it does for a new Workspace.

## A Move back

A Move to an Environment that still holds the Workspace's archived copy used to delete that copy, ignored files included, and give the Workspace the ones in the Project's checkout. An `.env` edited in the Workspace before it left was lost on both computers.

`Commit` now puts the archive's kept files into the applied worktree the way a Restore does, before it records the arrival and before it removes the archive. A file the Move brought at the same path with other bytes stays, and the kept one goes to `.context/kept-at-archive/`. Nothing under `.context/` comes from the archive, because `.context/` travels with the Move. The Project's checkout is copied in afterwards and leaves existing files alone, so a kept file wins over the checkout's.

A copy whose original is removed afterwards reaches the disk: the archive's copy of a worktree, and what a Move back or a Restore puts back from an archive. Each file is synced before its rename, and each folder it wrote into once at the end. A new Workspace and a Child worktree copy from files that stay, and sync nothing. A crash midway can leave a `.replacing.*` file holding part of a secret, so a copy into a worktree first adds that pattern to the repository's `info/exclude`.

If a kept file can't be placed, `Commit` fails, the arrival stays applied and the archive stays whole. Putting the files back records nothing and repeating it changes nothing, so a `Commit` retried after a stop at any point ends the same way.

[ADR 0312](0312-a-recorded-move-keeps-its-unfinished-local-work.md) finishes the copy, the archive cleanup and setup after a stop that follows the record.
