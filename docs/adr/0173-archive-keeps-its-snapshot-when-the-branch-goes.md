# Archive keeps its snapshot when the branch goes

Amends ADR 0154's rule that a Missing Workspace records the snapshot an earlier attempt left only when the branch stays.

Archiving with `delete_local_branch_on_archive` on skipped the snapshot for a branch the Workspace cut, then removed the worktree with `git worktree remove --force` and the branch with `git branch -D`. Uncommitted and untracked work went with the worktree. `-D` deletes a branch whatever its merge state, along with its reflog, so commits that were never pushed became unreachable and the next `gc` removed them. Restore then failed with `BranchNotFound`. A repository's committed `settings.toml` can turn the setting on, and `archive_after_merge` archives without anyone pressing Archive, which after a squash merge leaves the local commits unmerged as far as git can tell.

Restore applies a snapshot only when its parent is still the branch tip. When the branch had moved, it left the snapshot at `refs/ensemblr/archived/<id>` with `ArchivedChangesNotApplied`, and the next archive overwrote that ref with `update-ref` and no old value. Nothing else pointed at the first snapshot.

## Decision

**Archive always takes the snapshot**, branch deleted or not, and records its ref at `refs/ensemblr/archived/<id>`. The snapshot's parent is the branch tip, so the ref pins the branch's commits as well as the uncommitted work. A Missing Workspace records the ref an earlier attempt left whether or not the branch goes.

**Restore recreates a deleted branch from `<snapshot>^`** with `update-ref` and an empty old value, so it never moves a branch made in the meantime. The snapshot then applies as it does for a kept branch. With no snapshot, restore still fails with `BranchNotFound`.

**A snapshot restore couldn't apply moves to `refs/ensemblr/unapplied/<id>-<timestamp>`**, created with an empty old value, before `refs/ensemblr/archived/<id>` is deleted. A later archive writes a fresh `archived` ref and can't overwrite it. Delete removes the `unapplied` refs with the `archived` one.

## Considered options

- **Refuse to archive with the setting on while the worktree is dirty or ahead of its upstream.** An archive after merge would then fail with no one there to see it, and ahead of upstream says nothing about a squash-merged branch.
- **Keep the old behaviour and say in the setting's description that unsaved work is discarded.** The repository can set it for everyone, so the person who loses work may never have read the description.

## Consequences

- The setting still deletes `refs/heads/<branch>`; the commits stay reachable through the archive ref until the Workspace is deleted, so `gc` reclaims less.
- `ArchivedChangesNotApplied` doesn't name the `unapplied` ref yet. The daemon logs it, and `git for-each-ref refs/ensemblr/unapplied/` lists them.
- A handover carries the `archived` ref, not the `unapplied` ones, which stay on the Machine that made them.
