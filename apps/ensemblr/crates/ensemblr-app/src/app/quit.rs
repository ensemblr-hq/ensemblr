//! Closing and quitting (phase 7, Builder C; ADR 0105): closing the window
//! leaves the app in the tray, saying so the first time; Quit Ensemblr
//! (⌘Q) quits the app and leaves the daemon running; Stop all agents and
//! quit names how many Sessions it stops, asks, sends `Request::Stop`,
//! then quits.
