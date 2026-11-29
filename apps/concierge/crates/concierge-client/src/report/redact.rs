//! Masks anything in a report that looks like a credential, so the text
//! "Copy diagnostics" puts on the clipboard is safe to paste into a bug
//! report (ADR 0040). It is a net, not a guarantee: the daemon already
//! leaves environment values other than `PATH` out of what it reports.

/// What a masked secret turns into.
const MASK: &str = "[redacted]";

/// The shortest run of key-like characters that is taken for a secret.
const LONG_RUN: usize = 32;
/// The fewest characters after `sk-` that make an API key.
const KEY_BODY: usize = 10;
/// The length each part of a dotted token must reach, when it doesn't start
/// the way a JWT header does, to be taken for a JWT.
const JWT_PART: usize = 16;
/// The length of the hash a Nix store path starts its name with.
const STORE_HASH: usize = 32;
/// The most characters a word of a long file or directory name has before a
/// run in a path is taken for a secret instead.
const NAME_WORD: usize = 12;
/// The fewest words that make a long run in a path a name.
const NAME_WORDS: usize = 3;

/// `text` with every credential-looking piece replaced by `[redacted]`:
/// `sk-…` keys, the token after `Bearer `, JWT-shaped `aaa.bbb.ccc`
/// triples, any run of 32 or more hex or base64 characters, and the
/// password in a URL (`https://user:pass@host` keeps `user` and `host`).
///
/// Ordinary paths, `PATH` lists, versions and UUIDs stay as they are.
#[must_use]
pub fn redact(text: &str) -> String {
    let text = mask_url_passwords(text);
    let text = mask_bearer_tokens(&text);
    let text = mask_api_keys(&text);
    mask_long_tokens(&text)
}

/// Whether `c` can be part of a key: base64 and base64url, less `/`, which
/// separates path segments and so ends a run.
fn is_key_char(c: char) -> bool {
    c.is_ascii_alphanumeric() || matches!(c, '+' | '-' | '_')
}

/// Replaces the password in every `scheme://user:password@host`.
fn mask_url_passwords(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(at) = rest.find("://") {
        let (head, tail) = rest.split_at(at + 3);
        out.push_str(head);
        let authority_end = tail
            .find(|c: char| {
                c.is_whitespace() || matches!(c, '/' | '?' | '#' | '"' | '\'' | '<' | '>')
            })
            .unwrap_or(tail.len());
        let (authority, after) = tail.split_at(authority_end);
        match userinfo_password(authority) {
            Some((user, host)) => {
                out.push_str(user);
                out.push(':');
                out.push_str(MASK);
                out.push('@');
                out.push_str(host);
            }
            None => out.push_str(authority),
        }
        rest = after;
    }
    out.push_str(rest);
    out
}

/// The user name and the host of an authority that carries a password.
fn userinfo_password(authority: &str) -> Option<(&str, &str)> {
    let (userinfo, host) = authority.rsplit_once('@')?;
    let (user, password) = userinfo.split_once(':')?;
    (!password.is_empty()).then_some((user, host))
}

/// Replaces the token after every `Bearer `, whatever its case.
fn mask_bearer_tokens(text: &str) -> String {
    const WORD: &str = "bearer ";
    let lower = text.to_ascii_lowercase();
    let mut out = String::with_capacity(text.len());
    let mut from = 0;
    // `lower` has `text`'s bytes where it matters: lowering ASCII keeps
    // every character's length, so the offsets found in one fit the other.
    while let Some(found) = lower.get(from..).and_then(|rest| rest.find(WORD)) {
        let start = from + found;
        let token_start = start + WORD.len();
        let token_end = text
            .get(token_start..)
            .and_then(|rest| {
                rest.find(|c: char| c.is_whitespace() || matches!(c, '"' | '\'' | ',' | ';'))
            })
            .map_or(text.len(), |n| token_start + n);
        out.push_str(text.get(from..token_start).unwrap_or_default());
        if token_end > token_start {
            out.push_str(MASK);
        }
        from = token_end;
    }
    out.push_str(text.get(from..).unwrap_or_default());
    out
}

