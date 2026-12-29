# A Workspace can be made on any Machine of the Fleet

Amended by [ADR 0314](0314-the-issues-view-shows-and-edits-the-forges-issues-through-requests-of-their-own.md): the Issues view may make a Workspace from an assigned GitHub or GitLab issue.

Amends ADR 0189, which let only the composer's Environment picker make a
Workspace where the Project wasn't cloned yet.

Create from… and the Issues view's New Workspace picker listed only the
Machines that already held a clone. A Machine with no clone of the repository,
or no issues cached yet, was missing from the list although it was in the
Fleet, connected and signed in.

## Decision

Both dialogs list every Environment except duplicates once the app has more
than one, with the composer picker's states and words. A Machine that can't be
reached, needs an update or has no remote to clone from is greyed with the
reason.

The lists come from a clone the app reaches. Picking a Machine without one
changes nothing in them, except that Branches shows only what the remote has,
and no branch counts as open there. A default branch picked from such a list
is cut from by its name, because the destination's default may be another
branch. If the Machine that listed them has dropped out, the lists move to a
connected copy and the destination stays. When a picked Machine has been
removed, the Machine picker stays so another can be chosen, and the
destination never changes by itself. Create clones the repository to that
Machine and then makes the Workspace. An issue's account on the destination
is found before the clone, so a Machine that isn't signed in clones nothing.
The composer's picker runs the same steps, and the app clones one repository
to one Environment once at a time. The destination travels with the create:
if it is gone by the time the clone ends, nothing is made on any other
Machine.

Only the user moves the selection. A dialog takes the first row when it opens
and again when the user changes the tab, the repository, the search or a
filter. On the Issues lists a search or a filter keeps the picked issue while
it is still listed, and so does another repository in the Issues view. A row
the user reaches with the keys or the mouse, or submits, is picked. Nothing
else moves the selection: a Backlog that reloads or puts a new issue first, a
Machine that drops or reconnects and another destination all leave the picked
row where it is. While that row isn't listed, nothing is selected and Enter
does nothing until the row comes back or the user chooses again.

The dialog shows the clone and its failure in place, and stays open until the
Workspace is made. A failure shows beside its row while that row is on screen
under the current search and filters. Otherwise it is said once in a toast,
once the list can be read. A failure too long for its row is said in full
under the list. While a Workspace is being made, the tabs, search, filters
and selection hold still, and the other rows are dimmed. Both dialogs offer
Cancel while the clone runs.
Dismissing the dialog during the clone (Cancel, Escape or a click outside)
cancels the create, even while the dialog is still fading. The clone finishes
and stays. A dialog opened above keeps its place, and the finished one closes
once it is on top again. A clone that git or a forge CLI gave up on asks to
check that the Machine can reach the repository.

A Machine the user picked stays picked when they choose another repository. If
that repository has no remote, the dialog goes back to its default.

"Me" is the account that listed the issue: each issue carries the user its
account is signed in as. Where two accounts of one organization list the same
issue, the assignee's own listing wins, in the Backlog and in the Issues view.
The destination takes the issue through its own account for the same Linear or
Kaneo organization, which also holds when the composer's picker moves the
Workspace later.

A GitHub or GitLab issue is read where its row says it is. The name says the
forge (`owner/name` is GitHub, `host/path/name` GitLab), and any other shape
is refused. The destination doesn't ask whether one of its remotes, or a
fork's parent, leads there. A client that names a repository can read the
issue anyway, and such a check refused issues that another Machine listed.
The destination reads that one issue and takes it only while it is open and
unassigned, whether or not its Backlog lists it: a list holds the newest
hundred issues and may be minutes old. A reply without a state or assignees
is a failed read. A failed read reaches the dialog as what the forge's CLI
did, and an issue that is closed or assigned has its own words.

## Limits

A branch that exists only on the listing Machine can't be picked for another
one. A `git@` origin needs an SSH key on the destination even when `gh` is
signed in there. Setup scripts run on the destination without a new question,
as they do after the composer's switch. `+`, the issue page's button, a drop on
the Board, automations, control tools and the CLI stay where they were
(ADR 0189).
