# Archived Workspaces can be locked against bulk deletion

History can delete several archived Workspaces at once. Removing a Project
also forgets its archived Workspaces. A user can lock a Workspace they want
to keep in History.

## Decision

**Only an archived Workspace can be locked.** The daemon records the lock
on the Workspace. Restore clears it, and a later archive starts unlocked.

**History skips locked rows when selecting all.** A locked row cannot be
ticked. The daemon checks the archive and lock again as it deletes each bulk
selection. An explicit Delete on a single row still works after confirmation.

**Removing a Project with locked Workspaces is refused.** The refusal counts
the locked Workspaces. Unlock them or explicitly delete them before removing
the Project.

**The event format advances to 2.** Older daemons skip the lock event and
allow bulk deletion of locked Workspaces. Automatic rollback to format 1
is disabled under ADR 0220. Existing archives open unlocked.
