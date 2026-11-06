# A history table grows into the room beside the reading column

Superseded by ADR 0135. A table now stays inside the reading column in every view: the history's tables no longer grow into the room beside it, and short columns such as ratings and prices keep their line while the prose beside them wraps. The text below is kept as the record of the earlier decision.

The Task's history keeps every row in a reading column 720 px wide, centred in the history. ADR 0061 lays a table's columns out in the width of its box, which is that column, and wraps them between words before it scrolls. A table of six or more columns in a wide window wraps its cells into narrow stacks of two or three words, or scrolls, while the history has hundreds of pixels free on either side of the column. The owner wants such a table to use that room. Prose keeps the 720 px column.

## Decision

**Only the width changes.** A table in the Task's history first lays its columns out in its column, as before. When its cells don't all fit on one line there, it may grow by as much as they need, up to the room beside the column on either side, and lays them out in that width with `column_widths`. Past that it wraps between words, and below its floors it scrolls, in ADR 0061's order. A table that fits its column stays exactly as it was.

**It grows about its own middle.** The box widens by the same amount on both sides, so it stays centred on the column. The room on a side is how far the column is from the history's edge, inside the rows' 24 px gutter, so the box never reaches the history's scrollbar or the Outputs panel beside it. A table indented in a list or a quote takes the smaller of its two sides.

**The history marks its edges; the table measures its column.** The Task view lays `markdown::history_edges()` over its history, inside the gutter, ahead of the rows. During each frame's prepaint it records the history's left and right edges in a GPUI global, keyed by window. A table drawn with `markdown::History` measures the wrapper it sits in, which never grows, so its own growth can't change what it measures. From that wrapper it learns its column's width and the room beside it a frame late, as ADR 0061's box did. With no edges recorded for its window it doesn't grow.

**Only the history's answers grow.** `markdown::History` draws Claude's answers in the Task's history and the answer still streaming in, so a table keeps its width when the answer finishes. Everything else keeps `markdown::Claude` or `markdown::pane_tables()`: the Quick panel, the Outputs previews, a Question's preview, the Automation prompt, a command's output and every Ensemblr view.

## Considered options

- **Widening the reading column for a message with a table.** The prose around the table would run wider than 720 px too, which is what the column is there to stop.
- **Letting every table grow, in every view.** The Quick panel and the panes have no room beside their text, and Ensemblr's timeline lays its rows out differently. A table there would grow into nothing or over something else.
- **Having the Task view pass the room down as a number.** A table can't see the view it is drawn in, and the room depends on where the table sits, so a table in a list would grow past the history's edge on one side.

## Consequences

- A wide table in a wide window wraps less and scrolls less. `table-main` shows the six-column table grown to the gutters; at the Main window's smallest size (`table-min`) there is little room beside the column, so it still scrolls.
- The global keeps an entry for each window that has shown a Task, a few bytes each, after the window closes.
- The table's width is now measured from its wrapper, less the box's 1 px border, on every surface, not from a canvas inside the box.
