# The right panel's tools float over its content until they fit the tab strip

Applies to Ensemblr. Amends ADR 0150 and ADR 0248, which put each tab's tools at the end of the panel's tab strip.

Amended by ADR 0313: the floating tools share one island as wide as the panel, 8 px from its edges, and it stays on a tab with no tools to show.

Amended by ADR 0333: the tools are on the island at every width and never go back to the strip, and Agents has none while the Workspace has no agent.

The strip held four tabs and the shown tab's tools in one row. In a narrow panel the tools won: the tabs behind dropped their labels, and with a commit chip on Changes even the shown tab was cut to "C…". Most windows open the panel between 320 and 560 px wide, so this was the normal case.

## Decision

**Up to 560 px the tabs have the strip to themselves.** They stretch to fill it, each growing by the same amount, and the shown tab's tools float under the strip at the right edge of the tab's content. 560 px is where the panel's default share of the window stops (`RIGHT_DEFAULT_MAX`).

**On a wider panel the tabs keep to the left at their own width.** The tools go back to the strip's end once every label and all of the tools fit there, and float until then. A tab's tools move together. `model::review::strip` decides from the same width estimate that decides when labels go.

**The content starts below the floating tools and scrolls under them.** At the top nothing is covered, and any row under the tools can be scrolled clear. The room is padding inside the scrolled content, so it scrolls away with the first row and no second bar appears. A banner or a line that doesn't scroll stays below the tools. A tab with no tools to show, such as Checks without a forge, keeps no room.

**The tools sit on one opaque raised surface**, the popover's colour with a border and a small shadow, 16 px from the panel's edge so the scrollbar stays free. It takes the pointer from the row beneath it but lets the wheel through. The space beside it belongs to the rows. On that surface the source chip and the worktree picker lose their own outline; in the strip they keep it.

**Tab goes from the tabs to the tools to the content.** The tools have to paint after the content to be on top, and GPUI orders Tab stops by painting. The content is therefore a tab group, which comes after the stops outside one, and the dock is a second group after it.

**The Main window tells the panel its width before it draws.** The strip used to measure itself and correct the next frame, which would show the tools in the wrong place for a frame while the panel is dragged.

## Considered options

- **A toolbar row under the strip.** Rejected: it takes a row from every tab for good, and ADR 0150 removed that row from Changes.
- **Tools that appear on hover.** Rejected: they would be hard to find and out of reach of the keyboard, and the source chip has to be readable at a glance.
- **Tools over the rows with no room kept at the top.** Rejected: the first rows' line counts and buttons would stay covered in a list too short to scroll.
- **An overflow menu in the strip.** Rejected: it hides the source chip and the worktree picker, which say what the tab is showing.
- **Each tool on a surface of its own.** Rejected: two or three small boxes over scrolling rows read as clutter, and rows show through the gaps.

## Consequences

- In a panel that floats its tools, the first row starts 44 px below the strip instead of 4 px.
- When a drag crosses a switch point, the content moves by that difference and its scroll offset stays the same.
- In Spanish and French, two-digit counts and a pull request's mark take the four labels past 560 px. The tabs behind then still give up their label at that width.
- ADR 0248 says the strip reserves room for the worktree picker. It now does so only when the tools are in the strip.