/// Replaces every `sk-…` key that starts a word.
fn mask_api_keys(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut previous: Option<char> = None;
    let mut chars = text.char_indices().peekable();
    while let Some((index, c)) = chars.next() {
        let starts_word = previous.is_none_or(|p| !p.is_ascii_alphanumeric() && p != '_');
        let key = text.get(index..).filter(|rest| rest.starts_with("sk-"));
        if let Some(key) = key.filter(|_| starts_word) {
            let run: usize = key
                .chars()
                .take_while(|c| is_key_char(*c))
                .map(char::len_utf8)
                .sum();
            if run - 3 >= KEY_BODY {
                out.push_str(MASK);
                previous = Some(']');
                while chars.next_if(|(i, _)| *i < index + run).is_some() {}
                continue;
            }
        }
        out.push(c);
        previous = Some(c);
    }
    out
}

/// Replaces JWTs and long hex or base64 runs. A run that follows a `/` is
/// masked too, so a token in a URL path doesn't pass, except where it is
/// what a path holds: the hash that starts a Nix store path's name, or a
/// long directory name made of words (see [`is_name`]). A directory name of
/// 32 or more characters without separators is masked too, an accepted
/// trade-off.
fn mask_long_tokens(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut previous: Option<char> = None;
    let mut rest = text;
    while let Some(c) = rest.chars().next() {
        if is_key_char(c) || c == '.' {
            let end = rest
                .find(|c: char| !(is_key_char(c) || c == '.'))
                .unwrap_or(rest.len());
            let (token, after) = rest.split_at(end);
            out.push_str(&mask_token(token, previous == Some('/')));
            previous = token.chars().last();
            rest = after;
        } else {
            out.push(c);
            previous = Some(c);
            rest = rest.get(c.len_utf8()..).unwrap_or_default();
        }
    }
    out
}

/// A run of key characters and dots, masked whole when it is a JWT and piece
/// by piece when it holds a long key-like run. `in_path` says a `/` came
/// right before it.
fn mask_token(token: &str, in_path: bool) -> String {
    if in_path && starts_with_store_hash(token) {
        return token.to_owned();
    }
    if is_jwt(token) {
        return MASK.to_owned();
    }
    token
        .split('.')
        .map(|piece| {
            if looks_like_secret(piece) && !(in_path && is_name(piece)) {
                MASK
            } else {
                piece
            }
        })
        .collect::<Vec<_>>()
        .join(".")
}

/// Whether `token` starts with the hash of a Nix store path's name: 32
/// characters of Nix's lowercase base32, then a `-`.
fn starts_with_store_hash(token: &str) -> bool {
    const BASE32: &str = "0123456789abcdfghijklmnpqrsvwxyz";
    let bytes = token.as_bytes();
    bytes.len() > STORE_HASH
        && bytes.get(STORE_HASH) == Some(&b'-')
        && bytes
            .iter()
            .take(STORE_HASH)
            .all(|b| BASE32.as_bytes().contains(b))
}

/// Whether `piece` reads as a long file or directory name rather than a
/// secret: several words joined by `-` or `_`, none of them long, each made
/// of letters only, except that the last may also hold digits (`-2`, `-v3`).
/// A random base64url token seldom has two separators, short pieces and no
/// digit in all but its last piece, so a token passes only by a rare chance.
fn is_name(piece: &str) -> bool {
    let words: Vec<&str> = piece.split(['-', '_']).collect();
    let Some((last, rest)) = words.split_last() else {
        return false;
    };
    words.len() >= NAME_WORDS
        && words.iter().all(|word| word.len() <= NAME_WORD)
        && rest
            .iter()
            .all(|word| word.chars().all(|c| c.is_ascii_alphabetic()))
        && last.chars().all(|c| c.is_ascii_alphanumeric())
}

/// Three dotted base64url parts that start like a JWT header, or are each
/// long enough that they can't be a host name or a version.
fn is_jwt(token: &str) -> bool {
    let parts: Vec<&str> = token.split('.').collect();
    let [header, payload, signature] = parts.as_slice() else {
        return false;
    };
    if [header, payload, signature].iter().any(|p| p.is_empty()) {
        return false;
    }
    if token.contains('+') {
        return false;
    }
    header.starts_with("eyJ") || parts.iter().all(|p| p.len() >= JWT_PART)
}

