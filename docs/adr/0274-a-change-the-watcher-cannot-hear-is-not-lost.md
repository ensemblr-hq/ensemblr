# A change the watcher can't hear is not lost

Amends ADR 0108 on what Ensemblr watches and ADR 0021 on how Concierge watches a Folder. Neither one polls.

Ensemblr's Changes list could stay stale until the next edit. `git add`, `git reset` and resolving a conflict write only the git index, which the watcher ignored. On macOS `notify` also has one FSEvents stream per watcher, and it restarts that stream from the present to add or drop a path. What was written meanwhile is never reported and no rescan flag is raised. Opening or closing a Workspace could lose another one's edit, and in Concierge a change to one watched Folder could lose another's, so its Run never started.

## Decision

**Ensemblr counts the git index as a change.** It is a kind of its own, so the Changes list is worked out again and nothing asks about the pull request.

**On macOS, Ensemblr rescans the Workspaces already open when the watched paths change.** Linux's inotify watches don't disturb each other.

**Concierge gives each watched Folder its own watcher.** A Folder starts a Run on a change, so a rescan there would start Runs for changes that may not have happened.

**A change list is read and kept in the Workspace's turn, and new stats are stored before anyone looks for followers.** A subscriber either reads them or is sent them.

## Considered options

- **A watcher per Workspace in Ensemblr too.** Workspaces open and close far less often than files change, and on Linux it would take an inotify instance per Workspace, which ADR 0108 avoids.

## Consequences

- On macOS, creating or archiving a Workspace works out every other open Workspace again. At start, some are worked out twice.
- A `git status` that rewrites the index now works its Workspace out again.
- On Linux, Concierge takes one inotify instance per watched Folder.
