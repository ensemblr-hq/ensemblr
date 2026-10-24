//! The live tail (phase 8, Builder A): the blocks a Session is still
//! writing, text, thinking and a tool call's input, folded from its feed's
//! `Begin`, `Append` and `Entry { completes }` changes, and replaced whole
//! by a resync. The state side parses text and thinking as they grow
//! (`state::chat::timeline::LiveView`).
