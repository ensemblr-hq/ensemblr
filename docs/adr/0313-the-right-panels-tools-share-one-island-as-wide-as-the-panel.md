# The right panel's tools share one island as wide as the panel

Applies to Ensemblr. Amends ADR 0291, whose floating surface was as wide as the shown tab's tools.

Amended by ADR 0333: the island is on wide panels too, at most 544 px wide and centred, and Agents has none while the Workspace has no agent.

One tab had one button, another two, so the surface was 36 px wide on Checks and 66 px on Changes, with an empty strip beside it. Each tab's content also added its own padding under the same room, so the first line started at a different height on every tab.

## Decision

**The tools float on one island that keeps its size and place on every tab.** It spans the panel, 36 px tall, 8 px from the tab strip and from both edges. The content starts 8 px below it. It stays on a tab with nothing to do in it, such as Checks before the forge answers or on no forge, so nothing moves when the user switches tabs.

**What the tab shows is on the left, what can be done with it on the right.**

| Tab | Left | Right |
| --- | --- | --- |
| Agents | how many agents are closed | Hide or Show, when any are |
| All files | Go to file, as a field with its keys | |
| Changes | the source, by name, opening the source menu | the lines added and removed, the grouping toggle |
| Checks | when the forge last answered, or that there are no checks | Refresh, on a forge |

While the Workspace has a Child worktree, its picker comes first on All files and Changes. On Changes the line totals and a commit's subject then give way to it.

**The source picker replaces ⋮ and the chip on the island.** It names All changes too, and going back to All changes is a row of its menu. The tab strip of a wide panel keeps ⋮ and the chip.

**Rows fade out under the island.** A shade in the panel's background lies behind it while the list is scrolled, so no row shows again in the 8 px above it. The shade takes clicks from the rows it hides and lets the wheel through. The scrollbar starts below the island.

Where the tools float and where they sit in the tab strip is still ADR 0291's rule.

## Considered options

- **The same small surface with one fixed width.** Rejected: it keeps the empty strip beside it.
- **The island on wide panels too.** Not decided here. There the tools still go to the end of the tab strip once they fit.

## Consequences

- In a panel with the island, the first row starts 52 px below the tab strip, up from 44 px.
- Going back to All changes takes two clicks on the island, one with the chip.
