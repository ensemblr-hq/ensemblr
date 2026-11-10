# The Backlog

The Backlog is the Board's left-hand well. It keeps the Board's shape while
adding Tracker issues: Workspaces stay first in their daemon order, followed
by issues in the order chosen in the toolbar. Tracker issues are source
material for work, not a second kind of Workspace. Nothing on the Board writes
back to Linear or GitHub.

## Issue cards

An issue uses the existing 80 px card surface, border, radius and spacing. Its
first line starts with a Linear issue's state mark or GitHub's icon and the
identifier in the mono face at 12 px. It ends with where the issue comes from:
“Linear · <project>” (the team key when there is no project) or
“GitHub · <repository>”, the repository's name without its owner. The title follows in 14/500, then priority and
Assignee. This replaces a Workspace card's activity mark and change count; the
source is the only added accent.

A click selects the card for the command table. A double click opens its page.
The context menu offers Open in Linear or GitHub, Create Workspace from Issue…,
and Dismiss from Backlog. The collapsed well keeps the identifier and title on
one 26 px row.

## Making work

Dragging an issue to In progress, In review or Done makes a Workspace. If one
repository takes it, creation begins immediately. If several do, a small
dialog lists only those repositories with Cancel and Create, and nothing is
chosen until the user picks one. While the daemon creates it, the issue card says
“Creating workspace…”. The daemon remains the authority: a refusal clears the
pending state, while success opens the new Workspace with the issue attachment
and prompt in its first draft.

Dropping an issue on Canceled dismisses it from this Machine's Backlog. The
toast offers Undo. Dismissal is local and does not close or edit the issue.

## Toolbar and failures

The existing Project facet also scopes issues to repositories that take them.
The issue menu filters by Linear, GitHub or both; by Assignee; and sorts by
priority or last update. The filter field searches identifiers and titles.
Refresh is a ghost action and spins until all sources have answered. A 12 px
freshness stamp sits beside it when the window has room and moves into its
tooltip at narrower sizes.

Each distinct failure gets one restrained warning row below the toolbar.
Sources with the same failure are folded into that row, with their names in the
tooltip. Cached cards remain visible. This keeps a signed-out repository from
turning the whole Board into an error state.

## New Workspace: Issues

“New workspace from issue” opens the Issues tab directly. Repository comes
first because it defines which Linear teams and GitHub repository can supply a
Workspace. Search and Assignee filters are independent of the Board's. Rows are
ordered by priority, then last update, and show the same identifier/title
hierarchy as cards. Create stays disabled until the selected issue belongs to
the selected repository.

## Taste pass

The phase 14 scenes are `backlog-issues`, `backlog-stale` and
`new-workspace-issues`. They run at the five shared sizes, in light and dark,
with Linux and Mac chrome. The pass keeps the established Board hierarchy:
flat surfaces, one accent for issue identity, secondary metadata at 12 px, and
no decorative container around the toolbar or dialog list. At the minimum
size, controls keep their labels and the wells scroll horizontally; cards do
not compress below the Board's existing width.
