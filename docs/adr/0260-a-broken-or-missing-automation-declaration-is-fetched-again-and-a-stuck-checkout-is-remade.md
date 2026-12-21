# A broken or missing automation declaration is fetched again, and a stuck checkout is remade

ADR 0250 left the dispatcher two ways to stop without saying so. A merged `.ensemblr/settings.toml` that isn't valid TOML parsed to empty settings, and one that lost an automation's block no longer declared it. Either way the engine skipped the automation and never fetched again, even after a restart: no failed run was recorded and the automation left the list. Separately, a `git checkout` that was killed leaves an `index.lock`, and every later move of the automation checkout failed on it.

## Decision

This changes rule 3 and decisions 1 and 6 of ADR 0250.

- **Rule 3.** A settings file that isn't valid TOML is refused as a failed fetch, like a symbolic link or bytes that aren't UTF-8. The error names the revision, line and column. The last good declarations stay listed, and a firing that falls due is recorded as `FetchFailed`. Other problems in the file are still logged and ignored. A file that an earlier daemon stored and that doesn't parse counts as never verified.
- **Decision 6.** The recovery fetch, at most every five minutes by the monotonic clock, is no longer only for a Project with no verified settings. It also runs while an automation that is on, with an approval that isn't invalidated, is missing from the verified declarations.
- **Decision 1.** When the checkout can't be moved to the revision, the daemon removes its folder and makes the worktree again. It passes `git worktree add --force` twice, because an add that was killed midway leaves a locked registration that `git worktree prune` skips. The add now passes `--no-checkout`, and the `git checkout` that moves an existing checkout writes a new one's files too. `git worktree add` checks files out in a child process that survives when the daemon kills the add, so a later attempt could delete the folder under it. The checkout gets five minutes, where other git commands get 30 seconds, because one killed at the limit starts from nothing next time.

## Rejected

- **Turn the automation off when its block disappears.** A bad merge would then stay in effect after it was reverted, until the user turned the automation on again.
- **Delete only the lock files.** The daemon would have to know every file a killed git can leave behind, and the checkout holds nothing that a new one lacks apart from a run's untracked output.

## Consequences

An automation whose block was removed on purpose is fetched every five minutes until the user turns it off with `ensemblr automation disable`.

A fetch can hold the Project's gate for up to five minutes while git writes the tree, and twice that when the first try runs out of time and the checkout is remade.

A checkout that had to be remade loses the untracked files earlier runs left in it, such as build output.
