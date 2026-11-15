# A Concierge Task reads its Linked Ensemblr Projects and never writes them

Amends ADR 0180.

ADR 0180 keeps Ensemblr's root read-only for every Concierge Task, and the prompt tells a Task with the Bridge that it can read the Workspaces there. Only Home access and Full access could. A Task at Folder access saw nothing of the root, no Task was told where a linked Project's clone or Workspaces were, and a clone outside the root, which a Project added from an existing checkout has, wasn't protected at all. The owner asked for Concierge to read the files of a linked Project's clone and of its Workspaces, and never to write them.

## Decision

**A mint names each Project's clone and its Workspaces' directory.** `mintConciergeToken`'s result gives every Project it reaches a `checkout`, the clone on this Machine, and a `workspaces`, the directory its worktrees go in (`<root>/workspaces/<slug>`). Both are optional and read tolerantly. The mint makes the Workspaces' directory when it isn't there yet, so a sandbox that starts before the Project's first Workspace still shows it. `listConciergeProjects` leaves both out, since the link picker needs only names. Concierge keeps only the Projects its Task links, whatever the answer names.

**A Task reads those directories with its own tools.** At Folder access and above, each one that is an absolute path to an existing directory joins the Task's directories (`--add-dir` for Claude Code), so Read, Grep, Glob and a shell's `git log` work on it. Workspaces made later appear inside the Workspaces' directory without a restart. Sandboxed reaches no Folder and so reads none of them.

**Every one is mandatory read-only.** The sandbox, Claude Code's `Edit` deny and the prompt keep them read-only through ADR 0093's machinery, as they do Ensemblr's root. A clone outside the root is protected too, and the restriction wins over a writable Folder at the same place. Changes still go through Ensemblr's agents.

**The prompt says where each one is.** The Ensemblr line names, per linked Project, its clone and its Workspaces' directory, and says to read them and never write them.

**What a Task reads follows its links.** The mint that gives a Harness its token gives these paths, so a link removed stops Claude at once and a link added takes effect at the next turn, as ADR 0180 already has it for the token.

## Considered options

- **Ops in Ensemblr's Control layer that read a file or list a directory.** They would work at Sandboxed and narrow without a restart, but the Task would lose Grep, Glob and git, and Ensemblr's daemon would take on path traversal, link escapes and size limits for every read. The Task's own file tools already work on read-only Folders.
- **Grant the whole root.** Linked Projects are the scope ADR 0180 chose, and a clone outside the root would still be missing.
- **Let Concierge work out the paths from the root.** The Workspaces' folder is named by a slug only Ensemblr knows, and a clone can be anywhere.

## Consequences

- A Task at Folder access or above that links a Project whose clone holds the home directory doesn't start. The Task writes its own state under the home directory, so Concierge couldn't keep that clone read-only; the message asks the user to unlink it.
- The composer's file search and its check of mentioned files still don't look in a linked Project's clone or Workspaces. Only the Task's own tools read them.
- A Full access or Home access Task can no longer write a linked clone outside Ensemblr's root.
- A Task reads a linked clone and each of its Workspaces' worktrees whole, with no file excluded. That includes `.env` files, `.git/config`, which can hold credentials in a remote URL, and each worktree's `.context/`, whose `terminals/<id>.log` keeps the scrollback of that Workspace's terminals. Keeping `.context/` out of reach would take a code change, so for now the exposure is accepted: a user who links a Project lets the Task read everything its checkouts hold.
- A clone or Workspaces' directory that moves while a Task runs is read where it was until the Harness starts again.