/// A long run that is all hex, or mixes letters with digits, or mixes
/// upper and lower case without hyphens. A UUID isn't one.
fn looks_like_secret(piece: &str) -> bool {
    if piece.len() < LONG_RUN || is_uuid(piece) {
        return false;
    }
    let has_digit = piece.chars().any(|c| c.is_ascii_digit());
    let has_letter = piece.chars().any(|c| c.is_ascii_alphabetic());
    let all_hex = piece.chars().all(|c| c.is_ascii_hexdigit());
    let mixed_case = piece.chars().any(|c| c.is_ascii_uppercase())
        && piece.chars().any(|c| c.is_ascii_lowercase())
        && !piece.contains(['-', '_']);
    all_hex || (has_digit && has_letter) || mixed_case
}

/// Whether `text` is a UUID, 36 characters of hex in groups of 8-4-4-4-12.
fn is_uuid(text: &str) -> bool {
    let groups: Vec<&str> = text.split('-').collect();
    let lengths: Vec<usize> = groups.iter().map(|g| g.len()).collect();
    lengths == [8, 4, 4, 4, 12]
        && groups
            .iter()
            .all(|g| g.chars().all(|c| c.is_ascii_hexdigit()))
}

#[cfg(test)]
mod tests {
    use super::redact;

    #[test]
    fn an_anthropic_api_key_is_masked() {
        // A made-up key, put together here so no scanner takes it for one.
        let text = format!("key {}-ant-api03-AbCdEfGh1234567890_xyz-QRSTUV here", "sk");
        assert_eq!(redact(&text), "key [redacted] here");
    }

    #[test]
    fn a_short_sk_word_is_not_a_key() {
        assert_eq!(redact("sk-learn and task-force"), "sk-learn and task-force");
    }

    #[test]
    fn a_key_in_the_middle_of_a_word_is_left_to_the_other_rules() {
        assert_eq!(redact("desk-lamp-holder"), "desk-lamp-holder");
    }

    #[test]
    fn the_token_after_bearer_is_masked_whatever_its_shape() {
        assert_eq!(
            redact("Authorization: Bearer abc.def-ghi, next"),
            "Authorization: Bearer [redacted], next"
        );
        assert_eq!(redact("bearer xyz"), "bearer [redacted]");
        assert_eq!(redact("Bearer "), "Bearer ");
    }

    #[test]
    fn a_jwt_is_masked() {
        let jwt = "eyJhbGciOiJIUzI1NiJ9.eyJzdWIiOiIxMjM0NTY3ODkwIn0.dBjftJeZ4CVPmB92K27uhbUJU1p1r_wW1gFWFOEjXk";
        assert_eq!(redact(&format!("token={jwt}")), "token=[redacted]");
    }

    #[test]
    fn three_long_dotted_parts_are_masked_even_without_a_jwt_header() {
        assert_eq!(
            redact("abcdefghijklmnop.qrstuvwxyzabcdef.ghijklmnopqrstuv"),
            "[redacted]"
        );
    }

    #[test]
    fn versions_and_host_names_are_not_jwts() {
        for text in ["2.1.0", "0.1.0-rc.1", "www.example.com", "api.github.com"] {
            assert_eq!(redact(text), text);
        }
    }

    #[test]
    fn a_long_hex_run_is_masked() {
        let hex = "9f86d081884c7d659a2feaa0c55ad015a3bf4f1b2b0b822cd15d6c15b0f00a08";
        assert_eq!(redact(&format!("sha {hex}.")), "sha [redacted].");
    }

    #[test]
    fn a_long_base64_run_is_masked() {
        assert_eq!(
            redact("secret: dGhpcyBpcyBhIHNlY3JldCB0b2tlbiB2YWx1ZQ+/=="),
            "secret: [redacted]/=="
        );
        assert_eq!(redact("abcdefghij0123456789ABCDEFGHIJ_-abcd"), "[redacted]");
    }

    #[test]
    fn a_run_just_below_the_limit_stays() {
        let run = "a1b2c3d4e5f6a7b8c9d0e1f2a3b4c5d";
        assert_eq!(run.len(), 31);
        assert_eq!(redact(run), run);
    }

    #[test]
    fn a_url_password_is_masked_and_the_rest_of_the_url_kept() {
        assert_eq!(
            redact("clone https://user:hunter2@example.com/repo.git now"),
            "clone https://user:[redacted]@example.com/repo.git now"
        );
        assert_eq!(
            redact("postgres://admin:s3cr3t@db:5432/app?x=1"),
            "postgres://admin:[redacted]@db:5432/app?x=1"
        );
    }

