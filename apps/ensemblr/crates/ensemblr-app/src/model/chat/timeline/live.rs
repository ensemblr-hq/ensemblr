//! The live tail (phase 8, Builder A): the blocks a Session is still
//! writing, text, thinking and a tool call's input, folded from its feed's
//! `Begin`, `Append` and `Entry { completes }` changes, and replaced whole
//! by a resync. The state side parses text and thinking as they grow
//! (`state::chat::timeline::LiveView`).
//!
//! Each block keeps its whole text, so the entry that seals it can be
//! recognised as the same text, and its last [`TAIL_CHARS`] characters,
//! which is what a row shows of a tool call's input or of thinking while it
//! streams; growing a block costs its delta, never its length.

use ensemblr_client::{LiveBlock, LiveKind};

/// How much of a block's end a row shows while it streams.
pub(crate) const TAIL_CHARS: usize = 200;

/// One block being written.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Block {
    /// Its number in the Session.
    pub(crate) number: u32,
    /// What it holds.
    pub(crate) kind: LiveKind,
    /// Its text so far.
    pub(crate) text: String,
}

impl Block {
    /// The last [`TAIL_CHARS`] characters of its text.
    pub(crate) fn tail(&self) -> &str {
        tail(&self.text, TAIL_CHARS)
    }
}

/// The blocks a Session is writing, oldest first.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct LiveTail {
    blocks: Vec<Block>,
}

impl LiveTail {
    /// The tail a feed's view starts from.
    pub(crate) fn of(live: &[LiveBlock]) -> Self {
        Self {
            blocks: live
                .iter()
                .map(|block| Block {
                    number: block.block,
                    kind: block.kind.clone(),
                    text: block.text.clone(),
                })
                .collect(),
        }
    }

    /// Its blocks, oldest first.
    pub(crate) fn blocks(&self) -> &[Block] {
        &self.blocks
    }

    /// Block `block` starts: its index.
    pub(crate) fn begin(&mut self, block: u32, kind: LiveKind) -> usize {
        if let Some(index) = self.index(block) {
            return index;
        }
        self.blocks.push(Block {
            number: block,
            kind,
            text: String::new(),
        });
        self.blocks.len() - 1
    }

    /// More of block `block`: its index, if it is being written.
    pub(crate) fn append(&mut self, block: u32, text: &str) -> Option<usize> {
        let index = self.index(block)?;
        self.blocks.get_mut(index)?.text.push_str(text);
        Some(index)
    }

    /// Block `block` ended with an entry: its index and the block.
    pub(crate) fn complete(&mut self, block: u32) -> Option<(usize, Block)> {
        let index = self.index(block)?;
        Some((index, self.blocks.remove(index)))
    }

    fn index(&self, block: u32) -> Option<usize> {
        self.blocks.iter().position(|each| each.number == block)
    }
}

/// The last `chars` characters of `text`.
pub(crate) fn tail(text: &str, chars: usize) -> &str {
    let start = text
        .char_indices()
        .rev()
        .nth(chars.saturating_sub(1))
        .map_or(0, |(at, _)| at);
    if chars == 0 {
        ""
    } else {
        text.get(start..).unwrap_or_default()
    }
}

#[cfg(test)]
mod tests {
    use ensemblr_client::{LiveBlock, LiveKind};

    use super::{LiveTail, tail};

    #[test]
    fn blocks_begin_grow_and_complete() {
        let mut live = LiveTail::of(&[LiveBlock {
            block: 1,
            kind: LiveKind::Thinking,
            text: "Hm".to_owned(),
        }]);
        assert_eq!(live.begin(2, LiveKind::Text), 1);
        assert_eq!(live.append(1, "m."), Some(0));
        assert_eq!(live.append(2, "Hello"), Some(1));
        assert_eq!(live.append(9, "lost"), None);
        let (index, block) = live.complete(1).unwrap();
        assert_eq!((index, block.text.as_str()), (0, "Hmm."));
        assert_eq!(live.blocks().len(), 1);
        assert_eq!(live.blocks()[0].tail(), "Hello");
    }

    #[test]
    fn a_tail_counts_characters() {
        assert_eq!(tail("abcdef", 3), "def");
        assert_eq!(tail("ab", 3), "ab");
        assert_eq!(tail("éèê", 2), "èê");
        assert_eq!(tail("abc", 0), "");
    }
}
