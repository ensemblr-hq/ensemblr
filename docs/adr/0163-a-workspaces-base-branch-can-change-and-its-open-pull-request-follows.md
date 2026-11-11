# A Workspace's Base branch can change, and its open pull request follows

A Workspace's Base branch was settled once, when the Workspace was created (Ensemblr 0.2 ADR 0043), and nothing could change it afterwards. A Workspace cut from the wrong branch, or whose work should now merge somewhere else, kept diffing against the old base and opened its pull request into it. The base also feeds more than the diff: the change stats, the PR band's ahead and behind, and the base sync after a merge all read it. Changing it while a pull request is open would leave those pointing at one branch and the pull request at another, and the base sync would fast-forward the wrong local branch after the merge.

## Decision

**`SetBase` changes a live Workspace's Base branch and leaves its worktree as it is.** The daemon takes the branch as given, `main` or `origin/main`, once it exists locally or as the remote's tracking branch, and refuses the Workspace's own branch. It compares names without the remote, so `main` and `origin/main` count as the same base and asking for the other one changes nothing. The watcher reopens on the new base, so the diff and the change stats follow it. The Base branch stays the merge target only (Ensemblr 0.2 ADR 0043, rule R1): no commit moves.

**An open pull request is retargeted first.** When the Workspace's stored pull request is open or a draft, has the Workspace's branch as its head and merges into another branch, the daemon runs `gh pr edit <number> --repo <owner/name> --base <branch>` with the branch's short name. Only once that succeeds does it record `BaseChanged`. When `gh` fails, `SetBase` answers that failure (`ReviewGh::PrEdit`, or the usual sign-in, rate limit, not-GitHub and no-`gh` failures) and the base stays as it was. A merged or closed pull request is left alone.

**The user changes it from the Base branch picker.** The Base branch chip in the title band opens it, and so does the new Change Base Branch… command in the Workspace's menu and the palette, since the chip hides below 1280 px. It searches the Project's branches, marks the current base and leaves out the Workspace's own branch. The protocol is at 18.

## Considered options

- **Refuse `SetBase` while a pull request is open.** No `gh` call, but the user would have to retarget the pull request on GitHub and then come back to change the base.
- **Leave the pull request alone and read its base where it matters.** The ahead and behind count and the base sync would each have to choose between two bases, and the title band would name one branch while the PR band names another.
- **Move the worktree onto the new base.** That rewrites the user's commits, which a picker shouldn't do silently, and Ensemblr keeps no fork point to move from.

## Consequences

- The daemon decides from the pull request it has stored, as Mark ready does. A pull request the monitor hasn't seen yet isn't retargeted. One merged moments ago but still stored as open makes `gh pr edit` fail, and the base doesn't change.
- `gh` runs while the daemon holds the Workspace's lock, so another change to the same Workspace in those seconds is refused as busy.
- The daemon's side is `workspaces/names.rs`'s `set_base`, `review/github/actions.rs`'s `retarget` and `fetch.rs`'s `pr_edit_base`, with tests in `tests/sources.rs` and `tests/review_pr.rs`. The app's is `ui/base_picker.rs`, `model/branch_picker.rs` and the `ChangeBaseBranch` command.
