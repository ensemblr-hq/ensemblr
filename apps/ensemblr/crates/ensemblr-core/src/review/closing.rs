//! The closing lines of a pull request's description (ADR 0300): which lines
//! count, the references they hold, and what a merge says became of each
//! issue they name. Pure: the daemon finds the issues and closes them.

use std::collections::HashSet;

use markdown::mdast::Node;
use serde::{Deserialize, Serialize};

use crate::forge::{parse_change_url, parse_issue_url};

/// The words that make a line close an issue: GitHub's own.
const KEYWORDS: [&str; 9] = [
    "close", "closes", "closed", "fix", "fixes", "fixed", "resolve", "resolves", "resolved",
];

/// The most references a merge looks up; the others stay open.
pub const MAX_CLOSING: usize = 25;

/// The most issues named in a list; the others are only counted, so a hostile
/// description can't fill the log.
pub const MAX_NAMED: usize = 100;

/// The most bytes of a description that are read: GitHub's own limit for one.
const MAX_READ: usize = 65_536;

/// The most quotes and list markers a line may start with. The Markdown
/// parser's time grows with the square of the nesting, and an outside
/// contributor writes the description.
const MAX_NESTING: usize = 32;

/// The most `*`, `_` and `~` that are read. The parser nests one level for two
/// of them at most, and a tree some 16,000 deep overflows a thread's stack.
const MAX_EMPHASIS: usize = 10_000;

/// A tracker issue a closing line points at.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum Reference {
    /// An issue key such as `ENG-12`, in upper case.
    Key(String),
    /// An issue's page, without its query and fragment.
    Page(String),
}

/// Returns the references on the closing lines of `description`, in order,
/// each once and with no limit applied.
///
/// Nothing is read past the first 64 KiB, or from a line on that is nested more
/// than 32 deep or brings the emphasis marks past 10,000. A line ends where it
/// ends in the source: a character reference for a line ending is left as
/// written.
#[must_use]
pub fn references(description: &str) -> Vec<Reference> {
    let options = markdown::ParseOptions::gfm();
    let text = readable(description)
        .replace("&#", "&amp;#")
        .replace("&NewLine;", "&amp;NewLine;");
    let Ok(tree) = markdown::to_mdast(&text, &options) else {
        return Vec::new();
    };
    let mut seen = HashSet::new();
    paragraphs(&tree)
        .into_iter()
        .flat_map(lines)
        .filter_map(|line| closing_line(&line))
        .flatten()
        .filter(|reference| seen.insert(reference.clone()))
        .collect()
}

/// Returns the start of `description` that is safe to parse, whole lines only.
fn readable(description: &str) -> &str {
    let (mut end, mut marks) = (0, 0);
    for line in description.split_inclusive(['\n', '\r']) {
        marks += line.matches(['*', '_', '~']).count();
        if end + line.len() > MAX_READ || nesting(line) > MAX_NESTING || marks > MAX_EMPHASIS {
            break;
        }
        end += line.len();
    }
    description.get(..end).unwrap_or_default()
}

/// Returns how many quote and list markers `line` starts with.
fn nesting(line: &str) -> usize {
    let mut rest = line.trim_start();
    let mut depth = 0;
    loop {
        let after_number = rest.trim_start_matches(|c: char| c.is_ascii_digit());
        let after = if let Some(after) = rest.strip_prefix('>') {
            after
        } else {
            let marker = if after_number.len() < rest.len() {
                after_number.strip_prefix(['.', ')'])
            } else {
                rest.strip_prefix(['-', '*', '+'])
            };
            match marker.filter(|after| after.starts_with(char::is_whitespace)) {
                Some(after) => after,
                None => return depth,
            }
        };
        depth += 1;
        rest = after.trim_start();
    }
}

/// Returns the paragraphs of `root` whose lines may close an issue, in order:
/// those at the top and in list items. Quotes, tables, headings, code and HTML
/// blocks are never entered. It keeps its own stack, so that a description
/// nested thousands deep can't overflow the thread's.
fn paragraphs(root: &Node) -> Vec<&Node> {
    let mut pending: Vec<&Node> = vec![root];
    let mut found = Vec::new();
    while let Some(node) = pending.pop() {
        match node {
            Node::Paragraph(_) => found.push(node),
            Node::Root(_) | Node::List(_) | Node::ListItem(_) => {
                pending.extend(node.children().into_iter().flatten().rev());
            }
            _ => {}
        }
    }
    found
}

