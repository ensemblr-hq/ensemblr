# Chat tabs drag among siblings

Amends ADR 0160's drag rule. The old strip could move a root but gave its group only the root tab's hit area. Its end marker could appear beyond the new-tab button. Once a user ranked tabs, opening a Session with an empty rank could put it ahead of them.

## Decision

A root moves with its group. A Manager or Leaf moves with its subtree among the children of its nearest open ancestor. A sub-agent with no open ancestor moves as a root. The strip accepts drags on expanded and icon-only Session tabs. Drafts stay in opening order after the Sessions. A preview still moves among previews.

The whole strip resolves a Session drag against the visible spans of its sibling blocks. Over a block the nearer outer edge wins, with ties going to the trailing edge. Past the last visible block means last in the full sibling order, including tabs in "N more". The strip shows one 2 px line on the edge of a Session tab. The two gaps touching the source show no line and send no move.

The app sends one `MoveSession` before the next sibling, or last. The daemon still keeps one rank order per Workspace, and the tree display filters that order to each sibling list. When any open Session has a rank, the daemon gives a new Session a rank above all open ranks in the same transaction as its opening. Existing empty ranks still sort by ID.

## Consequence

An overflowed block counts toward the move even when it has no visible span. Dragging past the visible tabs can place a Session after hidden siblings without opening the overflow menu. If the first sibling is hidden, the first
gap still inserts before it. When the dragged tab is the first visible block,
the line for that gap sits at the dragged tab's own leading edge.

When only the open root fits in the strip, dragging cannot put it before the roots hidden in "N more". A follow-up will reveal "N more" during a drag.
