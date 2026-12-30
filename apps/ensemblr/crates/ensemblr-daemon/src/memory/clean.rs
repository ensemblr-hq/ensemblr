//! What keeps secrets out of the shared memory, which every Session reads and
//! every Machine gets: the values the daemon knows, and the shapes of common
//! tokens.

use ensemblr_core::memory::MemoryDraft;

use crate::integrations::secrets::pairs;
use crate::shared::Shared;

/// What stands where a secret was.
const REDACTED: &str = "[redacted]";

/// The fewest bytes a known value counts from. A memory is prose, where a
/// shorter one, `LOG_LEVEL=info` or `NODE_ENV=production`, is a word.
const KNOWN_LEAST: usize = 12;

/// The same for a value with a digit, which prose rarely holds.
const KNOWN_LEAST_WITH_DIGIT: usize = 8;

/// The first line of a PEM private key ends so, and so does its last.
const KEY_MARK: &str = "PRIVATE KEY-----";

/// A token's shape.
struct Shape {
    /// What it starts with.
    prefix: &'static str,
    /// Whether a byte may follow the prefix.
    follows: fn(u8) -> bool,
    /// The fewest such bytes a token has.
    least: usize,
    /// Whether a token always has a digit, where a word could pass otherwise.
    digit: bool,
}

/// Whether `byte` may be part of a token.
fn word(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_')
}

/// Whether `byte` may be part of an AWS access key id.
fn upper(byte: u8) -> bool {
    byte.is_ascii_uppercase() || byte.is_ascii_digit()
}

/// A shape of at least `least` word bytes after `prefix`.
const fn shape(prefix: &'static str, least: usize) -> Shape {
    Shape {
        prefix,
        follows: word,
        least,
        digit: false,
    }
}

/// The shapes of the tokens of `GitHub`, `GitLab`, Anthropic, `OpenAI`, Linear,
/// Slack and AWS.
const SHAPES: &[Shape] = &[
    shape("ghp_", 30),
    shape("gho_", 30),
    shape("ghu_", 30),
    shape("ghs_", 30),
    shape("ghr_", 30),
    shape("github_pat_", 30),
    shape("glpat-", 20),
    shape("sk-ant-", 20),
    shape("sk-proj-", 20),
    Shape {
        digit: true,
        ..shape("sk-", 32)
    },
    shape("lin_api_", 30),
    shape("lin_oauth_", 30),
    shape("xoxa-", 10),
    shape("xoxb-", 10),
    shape("xoxp-", 10),
    shape("xoxr-", 10),
    shape("xoxs-", 10),
    Shape {
        follows: upper,
        ..shape("AKIA", 16)
    },
    Shape {
        follows: upper,
        ..shape("ASIA", 16)
    },
];

/// `draft` with every secret in its name, description and text replaced, and
/// whether there was one.
///
/// Takes the daemon's `shared` state for its known values. None is named in
/// its place: two Machines that call one secret differently make the same
/// memory of one file.
pub(super) fn redacted(shared: &Shared, draft: &MemoryDraft) -> (MemoryDraft, bool) {
    let known = pairs(shared, None);
    let clean = |text: &str| without_tokens(&without_keys(&without_known(&known, text)));
    let cleaned = MemoryDraft {
        name: clean(&draft.name),
        kind: draft.kind,
        description: clean(&draft.description),
        text: clean(&draft.text),
    };
    let found = cleaned != *draft;
    (cleaned, found)
}

/// `text` with every one of the `known` values long enough to count replaced,
/// in their order, which is longest first.
fn without_known(known: &[(String, Vec<u8>)], text: &str) -> String {
    known
        .iter()
        .filter(|(_, value)| {
            value.len() >= KNOWN_LEAST
                || value.len() >= KNOWN_LEAST_WITH_DIGIT && value.iter().any(u8::is_ascii_digit)
        })
        .filter_map(|(_, value)| std::str::from_utf8(value).ok())
        .fold(text.to_owned(), |text, value| text.replace(value, REDACTED))
}

