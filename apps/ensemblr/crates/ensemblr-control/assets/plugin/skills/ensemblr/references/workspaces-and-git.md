# Workspaces and git

## The worktree

A Project is a repository the user added. Each of its Workspaces is a linked git worktree under Ensemblr's root, on a branch of its own cut from the Project's base branch (`git.branch_from`, else the repository's default). The Workspace owns that branch. All of a Project's worktrees share one object store, which is why the rules below matter: a git command aimed at the wrong worktree changes someone else's work.

That worktree is the Workspace's root worktree. A Workspace may also hold Child worktrees, below.

Before any git command that writes, check where you are: `git rev-parse --show-toplevel` must be your own worktree (the root, or the child you work in) and `git branch --show-current` its branch. Never write to another Workspace's worktree, to the Project's main checkout, or to a branch your Workspace doesn't own, and never point git elsewhere with `GIT_DIR`, `GIT_WORK_TREE` or `-C`.

## Child worktrees

A Child worktree is a second worktree of the same Workspace, cut from the root worktree's HEAD for one stream of agent work, on a branch of its own (`<root branch>--<name>`) in a folder outside the root. Its work merges back into the root's branch, never into the Base branch. The user can cut one, and so can an Orchestrator: `ensemblr_start_conversation` with `worktree: "new"` and a `worktreeName` cuts it and starts a sub-agent there in one call. Managers and Leaves can't cut, merge or discard; a Manager's Leaves open in the Manager's worktree.

For the Orchestrator:

- A child starts from your last commit, not your working tree. Commit first; `rootUncommitted` in the answer counts the files the child didn't get.
- Only commits merge. Tell each child's agent to commit before it reports.
- Merge children back one at a time with `ensemblr_merge_worktree`, and run the checks on your branch after each. A merge back that conflicts changes nothing; have the child's agent merge your branch into its own, resolve the files named, then merge again. Removing the Child worktree deletes any files git ignores there, except the shared .context. Copy anything you need first.
- `ensemblr_discard_worktree` throws a child away and keeps its work under a snapshot ref. Files git ignores are not in it and are deleted with the folder. Merging or discarding closes the child's Sessions, stops its terminals and removes its folder; its branch goes once its commits are kept, in the root's branch or the snapshot.
- In Plan Mode, cutting, merging and discarding are refused; under Approval required they ask; in Read only they are refused. AFK may do all three.

For an agent in a child:

- `ENSEMBLR_WORKSPACE_PATH` is the child's folder and `ENSEMBLR_ROOT_WORKTREE` the root's. Your opening brief names the child, its folder and its branch.
- You write in your own worktree, and scratch files may also go under the root's `.context/`. A file tool's write anywhere else in the root, or in another child, is refused: report what should change there, and the Orchestrator makes it.
- Never push, open a pull or merge request or touch the Base branch. Merge the root's branch into yours only when asked to resolve a conflict.
- Your own `.context/` is a link to the root's, so what you write there is at the root's path and stays when the child ends. A child that already had a `.context/` of its own keeps it, and it moves to the root's `.context/worktrees/<child>/` when the child ends.

Don't use Claude Code's own `EnterWorktree`: a Session that moves itself leaves Ensemblr judging its paths against the worktree it started in, and Plan Mode and Read only refuse it. Start a sub-agent with `worktree: "new"` instead.

## What needs the user's say-so

- Bringing the base branch in (a merge or rebase of the base, resolving its conflicts) only when the user asked for exactly that. Falling behind the base, a failing check or an open pull or merge request is not a request.
- AFK is the exception. With AFK on, whoever ships the change may rebase the Workspace's branch onto its base whenever it is behind, with or without a conflict or an open request, and push it with `git push --force-with-lease`. A branch that carries another repository's commits gets the base merged in instead, and no forced push.
- Merging a pull or merge request, with `ensemblr_merge_pull_request` or `gh pr merge` or `glab mr merge` or otherwise, only when the user asked. AFK never merges.
- Force-pushing, rewriting history that was pushed, deleting branches, `git reset --hard` or `git clean` on work you didn't write: not without the user, AFK's rebase and its push aside.
- History or a worktree that moved unexpectedly is something to look at and report, never to reset or rebase back.

When you are unsure, ask. When the user is away (AFK), leave what you are unsure about as it is and say so in your report.

## Names

A new cut Workspace can start with a readable placeholder such as `Rodrigo`. The Orchestrator can name it once with `ensemblr_set_branch_name`. Pass a branch-style name such as `fix-login` to show `Fix login` in the sidebar. Use the tool for branch renames. A second naming is refused unless the user asked for the new name (`userRequested: true`). A branch the Workspace adopted from the repository never moves, and when the user turned off renaming branches, only the Workspace's name changes, if anything. Sub-agents don't name the Workspace.

## Permission modes

The Workspace's Permission mode decides how far agents act without asking:

- Workspace trusted (the default): work inside the Workspace runs freely.
- Approval required: every write asks the user first, control writes included.
- Read only: nothing writes; reads, questions and plan submissions still work.

Writes through the control tools act only on your own Workspace; reads may look at any. Starting a peer Orchestrator, or a Session on a model of the frontier tier, asks the user in every mode.

## Plan Mode and AFK

Plan Mode is per chat tab: the agent reads and plans, and Ensemblr refuses every write and every command it can't vouch for as read-only until the user approves a plan submitted with `ensemblr_exit_plan_mode`. Plans are saved under `.context/plans/`. Sub-agents started while planning plan too, and report to the Session that started them; only the root submits.

AFK is per chat tab too, for when the user is away: questions are refused (decide, and list your assumptions), confirmations that would ask are approved, and a code change goes through the delivery loop to an open pull or merge request that the agent never merges. Plan Mode and AFK are never on together. Each turn's opening `<ensemblr-context>` block says which is on.

## Pull requests, merge requests and the Board

A Workspace is on GitHub or on GitLab, as its Project's origin says; a GitLab Workspace has merge requests where a GitHub one has pull requests, and the same Checks panel. Agents read and open them with `gh` on GitHub and `glab` on GitLab (`glab mr view --comments`, `glab mr create`, `glab ci status`, `glab ci trace`). While Plan Mode or Read only is on, `glab` reads only. While AFK is on it writes too (`glab mr create`, `glab issue note`, `glab issue update`), but never merges, turns on auto-merge, or approves, comments on, closes, reopens or deletes a merge request. `glab variable`, `glab config get token` and `glab auth status --show-token` print secrets and are refused in all three.

A Workspace follows one branch, its Owned branch, and Ensemblr tracks the request and the Checks of that branch only. After a request merges, Continue moves the Workspace onto a numbered successor (`bach` to `bach-v1`) cut from the base, and each Session's next turn says so. A worktree whose `HEAD` is on another branch is said so every turn: switch back, or ask the user to adopt the new branch.

A pull request from another repository gives the Workspace a branch of its own at the request's head, pushed and reviewed in the Project's own repository. While that branch carries commits its base lacks, merge the base into it: don't rebase, squash or force-push it. Only the user can agree to run a stranger's request, in the app's Create Workspace from…; `ensemblr_create_workspace` refuses it, so ask them and don't fetch the branch yourself. In a fork, a bare `gh` or `glab` may act on the parent, so pass `--repo` (`-R` for `glab`).

A Workspace's pull request is its branch's. After you push to it, or leave review comments, the Checks panel is where the user looks. Once it merges, Ensemblr does the close-out: the Workspace's card moves to done, its linked issue closes, as do the issues that closing lines in the description name (`Closes ENG-2`, within the Issue links or below the linked issue), the local base branch fast-forwards (`git.update_base_after_merge`), and the Workspace is archived if `git.archive_after_merge` says so. `ensemblr_set_workspace_status` moves the card by hand; sub-agents don't.

## The compute queue

Heavy commands (test suites, builds, type checks, installs, Nix builds) go through one queue for the whole app, so many agents don't swamp the machine. Ensemblr refuses them in a shell or a terminal; run them with `ensemblr_run_queued`. Its log is under `.context/compute-queue/`.

Branches carrying another repository’s commits must keep their IDs. The merge tool defaults to merge for them and refuses squash and rebase. If the repository forbids merge, leave the decision to the user in the app. Ordinary requests still default to squash.
