//! Text and thinking blocks, and the messages that hold them.

use ensemblr_harness::{
    AssistantMessage, ContentBlock, Delta, Event, Message, MessageDelta, StreamEvent,
};
use serde_json::Map;

use super::{Open, Player, issue};
use crate::prose::Prose;
use crate::script::Words;
use crate::stamp::push_stamp;

/// A thinking block's signature.
const SIGNATURE: &str = "fake-signature";

/// One text or thinking block being streamed: its index and kind.
#[derive(Debug, Clone, Copy)]
struct Live {
    index: usize,
    thinking: bool,
}

impl Player {
    /// A text or thinking block: streamed on the main thread, one complete
    /// message inside a Subagent.
    pub(super) fn block(&mut self, words: &Words, thinking: bool, parent: Option<&str>) {
        if let Some(parent) = parent {
            let text = self.stream(words, None);
            let id = issue(&mut self.ids.messages, "msg-");
            self.assistant(id, content(thinking, text), Some(parent));
            return;
        }
        let index = self.open_block();
        self.partial(StreamEvent::ContentBlockStart {
            index,
            content_block: content(thinking, String::new()),
            extra: Map::new(),
        });
        let text = self.stream(words, Some(Live { index, thinking }));
        if thinking {
            self.delta(
                index,
                Delta::Signature {
                    signature: SIGNATURE.to_owned(),
                    extra: Map::new(),
                },
            );
        } else {
            self.answer = Some(text.clone());
        }
        let id = self.message_id();
        self.assistant(id, content(thinking, text), None);
        self.partial(StreamEvent::ContentBlockStop {
            index,
            extra: Map::new(),
        });
    }

    /// The deltas of `words`, `live` on the main thread; the time they take
    /// passes either way. Returns the whole text, stamps included.
    fn stream(&mut self, words: &Words, live: Option<Live>) -> String {
        let mut text = String::new();
        match words {
            Words::Tokens(count) => {
                let mut prose = Prose::default();
                let mut left = u64::from(*count);
                while left > 0 {
                    let tokens = self.tokens_per_delta().min(left);
                    let mut piece = String::new();
                    for token in 0..tokens {
                        prose.push_token(&mut self.rng, &mut piece, left - token == 1);
                    }
                    left -= tokens;
                    self.piece(piece, tokens, live, &mut text);
                }
            }
            Words::Literal(literal) => {
                let tokens: Vec<&str> = literal.split_inclusive(char::is_whitespace).collect();
                let mut rest = tokens.as_slice();
                while !rest.is_empty() {
                    let take = usize::try_from(self.tokens_per_delta()).unwrap_or(usize::MAX);
                    let (now, later) = rest.split_at(take.min(rest.len()));
                    rest = later;
                    let tokens = u64::try_from(now.len()).unwrap_or(u64::MAX);
                    self.piece(now.concat(), tokens, live, &mut text);
                }
            }
        }
        text
    }

    /// How many tokens the next delta carries: at least one.
    fn tokens_per_delta(&mut self) -> u64 {
        let (least, most) = self.script.tokens_per_delta;
        self.rng.between(least.into(), most.into()).max(1)
    }

    /// One delta of `tokens` tokens: its time passes, and on the main
    /// thread it is stamped when its turn comes and handed out.
    fn piece(&mut self, mut piece: String, tokens: u64, live: Option<Live>, text: &mut String) {
        self.at = self.at.saturating_add(self.interval(tokens));
        if let Some(Live { index, thinking }) = live {
            self.ids.deltas += 1;
            if self
                .stamp_every
                .is_some_and(|every| self.ids.deltas.is_multiple_of(every))
            {
                push_stamp(
                    &mut piece,
                    self.start_ns.saturating_add(self.scaled(self.at)),
                );
            }
            text.push_str(&piece);
            let delta = if thinking {
                Delta::Thinking {
                    thinking: piece,
                    extra: Map::new(),
                }
            } else {
                Delta::Text {
                    text: piece,
                    extra: Map::new(),
                }
            };
            self.delta(index, delta);
        } else {
            text.push_str(&piece);
        }
    }

    /// The index of a new block of the open message, opening one first if
    /// none is.
    pub(super) fn open_block(&mut self) -> usize {
        let open = self.open.take().unwrap_or_else(|| self.start_message());
        let index = open.blocks;
        self.open = Some(Open {
            blocks: index + 1,
            ..open
        });
        index
    }

    /// Starts a message.
    fn start_message(&mut self) -> Open {
        let id = issue(&mut self.ids.messages, "msg-");
        self.partial(StreamEvent::MessageStart {
            message: Message {
                id: id.clone(),
                model: self.script.name.clone(),
                content: Vec::new(),
                stop_reason: None,
                extra: Map::new(),
            },
            extra: Map::new(),
        });
        Open { id, blocks: 0 }
    }

    /// Closes the open message, if one is, for `stop_reason`.
    pub(super) fn close(&mut self, stop_reason: &str) {
        if self.open.take().is_some() {
            self.partial(StreamEvent::MessageDelta {
                delta: MessageDelta {
                    stop_reason: Some(stop_reason.to_owned()),
                    extra: Map::new(),
                },
                extra: Map::new(),
            });
            self.partial(StreamEvent::MessageStop { extra: Map::new() });
        }
    }

    pub(super) fn message_id(&self) -> String {
        self.open
            .as_ref()
            .map(|open| open.id.clone())
            .unwrap_or_default()
    }

    pub(super) fn assistant(&mut self, id: String, block: ContentBlock, parent: Option<&str>) {
        self.push(Event::Assistant(AssistantMessage {
            message: Message {
                id,
                model: self.script.name.clone(),
                content: vec![block],
                stop_reason: None,
                extra: Map::new(),
            },
            parent_tool_use_id: parent.map(str::to_owned),
            session_id: self.session.clone(),
            error: None,
            extra: Map::new(),
        }));
    }

    pub(super) fn delta(&mut self, index: usize, delta: Delta) {
        self.partial(StreamEvent::ContentBlockDelta {
            index,
            delta,
            extra: Map::new(),
        });
    }
}

/// A text or thinking block holding `text`.
fn content(thinking: bool, text: String) -> ContentBlock {
    if thinking {
        ContentBlock::Thinking {
            thinking: text,
            extra: Map::new(),
        }
    } else {
        ContentBlock::Text {
            text,
            extra: Map::new(),
        }
    }
}