/// `text` with every PEM private key replaced, up to its end line or, for one
/// cut short, the end.
fn without_keys(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some((before, key)) = rest
        .match_indices("-----BEGIN ")
        .filter_map(|(start, _)| rest.split_at_checked(start))
        .find(|(_, key)| {
            key.split('\n')
                .next()
                .is_some_and(|line| line.contains(KEY_MARK))
        })
    {
        out.push_str(before);
        out.push_str(REDACTED);
        let after = key.find("-----END ").and_then(|end| {
            let tail = key.get(end..)?;
            tail.get(tail.find(KEY_MARK)? + KEY_MARK.len()..)
        });
        rest = after.unwrap_or_default();
    }
    out.push_str(rest);
    out
}

/// `text` with every token of a known shape replaced. A token starts a word,
/// so `task-list` isn't one of `sk-`.
fn without_tokens(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    let mut starts = true;
    let mut chars = rest.chars();
    while let Some(next) = chars.next() {
        if let Some(length) = token(rest).filter(|_| starts) {
            out.push_str(REDACTED);
            rest = rest.get(length..).unwrap_or_default();
            chars = rest.chars();
            starts = false;
            continue;
        }
        out.push(next);
        starts = !next.is_ascii_alphanumeric();
        rest = chars.as_str();
    }
    out
}

/// How many bytes of a token `text` starts with.
fn token(text: &str) -> Option<usize> {
    SHAPES.iter().find_map(|shape| {
        let tail = text.strip_prefix(shape.prefix)?.as_bytes();
        let run = tail
            .iter()
            .position(|byte| !(shape.follows)(*byte))
            .unwrap_or(tail.len());
        let fits =
            run >= shape.least && (!shape.digit || tail.iter().take(run).any(u8::is_ascii_digit));
        fits.then_some(shape.prefix.len() + run)
    })
}

#[cfg(test)]
mod tests {
    use super::{without_keys, without_known, without_tokens};

    #[test]
    fn a_known_value_counts_only_when_long_enough_and_is_never_named() {
        let known = |name: &str, value: &str| (name.to_owned(), value.as_bytes().to_vec());
        let ordinary = "Set NODE_ENV=production and see the information at level info.";
        let values = [known("NODE_ENV", "production"), known("LOG_LEVEL", "info")];

        assert_eq!(without_known(&values, ordinary), ordinary);
        for name in ["STAGING_TOKEN", "DEPLOY_TOKEN"] {
            let values = [known(name, "opaque-value-one"), known("PIN", "s3cretpw")];
            assert_eq!(
                without_known(&values, "opaque-value-one then s3cretpw"),
                "[redacted] then [redacted]"
            );
        }
    }

    #[test]
    fn every_token_shape_is_replaced() {
        let run = "Ab1".repeat(14);
        for token in [
            format!("ghp_{run}"),
            format!("github_pat_{run}"),
            format!("glpat-{run}"),
            format!("sk-ant-api03-{run}"),
            format!("sk-proj-{run}"),
            format!("sk-{run}"),
            format!("lin_api_{run}"),
            format!("xoxb-{}-abcdef", "1".repeat(10)),
            concat!("AKIA", "ABCDEFGH12345678").to_owned(),
        ] {
            assert_eq!(
                without_tokens(&format!("key: {token}.")),
                "key: [redacted].",
                "{token}"
            );
        }
    }

    #[test]
    fn words_that_only_look_like_a_prefix_stay() {
        for text in [
            "the task-list-of-every-open-question-in-the-project",
            concat!("sk", "-localisation-settings-for-every-new-window"),
            "ASIA_PACIFIC_ROLLOUT_STARTS_LATER",
            "ghp_ is GitHub's prefix",
        ] {
            assert_eq!(without_tokens(text), text);
        }
    }

    #[test]
    fn a_private_key_is_replaced_whole_and_a_certificate_stays() {
        let certificate = "-----BEGIN CERTIFICATE-----\nAAAA\n-----END CERTIFICATE-----";
        let key = concat!(
            "-----BEGIN OPENSSH ",
            "PRIVATE KEY-----\nb3Bl\n-----END OPENSSH PRIVATE KEY-----"
        );

        assert_eq!(
            without_keys(&format!("{certificate}\n{key}\nafter")),
            format!("{certificate}\n[redacted]\nafter")
        );
        assert_eq!(
            without_keys(concat!("-----BEGIN ", "PRIVATE KEY-----\ncut short")),
            "[redacted]"
        );
    }
}
