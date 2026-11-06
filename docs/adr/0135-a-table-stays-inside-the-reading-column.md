# A table stays inside the reading column

Supersedes ADR 0130. That ADR let a table in the Task's history grow past the 720 px reading column into the room beside it, about its middle, out to the history's gutters. On 2026-11-06 the owner saw what that does to an ordinary answer: a three-column table with a sentence in its middle column spread far to the left and right of the paragraphs above and below it, and the answer no longer read as one column. A table belongs to the text around it, so it keeps that text's width.

ADR 0061 still holds. Columns of prose wrap between words before a table scrolls, a table that doesn't fit scrolls sideways in its own box under a scrollbar, and its right edge fades while there are more columns to scroll to.

## Decision

**A table is never wider than the column it sits in.** Its box fills that column, in Concierge's Task history, in the Quick panel and in Ensemblr's transcript alike. Nothing measures the room beside the column any more: `markdown::History`, `markdown::history_edges()`, `Answers::history` and the GPUI global of each window's history edges are gone, and the history draws its answers with `markdown::Answer` and `Answers::answer`, as every other view does.

**Short columns keep their line.** `model::table::column_widths` calls a column short when its widest cell, padding and divider included, is no more than 140 px (`SHORT_MAX`): a rating such as "4.7★ (10), 8 left", a price, a count or a date. With room for every cell on one line the columns take their cells and share out the rest, as before. With less, the columns of prose wrap down to one common width while the short ones keep their cells whole. Only once the prose is down to its longest words do the short columns wrap too, the widest first, down to their own longest words. A value never breaks across lines while a sentence beside it could have wrapped instead.

**A table scrolls only below its floors.** When even every column at its longest word (capped at 160 px, `WORD_FLOOR_MAX`) is wider than the column, the table scrolls sideways, as ADR 0061 says. Since it no longer has to fit, a short column then keeps its line and any other column is as wide as its widest cell up to 160 px, so a name like "EMSea exercise board" stays on one or two lines instead of stacking a word to a line.

## Considered options

- **Keeping ADR 0130's growth for tables of many short columns only.** Any table wider than the text around it breaks the column the owner wants kept, whatever its columns hold, and a rule for when a table may grow would be one more thing to explain.
- **Shrinking every column by the same share.** A rating or a price would break mid-value while the sentence next to it still had room to wrap.
- **A sticky first column while a table scrolls.** It would keep each row's name in view. GPUI paints later siblings over earlier ones, so the first cell would have to be drawn twice, once in the row to size it and once on top, which doubles its text views and splits its selection. Left for later.

## Consequences

- A table with a long sentence in one column wraps that sentence inside the column instead of spreading to the window's edges. `table-main`, `table-wide` and `table-min` show the owner's table at 1280, 2560 and 760 px; `timeline-tables` shows it in Ensemblr at every size.
- A wide table of figures scrolls in the column where ADR 0130 would have grown it. `table-scrolls` and `table-quick-scrolled` show a year of prices that scrolls in the Main window and in the Quick panel.
- Widening a scrolling table's box until its floors fit can narrow a column that was wider while it scrolled. Past that point, widening the box never narrows a column.
