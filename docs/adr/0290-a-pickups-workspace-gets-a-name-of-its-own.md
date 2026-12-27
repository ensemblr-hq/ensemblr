# A pickup's Workspace gets a name of its own

Applies to Ensemblr. Amends [ADR 0275](0275-an-automation-can-pick-up-ready-issues-and-start-a-session-for-each.md), [ADR 0281](0281-a-pickup-can-hand-all-its-ready-issues-to-one-session.md) and [ADR 0284](0284-the-factory-is-built-in-as-a-second-plugin.md).

A batch's Workspace was named after its automation alone, so every triage run showed up as `explore`. Its branch got a number only while the branch of an earlier run was still there. With `delete_local_branch_on_archive` on, archiving deleted that branch, and the next run took the same name again. The archived Workspace could then not be restored while the new one had its branch checked out.

An issue's Workspace was named after the issue's key, and the factory told its agent to keep that branch. `PS 438` in the sidebar says nothing about the work.

## Decision

**A batch's Workspace is named after the automation and its own folder**: `explore-gliere`, shown as "explore gliere". The folder already has a composer's name that no other Workspace of the Project has, an archived one included, so two runs don't look the same in the sidebar or in History. The limits of [ADR 0152](0152-a-workspace-takes-a-few-words-of-its-first-message-then-of-its-title.md) hold: at most four words and 24 characters. A long automation name is cut to fit, and the folder's name stays whole.

**A name Ensemblr makes never takes the branch of a recorded Workspace**, an archived one included, whether or not that branch still exists. This holds for every Workspace, so a ticket that is retried after an archived Workspace kept `ps-438` gets `ps-438-2`. Until now only the branches in the repository and the folders counted.

**The factory's `implement` names its Workspace once it has taken the issue**, through `ensemblr_set_branch_name`: two to four words of its own for what the change does, without the issue's key. The pull request's closing line links the issue. An agent that names a branch no longer has to put a Linear or Kaneo key in it; `build` still does.

The daemon still names an issue's Workspace after the key alone. An issue's title may hold what must not reach a log (ADR 0275), and the agent has read the issue and writes its own words. `explore` keeps the name it was given.

## Considered options

- **Name a batch after its first issue.** Rejected: the same issue can be triaged twice, and one key misleads for a batch of 20.
- **Add the date and time.** Rejected: it is unique, but it matches nothing else in the app, while the composer is also the name of the worktree's folder.
- **Name an issue's Workspace after its title in the daemon.** Rejected for the reason above.
- **Keep the key in the agent's name.** Rejected: the user asked for a name in place of the ticket.

## Limits

- Between the start and the agent's naming the Workspace still shows the key. It keeps it when the run is blocked before it takes the issue, or when the user turned off `git.renameWorkspaceOnBranch`.
- No code checks the name the agent picks, beyond that no branch in the repository has it. Like a name the user types, it may be the deleted branch of an archived Workspace.
- Workspaces made before this keep their names.

Concierge has no Workspaces, branches or Issue pickup, so nothing changes there.
