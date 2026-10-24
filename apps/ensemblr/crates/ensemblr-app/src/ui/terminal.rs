//! The terminal view (phase 9, Builder C): draws only the visible grid
//! from the screen's rows, through GPUI's line layout cache, in the
//! terminal font; takes keys, input methods, the mouse and the clipboard
//! for a Shell or a Terminal agent; and its context menu. A script's pane
//! takes no input and registers no handler.
