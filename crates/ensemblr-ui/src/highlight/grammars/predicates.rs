//! Neovim's `#lua-match?` as tree-sitter's `#match?`. Queries written for
//! Neovim use it, and tree-sitter skips a predicate it doesn't know, so the
//! pattern would match every node of its shape: every argument of a `CMake`
//! command as a constant, every `//` comment in Zig as a doc comment.

/// The predicate Neovim runs and tree-sitter doesn't.
pub(super) const LUA_MATCH: &str = "#lua-match?";

/// `query` with each `#lua-match?` a `#match?` on the same pattern, as a
/// regular expression.
pub(super) fn runnable(query: &str) -> String {
    let mut parts = query.split(LUA_MATCH);
    let mut out = parts.next().unwrap_or_default().to_owned();
    for part in parts {
        out.push_str("#match?");
        // The pattern is the predicate's first string: `@capture "…"`.
        match part.split_once('"').and_then(|(capture, rest)| {
            rest.split_once('"')
                .map(|(pattern, tail)| (capture, pattern, tail))
        }) {
            Some((capture, pattern, tail)) => {
                out.push_str(capture);
                out.push('"');
                out.push_str(&regex_of(pattern));
                out.push('"');
                out.push_str(tail);
            }
            None => out.push_str(part),
        }
    }
    out
}

/// A Lua pattern as a regular expression, its `%` classes spelled out.
/// shortcut: Lua's lazy `-` and `%b`/`%f` aren't translated; no query we
/// register uses them, and the test flags a pattern that stops compiling.
fn regex_of(lua: &str) -> String {
    let mut regex = String::with_capacity(lua.len());
    let mut in_set = false;
    let mut chars = lua.chars();
    while let Some(c) = chars.next() {
        match c {
            '[' => in_set = true,
            ']' => in_set = false,
            '%' => {
                let Some(class) = chars.next() else {
                    break;
                };
                let set = match class {
                    'u' => "A-Z",
                    'l' => "a-z",
                    'a' => "A-Za-z",
                    'w' => "A-Za-z0-9",
                    'd' => "0-9",
                    's' => r"\\s",
                    other => {
                        // `%.`, `%-` and the rest: the character itself.
                        regex.push_str(r"\\");
                        regex.push(other);
                        continue;
                    }
                };
                if in_set {
                    regex.push_str(set);
                } else {
                    regex.push('[');
                    regex.push_str(set);
                    regex.push(']');
                }
                continue;
            }
            _ => {}
        }
        regex.push(c);
    }
    regex
}

#[cfg(test)]
mod tests {
    use super::runnable;

    #[test]
    fn a_lua_match_becomes_a_match_with_its_classes_spelled_out() {
        assert_eq!(
            runnable(r#"((x) @constant (#lua-match? @constant "^[%u@][%u%d_]+$"))"#),
            r#"((x) @constant (#match? @constant "^[A-Z@][A-Z0-9_]+$"))"#
        );
        assert_eq!(
            runnable(r#"(#lua-match? @c "^%u%.") (#lua-match? @d "[-][%s]*@")"#),
            r#"(#match? @c "^[A-Z]\\.") (#match? @d "[-][\\s]*@")"#
        );
    }

    #[test]
    fn a_query_without_one_is_left_as_it_is() {
        let query = r#"((x) @c (#match? @c "^a"))"#;
        assert_eq!(runnable(query), query);
    }
}
