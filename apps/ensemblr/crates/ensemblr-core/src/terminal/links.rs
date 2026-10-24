//! The `http://` and `https://` addresses in a row's text, which the app
//! underlines and opens with the platform's modifier held. Phase 9,
//! Builder B.

use std::ops::Range;

/// The byte ranges of the addresses in `text`, left to right. An address
/// ends at whitespace, at a quote or angle bracket, and before a closing
/// bracket or a sentence's last punctuation it doesn't open.
#[must_use]
#[expect(clippy::unimplemented, reason = "phase 9 step 0: Builder B implements")]
pub fn detect(text: &str) -> Vec<Range<usize>> {
    let _ = text;
    unimplemented!("phase 9, Builder B")
}
