//! The `${…}` forms bash evaluates as arithmetic: an assignment, a
//! subscript, an offset and an indirection. There a value like `a[$(cmd)]`
//! runs `cmd`, so `${x:=a[$\(cmd\)]}` followed by `${HOME:x:1}` runs it with
//! no `$(` in sight, and so does `${!_}` after a command whose last word is
//! `a[$(cmd)]` (Strict refuses all four). The transformations (`${x@P}`)
//! live here too: they run what the value holds, nested or not.

use super::Violation;

pub(super) const EVALUATES: Violation = Violation {
    message: "A `${…}` that assigns (`${x:=…}`), reads a subscript (`${x[…]}`) or an offset \
              (`${x:1}`), or names a variable indirectly (`${!x}`), evaluates a value as \
              arithmetic, which can run commands.",
};

/// Whether the body `inner` of a `${…}`, or a `${…}` nested in it,
/// assigns, reads a subscript or an offset, or names a variable indirectly.
pub(super) fn evaluates(inner: &[u8]) -> bool {
    let nested = inner
        .windows(2)
        .enumerate()
        .filter(|(_, pair)| *pair == b"${")
        .map(|(at, _)| inner.get(at + 2..).unwrap_or_default());
    std::iter::once(inner).chain(nested).any(evaluating_head)
}

/// Whether the body `inner` of a `${…}`, or a `${…}` nested in it, ends in
/// a transformation (`@` and a letter, as `${x@P}`), which can run what the
/// value holds: `${y:-${_@P}}` prompt-expands `$_`.
pub(super) fn transforms(inner: &[u8]) -> bool {
    inner.windows(2).enumerate().any(|(at, pair)| {
        matches!(pair, [b'@', operator] if operator.is_ascii_alphabetic())
            && matches!(inner.get(at + 2), None | Some(b'}'))
    })
}

/// Whether `body`, past the `${`, is an indirection (`!` and a name: bash
/// resolves the value as a name, subscript included), or starts with a name
/// that an assignment (`=`, `:=`), a subscript (`[`) or an offset (`:` but
/// `:-`, `:+`, `:?`) follows. `${!}` alone is the last job's pid.
fn evaluating_head(body: &[u8]) -> bool {
    if body.len() > 1 && body.starts_with(b"!") {
        return true;
    }
    let body = body.strip_prefix(b"#").unwrap_or(body);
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
    use super::{evaluates, transforms};

    #[test]
    fn a_transformation_outer_or_nested_transforms() {
        for body in ["x@P", "y:-${_@P}", "y:+\"${_@Q}\"", "y/a/${_@E}"] {
            assert!(transforms(body.as_bytes()), "{body}");
        }
        for body in ["x", "x:-user@host", "@", "x:-a@", "y:-${x}@"] {
            assert!(!transforms(body.as_bytes()), "{body}");
        }
    }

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
            "!x",
            "!_",
            "y:-${!_}",
            "y:-${x:=a}",
            "y:-${HOME:x}",
        ] {
            assert!(evaluates(body.as_bytes()), "{body}");
        }
    }

    #[test]
    fn defaults_lengths_and_patterns_dont() {
        for body in [
            "HOME", "x:-a", "x:+a", "x:?a", "x-a", "#x", "#", "x%.rs", "x//a/b", "x:-$y", "!", "1",
            "@",
        ] {
            assert!(!evaluates(body.as_bytes()), "{body}");
        }
    }
}
