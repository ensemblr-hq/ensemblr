# A new Project reuses the folder of its name unless something blocks it

A Project's Workspaces live in `<root>/workspaces/<folder>/`, and the folder is named after the Project. Registering one counted every entry of `workspaces/` as taken, so an empty or leftover `artian/` turned the next `artian` into `artian-2`. That happened when a Project was removed and added again, at the cutover from Ensemblr 0.2, where the plain folder already held the repository's own worktrees, and after any stray file.

## Decision

A new Project takes an existing `workspaces/<name>/` as it is, unless:

- a registered Project already has that folder;
- a Workspace record, live or archived, has its worktree directly inside it, because a restore puts an archived Workspace back there;
- it is not a readable real directory of exactly that name. A file, a symlink, an unreadable folder or a variant such as `Artian` counts, and the symlink is not followed. On a case-insensitive file system, a variant's recorded paths would differ from the real ones;
- the folder is itself a repository, this one's included: a clone, a linked worktree or a bare repository there would get Workspaces cut inside it;
- one of its direct subfolders is a checkout of another repository.

Nothing in a reused folder is deleted, moved or renamed. A subfolder that isn't a repository, or whose `.git` is broken, doesn't block: cutting a Workspace already skips names that exist. Only entries the new name could clash with (`<name>` and `<name>-…`) are looked at, so adding a Project doesn't open every other Project's worktrees.

## Rejected

- **Reuse only an empty folder.** It still gives `-2` at the cutover and after any residue file.
- **Ignore the disk.** Two repositories of one name could end up sharing a folder, and a new Project could move into another's worktrees.
- **Delete the folder when a Project is removed.** It would destroy files Ensemblr didn't write, and doesn't help with the cutover.

## Consequences

Projects already on a `-2` folder stay there. Removing such a Project and adding it again gives it the plain name, and also forgets its archived Workspaces.

A Concierge Task still running with a removed Project's `workspaces/<name>` in its directories can read another repository's Workspaces there once that repository takes the name, until its Harness starts again. ADR 0187 already accepts reading a moved directory until then. Leftovers in a reused folder also become readable to Tasks linked to the new Project.
