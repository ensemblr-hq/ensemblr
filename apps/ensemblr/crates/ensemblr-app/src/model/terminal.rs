//! A terminal's screen as plain data (phase 9, Builder C): the rows the
//! daemon's frames left, each kept as shaped-once strings until a frame
//! changes it, the cursor, the selection, the scroll position and the
//! modes; the grid size bounds and a cell make; the cell under a point;
//! a GPUI keystroke as a key and modifiers; and which chords are the
//! app's. A hidden terminal has none of it.
