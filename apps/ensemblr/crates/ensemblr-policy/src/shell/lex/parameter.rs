//! The `${…}` forms bash evaluates as arithmetic: an assignment, a
//! subscript and an offset. There a value like `a[$(cmd)]` runs `cmd`, so
//! `${x:=a[$\(cmd\)]}` followed by `${HOME:x:1}` runs it with no `$(` in
//! sight (Strict refuses all three).

use super::Violation;

pub(super) const EVALUATES: Violation = Violation {
    message: "A `${…}` that assigns (`${x:=…}`), or reads a subscript (`${x[…]}`) or an offset \
              (`${x:1}`), evaluates a value as arithmetic, which can run commands.",
};

/// Whether the body `inner` of a `${…}`, or a `${…}` nested in it,
/// assigns or reads a subscript or an offset.
pub(super) fn evaluates(inner: &[u8]) -> bool {
    let nested = inner
        .windows(2)
        .enumerate()
        .filter(|(_, pair)| *pair == b"${")
        .map(|(at, _)| inner.get(at + 2..).unwrap_or_default());
    std::iter::once(inner).chain(nested).any(evaluating_head)
}

/// Whether `body`, past the `${`, starts with a name that an assignment
/// (`=`, `:=`), a subscript (`[`) or an offset (`:` but `:-`, `:+`, `:?`)
/// follows.
fn evaluating_head(body: &[u8]) -> bool {
    let body = body
        .strip_prefix(b"#")
        .or_else(|| body.strip_prefix(b"!"))
        .unwrap_or(body);
    let name = match body.first() {
        Some(&byte) if byte == b'_' || byte.is_ascii_alphabetic() => body
            .iter()
            .take_while(|&&byte| byte == b'_' || byte.is_ascii_alphanumeric())
            .count(),
        Some(byte) if byte.is_ascii_digit() => {
            body.iter().take_while(|byte| byte.is_ascii_digit()).count()
        }
        Some(byte) if b"@*#?$!-".contains(byte) => 1,
        _ => 0,
    };
    match body.get(name..).unwrap_or_default() {
        [b'[' | b'=', ..] | [b':'] => true,
        [b':', next, ..] => !matches!(next, b'-' | b'+' | b'?'),
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::evaluates;

    #[test]
    fn an_assignment_a_subscript_or_an_offset_evaluates() {
        for body in [
            "x:=a",
            "x=a",
            "HOME:x:1",
            "HOME:1",
            "x[i]",
            "#x[0]",
            "!x[@]",
            "y:-${x:=a}",
            "y:-${HOME:x}",
        ] {
            assert!(evaluates(body.as_bytes()), "{body}");
        }
    }

    #[test]
    fn defaults_lengths_and_patterns_dont() {
        for body in [
            "HOME", "x:-a", "x:+a", "x:?a", "x-a", "#x", "#", "x%.rs", "x//a/b", "x:-$y", "!x",
            "1", "@",
        ] {
            assert!(!evaluates(body.as_bytes()), "{body}");
        }
    }
}
