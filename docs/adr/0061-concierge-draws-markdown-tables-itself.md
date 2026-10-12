# Concierge draws Markdown tables itself

THE-276 moved Claude's tables to gpui-base's scrolling table layout, which a `TextViewStyle` with `overflow_x: scroll` on its table turns on. THE-280 found two things that layout gets wrong. A column stops shrinking at half its widest cell, kept between 160 and 480 px, so a table of prose scrolls sideways in the Quick panel when wrapping between words would have fit. And the box scrolls with a trackpad or Shift+wheel but draws no scrollbar, so with a plain mouse wheel a wide table looks cut off. The floors are private constants in `render_table` and the scroll handle is private too, so no style or hook reaches either.

gpui-base, gpui-component and gpui-kit 0.7.2 and 0.7.3 came out on 2026-10-12. 0.7.3 only bumps the versions. 0.7.2 rewrites `render_table`: the default layout now measures cells too and shrinks the widest columns first, a scrolling table gets `RoundedFrameCover` for its corners, and the paragraph gap drops from 1 to 0.75 rem. The scrolling floors keep their private constants (`CELL_WRAP_MIN_PX`, `CELL_WRAP_MAX_PX`), `horizontal_scroll_area` still draws no scrollbar, and the table's scroll handle stays private. Neither problem goes away with the bump.

## Decision

**A Markdown plugin takes tables over.** `crates/concierge-linux/src/ui/markdown/table.rs` registers a block parser that turns every table node into a `model::table::Table` (its cells' source, their text in runs of one style, the alignments and the table as Markdown on its own, built from the cells), and a renderer that draws it. `markdown::Claude`, a `TextViewPlugin`, gives a `TextView` of Claude's text the style it had and these extensions. The Question preview takes `markdown::pane_tables()`, which draws tables on the pane's surface instead of a box.

**Columns are sized by a pure function.** `model::table::column_widths` takes what each column needs, its longest word and its widest cell on one line, and the inside of the box. With room for every cell, the columns take their cells and share out the rest. With less, the widest columns wrap down to one common width and the narrow ones keep theirs. No column goes below its floor: its longest word, or 160 px (`WORD_FLOOR_MAX`) if the word is longer. Below the floors the table keeps them and scrolls. The renderer measures words and cells with the text style the table is drawn in, bold, italic and code included, and adds a space to each word so a full line never wraps before its trailing space.

**The box learns its width a frame late.** A block renderer gets no layout, so a `canvas` in the box records its width in the table's keyed state and notifies when it changes. The first frame lays the columns out at their cells' widths and lets flex squeeze them, and the next has the real layout.

**A wide table scrolls under a scrollbar.** The rows sit in a track as wide as the floors, clipped by the box. gpui-component's `ScrollableMask` takes a sideways swipe and Shift+wheel, as gpui-base's own table did, and a `Scrollbar` in `ScrollbarMode::Always` sits in a strip left free under the rows. A table that fits again goes back to its first column.

**Each cell is a `TextView` of its own.** A cell holds inline Markdown only, so it is drawn from its source with a marker at the start of a line escaped (`-`, `# of users`, `1.`, `> 5 ms`, a fence, an HTML tag): left alone, `TextView` would draw it as a list, a heading or a quote. The table's `\|` is unescaped. Its text can be selected. The window orders text views by when their paint ends, and a cell's ends before the message around it, so a selection that took cells and message both would copy the cells out of order. So the cells take part in selections only while the pointer rests on the table with no button held, and a drag that started in a cell drops them once it leaves the table. "Copy table" in the box's top right corner, shown while the pointer is over the table, copies the table as Markdown, built from its cells, so a table in a quote or a list copies without the quote's or the list's marks.

## Considered options

- **Bumping to 0.7.3.** It fixes neither problem, as above.
- **Making the floors and the scrollbar configurable upstream, then bumping.** The right fix in the long run, but it waits on someone else's release, and THE-280 is about tables we show now.
- **Forking gpui-base**, with `[patch.crates-io]` or a git dependency. It is 113,000 lines, and we would have to publish the fork and carry it across every GPUI bump. `deny.toml` keeps git sources out on purpose (ADR 0015).
- **Cells as plain styled text, outside any selection.** A selection over the table would copy it cleanly, but nobody could select one value from a table, a path or a command, which is the most common thing anyone copies out of one.
- **A selection scope per table**, made the window's on a press in it. gpui-component's `Root` sets the window's scope back to its dialog's, its sheet's or the default every time it renders, so the table's scope wouldn't last a frame.

## Consequences

- Selection inside a table works differently. Selecting inside one cell, or from one cell into the next, works, in reading order. A selection of the text around a table copies the whole table in its place, a line per row and a tab between cells. A drag from the text into a cell stops at the table, and one from a cell out of the table takes no cell: past the end of the message it selects nothing. `ui::markdown::tests` pins each of these down. The "Copy" button under an answer still copies all of it as Markdown.
- gpui-base's `RangeHighlight`s don't paint custom blocks, so a search that highlights text in a message, should we add one, won't reach a table's cells.
- A word longer than 160 px, such as an address, can break when its column has to shrink. The split is by whitespace, so words are measured a little wider than GPUI wraps them (it also breaks after `/`), and a table sometimes scrolls a few pixels before it strictly has to.
- The table's look comes from the theme in our code (border, header colors, radius, surface), not from `TextViewStyle`'s `table`, `table_head` and `table_cell`, which no longer do anything for Claude's text.
- Whoever bumps GPUI should check whether gpui-base has made the floors and the scrollbar configurable. If it has, this plugin can go.
