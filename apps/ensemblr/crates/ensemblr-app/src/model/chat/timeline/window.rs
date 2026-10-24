//! The bounded window of entries one tab holds (phase 8, Builder A; the
//! plan's §3.3 and Q1): the newest page when it opens, older pages
//! prepended as the view nears the top (`ReadTimeline { before }`), newer
//! ones appended coming back down (`ReadTimeline { after }`), the far side
//! evicted past the cap, and each change's row operations (reset, splice,
//! remeasure) for the list. While the window doesn't hold the newest
//! entry, live appends only count as unseen; Jump to latest opens the
//! newest page again.
