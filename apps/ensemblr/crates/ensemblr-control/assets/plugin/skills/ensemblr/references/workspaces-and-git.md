# Workspaces and git

## The worktree

A Project is a repository the user added. Each of its Workspaces is a linked git worktree under Ensemblr's root, on a branch of its own cut from the Project's base branch (`git.branch_from`, else the repository's default). The Workspace owns that branch. All of a Project's worktrees share one object store, which is why the rules below matter: a git command aimed at the wrong worktree changes someone else's work.

Before any git command that writes, check where you are: `git rev-parse --show-toplevel` must be your Workspace's root and `git branch --show-current` its branch. Never write to another Workspace's worktree, to the Project's main checkout, or to a branch your Workspace doesn't own, and never point git elsewhere with `GIT_DIR`, `GIT_WORK_TREE` or `-C`.

## What needs the user's say-so

- Bringing the base branch in (a merge or rebase of the base, resolving its conflicts) only when the user asked for exactly that. Falling behind the base, a failing check or an open pull request is not a request.
- Merging a pull request, with `ensemblr_merge_pull_request` or otherwise, only when the user asked. AFK never merges.
- Force-pushing, rewriting history that was pushed, deleting branches, `git reset --hard` or `git clean` on work you didn't write: not without the user.
- History or a worktree that moved unexpectedly is something to look at and report, never to reset or rebase back.

When the user is there and you are unsure, ask. When they are away (AFK), leave git as it is and say so in your report.

## Names

A new Workspace starts with a placeholder name. The Orchestrator names it once, with `ensemblr_set_branch_name`, which renames the Workspace and its branch together; never `git branch -m`. A second naming is refused unless the user asked for the new name (`userRequested: true`). A branch the Workspace adopted from the repository never moves, and when the user turned off renaming branches, only the Workspace's name changes, if anything. Sub-agents don't name the Workspace.

## Permission modes

The Workspace's Permission mode decides how far agents act without asking:

- Workspace trusted (the default): work inside the Workspace runs freely.
- Approval required: every write asks the user first, control writes included.
- Read only: nothing writes; reads, questions and plan submissions still work.

Writes through the control tools act only on your own Workspace; reads may look at any. Starting a peer Orchestrator, or a Session on a model of the frontier tier, asks the user in every mode.

## Plan Mode and AFK

Plan Mode is per chat tab: the agent reads and plans, and Ensemblr refuses every write and every command it can't vouch for as read-only until the user approves a plan submitted with `ensemblr_exit_plan_mode`. Plans are saved under `.context/plans/`. Sub-agents started while planning plan too, and report to the Session that started them; only the root submits.

AFK is per chat tab too, for when the user is away: questions are refused (decide, and list your assumptions), confirmations that would ask are approved, and a code change goes through the delivery loop to an open pull request that the agent never merges. Plan Mode and AFK are never on together. Each turn's opening `<ensemblr-context>` block says which is on.

## Pull requests and the Board

A Workspace's pull request is its branch's. After you push to it, or leave review comments, the Checks panel is where the user looks. Once it merges, Ensemblr does the close-out: the Workspace's card moves to done, its linked issue closes, the local base branch fast-forwards (`git.update_base_after_merge`), and the Workspace is archived if `git.archive_after_merge` says so. `ensemblr_set_workspace_status` moves the card by hand; sub-agents don't.

## The compute queue

Heavy commands (test suites, builds, type checks, installs, Nix builds) go through one queue for the whole app, so many agents don't swamp the machine. Ensemblr refuses them in a shell or a terminal; run them with `ensemblr_run_queued`. Its log is under `.context/compute-queue/`.
