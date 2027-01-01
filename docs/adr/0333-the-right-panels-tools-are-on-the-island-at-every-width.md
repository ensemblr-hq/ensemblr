# The right panel's tools are on the island at every width

Applies to Ensemblr. Amends ADR 0291, which put the tools back in the tab strip on a wide panel, and ADR 0313, which made the island as wide as the panel.

Past 560 px each tool had a second form at the end of the tab strip: Changes showed ⋮ or a chip with ×, All files an icon for Go to file, Checks a bare Refresh. Dragging the panel's edge moved the tools between the two places. A Workspace with no agents also had an island on Agents that said 0 were closed and offered nothing.

## Decision

**The island is the only form of a tab's tools, at every panel width.** The tab strip holds the four tabs. They still fill it up to 560 px and keep to the left past that.

**The island is as wide as the panel minus 8 px on each side, up to 544 px, and centred past that.** 544 px is its width in a 560 px panel, the widest one that opens by itself (`RIGHT_DEFAULT_MAX`), so nothing changes up to there.

**On Agents, a Workspace with no agent at all has no island**, and keeps no room for one. It appears with the first agent. While there are agents, open or closed, it stays, closed ones hidden or not.

## Considered options

- **Keep the tools in the tab strip of a wide panel.** Rejected: each tool has two forms, and they jump from one place to the other during a drag.
- **No cap.** Rejected: at 960 px, what the tab shows and what can be done with it end up far apart.
- **Hide the island on every tab with nothing to do.** Rejected: on Checks it would appear when the forge answers and push the content down.

## Consequences

- Going back to All changes is always a row of the source menu. The chip that did it in one click is gone.
- A wide panel's content starts below the island, 52 px under the tab strip, as a narrow one's does.
