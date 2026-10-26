//! Fitting what an agent reads (phase 12's §3.10): every payload stays
//! under [`MAX_AGENT_PAYLOAD_CHARS`], and a result says what it cut. These
//! two cuts are the lead's; Builder C adds the structured fits (a diff by
//! whole files, a conversation page) beside them.

/// The most characters one answer carries to an agent.
pub const MAX_AGENT_PAYLOAD_CHARS: usize = 32_000;

/// A brief report's length in a wait (`reports: "brief"`).
pub const BRIEF_REPORT_CHARS: usize = 1_200;

/// Text cut to a limit.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Fitted {
    /// What is kept.
    pub text: String,
    /// How many characters were cut.
    pub omitted: usize,
}

/// `text`'s first `limit` characters.
#[must_use]
pub fn head(text: &str, limit: usize) -> Fitted {
    match text.char_indices().nth(limit) {
        None => Fitted {
            text: text.to_owned(),
            omitted: 0,
        },
        Some((at, _)) => Fitted {
            text: text[..at].to_owned(),
            omitted: text[at..].chars().count(),
        },
    }
}

/// `text`'s last `limit` characters: a job's tail, cut from the front.
#[must_use]
pub fn tail(text: &str, limit: usize) -> Fitted {
    let total = text.chars().count();
    let omitted = total.saturating_sub(limit);
    let at = text
        .char_indices()
        .nth(omitted)
        .map_or(text.len(), |(at, _)| at);
    Fitted {
        text: text[at..].to_owned(),
        omitted,
    }
}

#[cfg(test)]
mod tests {
    use super::{head, tail};

    #[test]
    fn a_cut_keeps_whole_characters_and_counts_what_it_dropped() {
        let text = "héllo wörld";
        assert_eq!(head(text, 4).text, "héll");
        assert_eq!(head(text, 4).omitted, 7);
        assert_eq!(tail(text, 5).text, "wörld");
        assert_eq!(tail(text, 5).omitted, 6);
        assert_eq!(head(text, 99).omitted, 0);
        assert_eq!(tail(text, 99).text, text);
        assert_eq!(tail("", 0).text, "");
    }
}