/// One word, mark or link of a line.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Token<'a> {
    /// Text between spaces and marks.
    Word(&'a str),
    /// `,`
    Comma,
    /// `&`
    Ampersand,
    /// `:`
    Colon,
    /// A link's address; its text doesn't count.
    Link(&'a str),
}

/// The tokens of one line, or `None` once it holds anything else, such as a
/// code span.
type Line<'a> = Option<Vec<Token<'a>>>;

/// Returns the lines of `paragraph`, split at its line endings and breaks. An
/// HTML comment is skipped; anything that is neither text, a link nor a
/// comment spoils the line it is on.
fn lines(paragraph: &Node) -> Vec<Line<'_>> {
    let mut lines = Vec::new();
    let mut current = Some(Vec::new());
    for node in paragraph.children().into_iter().flatten() {
        match node {
            Node::Text(text) => {
                for (index, part) in text.value.split(['\n', '\r']).enumerate() {
                    if index > 0 {
                        lines.push(current.replace(Vec::new()));
                    }
                    if let Some(tokens) = current.as_mut() {
                        tokenize(part, tokens);
                    }
                }
            }
            Node::Break(_) => lines.push(current.replace(Vec::new())),
            Node::Link(link) => {
                if let Some(tokens) = current.as_mut() {
                    tokens.push(Token::Link(&link.url));
                }
            }
            Node::Html(html) if is_comment(&html.value) => {}
            _ => current = None,
        }
    }
    lines.push(current);
    lines
}

/// Returns whether inline HTML is a comment, which a reader doesn't see.
fn is_comment(html: &str) -> bool {
    html.starts_with("<!--") && html.ends_with("-->")
}

/// Appends the words and marks of `text` to `tokens`.
fn tokenize<'a>(text: &'a str, tokens: &mut Vec<Token<'a>>) {
    for chunk in text.split_whitespace() {
        for piece in chunk.split_inclusive([',', '&', ':']) {
            let word = piece.trim_end_matches([',', '&', ':']);
            if !word.is_empty() {
                tokens.push(Token::Word(word));
            }
            match piece.strip_prefix(word) {
                Some(",") => tokens.push(Token::Comma),
                Some("&") => tokens.push(Token::Ampersand),
                Some(":") => tokens.push(Token::Colon),
                _ => {}
            }
        }
    }
}

/// Returns the references of `line` when it holds only closing keywords and
/// references, else `None`. The forge's own references are read and dropped:
/// it closes those itself.
fn closing_line(line: &Line<'_>) -> Option<Vec<Reference>> {
    let mut tokens = line.as_deref()?;
    if let Some((Token::Word(last), before)) = tokens.split_last()
        && *last == "."
    {
        tokens = before;
    }
    let mut rest = keyword(tokens)?;
    let mut found = Vec::new();
    loop {
        let (token, after) = rest.split_first()?;
        match reference(*token, after.is_empty())? {
            Named::Issue(issue) => found.push(issue),
            Named::Forge => {}
        }
        if after.is_empty() {
            return Some(found);
        }
        let next = separator(after)?;
        rest = keyword(next).unwrap_or(next);
    }
}

/// Returns what follows the keyword, and its colon, at the start of `tokens`.
fn keyword<'t, 'a>(tokens: &'t [Token<'a>]) -> Option<&'t [Token<'a>]> {
    let (Token::Word(word), rest) = tokens.split_first()? else {
        return None;
    };
    if !KEYWORDS
        .iter()
        .any(|known| word.eq_ignore_ascii_case(known))
    {
        return None;
    }
    Some(rest.strip_prefix(&[Token::Colon]).unwrap_or(rest))
}

/// Returns what follows the separator at the start of `tokens`: `,`, `and`,
/// `, and` or `&`.
fn separator<'t, 'a>(tokens: &'t [Token<'a>]) -> Option<&'t [Token<'a>]> {
    let and = |tokens: &'t [Token<'a>]| match tokens.split_first() {
        Some((Token::Word(word), rest)) if word.eq_ignore_ascii_case("and") => Some(rest),
        _ => None,
    };
    match tokens.split_first()? {
        (Token::Comma, rest) => Some(and(rest).unwrap_or(rest)),
        (Token::Ampersand, rest) => Some(rest),
        _ => and(tokens),
    }
}

/// What a word or a link of a closing line names.
enum Named {
    /// A tracker issue.
    Issue(Reference),
    /// The forge's own reference, which it closes itself.
    Forge,
}

/// Returns what `token` names, `None` for anything that is no reference. The
/// last token of a line may end with one full stop.
fn reference(token: Token<'_>, last: bool) -> Option<Named> {
    match token {
        Token::Link(url) => page(url),
        Token::Word(word) => {
            let word = if last {
                word.strip_suffix('.').unwrap_or(word)
            } else {
                word
            };
            if is_forge(word) {
                Some(Named::Forge)
            } else {
                key(word).map(Named::Issue)
            }
        }
        Token::Comma | Token::Ampersand | Token::Colon => None,
    }
}

