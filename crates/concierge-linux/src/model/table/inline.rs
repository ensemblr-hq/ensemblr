//! A table cell's source as the text a cell draws. A cell holds inline
//! Markdown only, but drawn as a document of its own, a leading marker would
//! start a block: `-` an empty list, `# of users` a heading, `> 5 ms` a
//! quote. So a marker at the start of a line is escaped, which keeps it text.

/// The longest number a list item starts with, in `CommonMark`.
const LIST_NUMBER_DIGITS: usize = 9;

/// How many of one marker make a fence or a thematic break.
const REPEAT: usize = 3;

/// `source`, a cell's Markdown as the table has it, drawn as inline text:
/// the pipe escape `\|` is the table's, not the cell's, so it goes, and a
/// marker that would start a block at the start of a line is escaped.
pub(super) fn inline(source: &str) -> String {
    source
        .replace("\\|", "|")
        .split('\n')
        .map(line)
        .collect::<Vec<_>>()
        .join("\n")
}

/// `line` with the marker that would start a block in it escaped.
fn line(line: &str) -> String {
    let rest = line.trim_start_matches([' ', '\t']);
    let indent = line.len() - rest.len();
    let Some(at) = marker(rest) else {
        return line.to_owned();
    };
    let Some(((indent, _), (before, after))) =
        line.split_at_checked(indent).zip(rest.split_at_checked(at))
    else {
        return line.to_owned();
    };
    format!("{indent}{before}\\{after}")
}

/// Where in `rest`, a line without its indent, to escape what would start a
/// block, or `None` when it starts none.
fn marker(rest: &str) -> Option<usize> {
    let first = rest.chars().next()?;
    match first {
        '#' | '>' => Some(0),
        '-' | '+' | '*' => (breaks(rest) || list_item(rest)).then_some(0),
        '_' => breaks(rest).then_some(0),
        '`' | '~' => fenced(rest, first).then_some(0),
        '<' => html(rest).then_some(0),
        '[' => definition(rest).then_some(0),
        '0'..='9' => numbered(rest),
        _ => None,
    }
}

/// Whether `rest` starts a bullet: its marker, and then a space or nothing.
fn list_item(rest: &str) -> bool {
    rest.chars().nth(1).is_none_or(char::is_whitespace)
}

/// Whether `rest` is a thematic break: three or more of `-`, `*` or `_`,
/// with spaces between them and nothing else.
fn breaks(rest: &str) -> bool {
    let mut marks = rest.chars().filter(|mark| !mark.is_whitespace());
    let Some(first) = marks.next().filter(|mark| matches!(mark, '-' | '*' | '_')) else {
        return false;
    };
    let mut count = 1;
    for mark in marks {
        if mark != first {
            return false;
        }
        count += 1;
    }
    count >= REPEAT
}

/// Whether `rest` opens a code fence of `mark`s. A backtick fence's line has
/// no backtick after it: with one, it is a code span.
fn fenced(rest: &str, mark: char) -> bool {
    let after = rest.trim_start_matches(mark);
    let run = rest.chars().count() - after.chars().count();
    run >= REPEAT && (mark == '~' || !after.contains('`'))
}

/// Whether `rest` starts an HTML block rather than an autolink: a tag, a
/// closing tag, a comment or a declaration.
fn html(rest: &str) -> bool {
    let Some(after) = rest.strip_prefix('<') else {
        return false;
    };
    let tag = after
        .chars()
        .next()
        .is_some_and(|next| next.is_ascii_alphabetic() || matches!(next, '/' | '!' | '?'));
    let autolink = after.split_once('>').is_some_and(|(inside, _)| {
        !inside.contains(char::is_whitespace) && inside.contains([':', '@'])
    });
    tag && !autolink
}

/// Whether `rest` starts a link or footnote definition, `[label]: …`, which
/// draws nothing.
fn definition(rest: &str) -> bool {
    rest.split_once("]:")
        .is_some_and(|(label, _)| label.starts_with('['))
}

/// Where the delimiter of a numbered list item is in `rest`, when it starts
/// one: digits, `.` or `)`, and then a space or nothing.
fn numbered(rest: &str) -> Option<usize> {
    let after = rest.trim_start_matches(|digit: char| digit.is_ascii_digit());
    let digits = rest.len() - after.len();
    let mut tail = after.chars();
    tail.next()
        .filter(|delimiter| matches!(delimiter, '.' | ')'))?;
    let spaced = tail.next().is_none_or(char::is_whitespace);
    ((1..=LIST_NUMBER_DIGITS).contains(&digits) && spaced).then_some(digits)
}
