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
    Fitted {
        text: text.chars().take(limit).collect(),
        omitted: text.chars().count().saturating_sub(limit),
    }
}

/// `text`'s last `limit` characters: a job's tail, cut from the front.
#[must_use]
pub fn tail(text: &str, limit: usize) -> Fitted {
    let omitted = text.chars().count().saturating_sub(limit);
    Fitted {
        text: text.chars().skip(omitted).collect(),
        omitted,
    }
}

/// The most characters one field of a conversation page carries
/// (`read_conversation`).
pub const FIELD_CHARS: usize = 2_000;

/// `items`, in order, as many whole as fit in `budget` by `weight`, and
/// the rest, which didn't: a diff cut on whole files, a page on whole
/// entries. The first item that doesn't fit ends the kept run, so what is
/// kept is a prefix.
pub fn whole<T>(
    items: impl IntoIterator<Item = T>,
    budget: usize,
    weight: impl Fn(&T) -> usize,
) -> (Vec<T>, Vec<T>) {
    let mut used = 0usize;
    let mut kept = Vec::new();
    let mut omitted = Vec::new();
    for item in items {
        let cost = weight(&item);
        if omitted.is_empty() && used.saturating_add(cost) <= budget {
            used += cost;
            kept.push(item);
        } else {
            omitted.push(item);
        }
    }
    (kept, omitted)
}

/// `value` with every string in it cut to its first `limit` characters,
/// and whether any was cut: one entry of a conversation page.
#[must_use]
pub fn strings(value: serde_json::Value, limit: usize) -> (serde_json::Value, bool) {
    use serde_json::Value;
    match value {
        Value::String(text) => {
            let fitted = head(&text, limit);
            let cut = fitted.omitted > 0;
            (Value::String(fitted.text), cut)
        }
        Value::Array(items) => {
            let (items, cut): (Vec<_>, Vec<_>) =
                items.into_iter().map(|item| strings(item, limit)).unzip();
            (Value::Array(items), cut.into_iter().any(|cut| cut))
        }
        Value::Object(fields) => {
            let mut any = false;
            let fields = fields
                .into_iter()
                .map(|(key, field)| {
                    let (field, cut) = strings(field, limit);
                    any |= cut;
                    (key, field)
                })
                .collect();
            (Value::Object(fields), any)
        }
        other => (other, false),
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::{head, strings, tail, whole};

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

    #[test]
    fn whole_items_fit_as_a_prefix_and_the_rest_is_named() {
        let (kept, omitted) = whole(["aaaa", "bb", "cccc", "d"], 7, |item| item.len());
        assert_eq!(kept, ["aaaa", "bb"]);
        assert_eq!(
            omitted,
            ["cccc", "d"],
            "a small item after a big cut stays cut"
        );
        let (kept, omitted) = whole(Vec::<&str>::new(), 0, |item| item.len());
        assert!(kept.is_empty() && omitted.is_empty());
    }

    #[test]
    fn every_string_in_an_entry_is_capped() {
        let entry = json!({"kind": "tool_result", "output": "x".repeat(10), "lines": ["abcdef", "ab"], "n": 3});
        let (capped, cut) = strings(entry, 4);
        assert!(cut);
        assert_eq!(capped["output"], "xxxx");
        assert_eq!(capped["lines"], json!(["abcd", "ab"]));
        assert_eq!(capped["n"], 3);
        let (_, cut) = strings(json!({"kind": "text"}), 4);
        assert!(!cut);
    }
}