/// Returns what the link to `url` names.
fn page(url: &str) -> Option<Named> {
    if !(url.starts_with("https://") || url.starts_with("http://")) {
        return None;
    }
    if parse_issue_url(url).is_some() || parse_change_url(url).is_some() {
        return Some(Named::Forge);
    }
    let page = url.split(['?', '#']).next().unwrap_or(url);
    Some(Named::Issue(Reference::Page(page.to_owned())))
}

/// Returns whether `word` is `#12`, `!12` or `owner/repository#12`.
fn is_forge(word: &str) -> bool {
    let number = |digits: &str| !digits.is_empty() && digits.bytes().all(|b| b.is_ascii_digit());
    if let Some(digits) = word.strip_prefix('!') {
        return number(digits);
    }
    word.split_once('#')
        .is_some_and(|(path, digits)| number(digits) && (path.is_empty() || path.contains('/')))
}

/// Returns `word` as an issue key, such as `ENG-12` or `WEB_2-7`.
fn key(word: &str) -> Option<Reference> {
    let (prefix, number) = word.rsplit_once('-')?;
    let shaped = !number.is_empty()
        && number.bytes().all(|b| b.is_ascii_digit())
        && prefix.starts_with(|c: char| c.is_ascii_alphanumeric())
        && prefix
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
        && prefix.chars().any(|c| c.is_ascii_alphabetic());
    shaped.then(|| Reference::Key(word.to_ascii_uppercase()))
}

/// What a merge did, or would do, about one issue.
///
/// A later value would cost a build without it the whole close-out record.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ClosingFate {
    /// Will be completed, in a preview; was completed, in a record.
    Completes,
    /// It was done or canceled already, and is left alone.
    AlreadyDone,
    /// Neither in the repository's Issue links nor below the linked issue.
    OutOfScope,
    /// Past [`MAX_CLOSING`].
    OverLimit,
    /// More than one connected account or issue answers to it.
    Ambiguous,
    /// No connected account knows it.
    NotFound,
    /// It couldn't be read or completed; [`ClosingIssue::reason`] says why.
    Failed,
}

/// Why an issue couldn't be read or completed. A build that meets a later
/// value reads it as [`ClosingReason::Unknown`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ClosingReason {
    /// No account, or more than one, is connected for its organization.
    NotConnected,
    /// The account has to sign in again.
    SignInAgain,
    /// The tracker refused access.
    Refused,
    /// The tracker is limiting requests.
    RateLimited,
    /// The tracker couldn't be reached, or didn't answer as it should.
    Unreachable,
    /// The tracker didn't take the change.
    Rejected,
    /// Its team or project has no completed state to move it to; nothing was
    /// sent.
    NoDoneState,
    /// The time a merge gives its issues ran out.
    TimedOut,
    /// Anything else; the daemon's log says what.
    #[serde(other)]
    Unknown,
}

/// One issue a closing line names.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ClosingIssue {
    /// Its key, or the page nothing was found for.
    pub name: String,
    /// Its page, when it was found.
    pub url: Option<String>,
    /// What becomes of it.
    pub fate: ClosingFate,
    /// Why it failed; `None` for any other fate, and in a record written
    /// before reasons were kept.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reason: Option<ClosingReason>,
}

/// The issues a description's closing lines name besides the linked one.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ClosingIssues {
    /// The first [`MAX_NAMED`], in the description's order.
    pub issues: Vec<ClosingIssue>,
    /// How many more there are; all of them stay open.
    pub unnamed: u32,
}

impl ClosingIssues {
    /// Returns whether no further issue is named.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.issues.is_empty() && self.unnamed == 0
    }

    /// Returns the names of the issues with `fate`, in order.
    #[must_use]
    pub fn names(&self, fate: ClosingFate) -> Vec<&str> {
        self.issues
            .iter()
            .filter(|issue| issue.fate == fate)
            .map(|issue| issue.name.as_str())
            .collect()
    }

    /// Returns the names of the failed issues under each reason, in the order
    /// the reasons are first met.
    #[must_use]
    pub fn failures(&self) -> Vec<(Option<ClosingReason>, Vec<&str>)> {
        let mut found: Vec<(Option<ClosingReason>, Vec<&str>)> = Vec::new();
        for issue in &self.issues {
            if issue.fate != ClosingFate::Failed {
                continue;
            }
            match found.iter_mut().find(|(reason, _)| *reason == issue.reason) {
                Some((_, names)) => names.push(&issue.name),
                None => found.push((issue.reason, vec![&issue.name])),
            }
        }
        found
    }
}

#[cfg(test)]
mod tests;