    #[test]
    fn a_url_without_a_password_stays() {
        for text in [
            "https://github.com/ensemblr-hq/ensemblr",
            "https://user@example.com/x",
            "ssh://git@github.com/ensemblr-hq/ensemblr.git",
            "https://example.com:8080/a@b:c",
        ] {
            assert_eq!(redact(text), text);
        }
    }

    #[test]
    fn paths_and_path_lists_stay_even_when_long() {
        for text in [
            "/home/psoldunov/Ensemblr/workspaces/concierge/andriessen/target",
            "/home/u/.local/bin:/usr/local/bin:/usr/bin:/bin",
            "/nix/store/cjf6zjg303f5wjwc9gy21a2wscs5mg2w-hm_rules/web/defaults.md",
            "/run/user/1000/concierge/daemon.sock",
            "/home/u/.local/share/concierge/a-very-long-directory-name-with-many-words-1",
        ] {
            assert_eq!(redact(text), text);
        }
    }

    #[test]
    fn a_token_in_a_url_path_is_masked() {
        // A made-up token, the shape of a Slack webhook's last segment.
        let token = "a1B2c3D4e5F6g7H8i9J0k1L2m3N4o5P6q7R8s9T0";
        assert_eq!(
            redact(&format!("https://hooks.slack.com/services/T0/B0/{token}")),
            "https://hooks.slack.com/services/T0/B0/[redacted]"
        );
        assert_eq!(redact(&format!("xyz/{token} done")), "xyz/[redacted] done");
        assert_eq!(
            redact("see /data/9f86d081884c7d659a2feaa0c55ad015a3bf4f1b2b0b822cd15d6c15b0f00a08/x"),
            "see /data/[redacted]/x"
        );
    }

    #[test]
    fn a_token_with_short_pieces_in_a_url_path_is_masked() {
        // Two separators and no piece over 12 characters, but digits in the
        // pieces: not a name.
        let token = "aB3dE5gH9jK-mN2pQ4rS6tU-vW8xY0zA1bC";
        assert_eq!(
            redact(&format!("https://example.com/hook/{token}")),
            "https://example.com/hook/[redacted]"
        );
        assert_eq!(redact(&format!("/x/{token}/y")), "/x/[redacted]/y");
    }

    #[test]
    fn a_long_name_of_words_stays_and_one_without_separators_is_masked() {
        let words = "/home/u/projects/quarterly-sales-report-final-draft-v2";
        assert_eq!(redact(words), words);
        // 33 characters, no separators: taken for a token, an accepted
        // trade-off.
        assert_eq!(
            redact("/home/u/Abcdefghijklmnopqrstuvwxyz0123456"),
            "/home/u/[redacted]"
        );
    }

    #[test]
    fn a_nix_store_path_stays_whole() {
        for text in [
            "/nix/store/cjf6zjg303f5wjwc9gy21a2wscs5mg2w-hm_rules",
            "/nix/store/cjf6zjg303f5wjwc9gy21a2wscs5mg2w-claude-code-2.1.292/bin/claude",
            "PATH=/home/u/bin:/nix/store/cjf6zjg303f5wjwc9gy21a2wscs5mg2w-git-2.5.0/bin",
        ] {
            assert_eq!(redact(text), text);
        }
    }

    #[test]
    fn a_uuid_stays() {
        let uuid = "0190f0e2-6c1e-7b1a-9f00-000000000001";
        assert_eq!(uuid.len(), 36);
        assert_eq!(
            redact(&format!("task {uuid} done")),
            format!("task {uuid} done")
        );
    }

    #[test]
    fn ordinary_lines_stay() {
        for text in [
            "Version: 0.1.0",
            "Signed in: yes",
            "journalctl --user -t concierge-daemon",
            "/home/u/.claude/local/claude (2.1.0)",
            "Sandboxed, Folder access, Home access, Full access",
        ] {
            assert_eq!(redact(text), text);
        }
    }

    #[test]
    fn redacting_twice_changes_nothing_more() {
        let key = ["sk", "ant-api03-AbCdEfGh1234567890"].join("-");
        let once = redact(&format!("Bearer abc {key} https://u:p@h/"));
        assert_eq!(redact(&once), once);
    }

    #[test]
    fn multibyte_text_survives() {
        assert_eq!(redact("Größe: 1,4 MB – fertig"), "Größe: 1,4 MB – fertig");
    }
}
