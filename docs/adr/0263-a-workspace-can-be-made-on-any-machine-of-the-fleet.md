# A Workspace can be made on any Machine of the Fleet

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
and no branch counts as open there. A default branch picked from such a list is
cut from by its name, because the destination's default may be another branch.
If the Machine that listed them has dropped out, the lists move to a connected
copy and the destination stays. Create clones the repository to that Machine
and then makes the Workspace. An issue's account on the destination is found
before the clone, so a Machine that isn't signed in clones nothing. The
composer's picker runs the same steps, and the app clones one repository to one
Environment once at a time. The destination travels with the create: if it is
gone by the time the clone ends, nothing is made on any other Machine.

The dialog shows the clone and its failure in place, and stays open until the
Workspace is made. While it is being made, the tabs, search, filters and
selection hold still. Dismissing the dialog during the clone (Cancel, Escape or
a click outside) cancels the create, even while the dialog is still fading. The
clone finishes and stays. A dialog opened above keeps its place, and the
finished one closes once it is on top again. A clone that git or a forge CLI
gave up on asks to check that the Machine can reach the repository.

A Machine the user picked stays picked when they choose another repository. If
that repository has no remote, the dialog goes back to its default.

"Me" is the account that listed the issue: each issue carries the user its
account is signed in as. Where two accounts of one organization list the same
issue, the assignee's own listing wins, in the Backlog and in the Issues view.
The destination takes the issue through its own account for the same Linear or
Kaneo organization, which also holds when the composer's picker moves the
Workspace later. A GitHub or GitLab issue the destination hasn't cached yet
makes it refresh that source once. If the issue is still missing, the
destination asks the forge whether its repository is a fork of the one asked
for, and takes an open, unassigned issue of that parent whatever its own
settings say. A refresh that fails reaches the dialog as what the forge's CLI
did, and an issue that isn't open and unassigned there has its own words.

## Limits

A branch that exists only on the listing Machine can't be picked for another
one. A `git@` origin needs an SSH key on the destination even when `gh` is
signed in there. Setup scripts run on the destination without a new question,
as they do after the composer's switch. `+`, the issue page's button, a drop on
the Board, automations, control tools and the CLI stay where they were
(ADR 0189).
