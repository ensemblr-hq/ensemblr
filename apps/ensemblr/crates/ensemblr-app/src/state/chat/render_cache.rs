//! Each sealed entry's parsed text (phase 8, Builder A; the plan's §3.4):
//! one LRU per window of `TextViewState`s by Session, entry and part, each
//! with its content's hash, so a sealed answer is parsed once (the live
//! tail's state moves in when its block seals) and a tab that isn't on
//! screen holds none. Text up to 4 KiB parses as it is made, for an exact
//! first height; longer text parses in the background, its row a skeleton
//! until then.
