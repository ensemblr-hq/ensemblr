//! A shell command in a few plain words, for the plain preset's tool line:
//! "Ran git status", "Ran python3 summarize.py", or the Harness's own
//! description of the call, "Checked the working tree". Secrets in a
//! command never show: [`mask`] turns them to •••.

use ensemblr_base::capitalised;
use ensemblr_lang::TARGET_MARKER;

use crate::words::{tr, tr_with};

/// The quotes around a shell word.
const QUOTES: [char; 2] = ['\'', '"'];

/// The longest a line's words run before they are cut with an ellipsis.
const MOST: usize = 60;

/// What stands in for a secret.
const MASKED: &str = "•••";

/// How many words after the program a summary keeps: a subcommand and its
/// own, "npm run build".
const SUBCOMMANDS: usize = 2;

/// The longest a word can be and still read as a subcommand.
const WORD: usize = 24;

/// The length from which a word after "Bearer" or "Basic" reads as a token.
const PLAIN_WORD: usize = 16;

/// The shortest run of key-like characters taken for a secret.
const SECRET: usize = 32;

/// Flags whose value is a secret: `--token ghp_…`.
const SECRET_FLAGS: [&str; 8] = [
    "token",
    "password",
    "passwd",
    "secret",
    "api-key",
    "apikey",
    "auth-token",
    "access-token",
];

/// Words in a setting's name that make its value a secret:
/// `GITHUB_TOKEN=…`, `--api-key=…`.
const SECRET_NAMES: [&str; 8] = [
    "token",
    "secret",
    "password",
    "passwd",
    "apikey",
    "api_key",
    "api-key",
    "credential",
];

/// The verb and target of a shell call's line, `running` or done: the
/// description when the Harness gave one, else what the command ran,
/// else "Ran a command". With a target, the verb is the whole line with
/// [`TARGET_MARKER`] where the target goes, for `split_at_target`.
#[must_use]
pub fn line(command: &str, description: Option<&str>, running: bool) -> (String, Option<String>) {
    if let Some(described) = description.map(str::trim).filter(|said| !said.is_empty()) {
        return (cut(&tensed(&mask(described), running)), None);
    }
    match summary(command) {
        Some(summary) => (
            if running {
                tr_with(
                    "ui-timeline-shell-running",
                    &[("target", TARGET_MARKER.into())],
                )
            } else {
                tr_with("ui-timeline-shell-ran", &[("target", TARGET_MARKER.into())])
            },
            Some(summary),
        ),
        None => (
            if running {
                tr("ui-timeline-shell-running-a-command")
            } else {
                tr("ui-timeline-shell-ran-a-command")
            }
            .to_owned(),
            None,
        ),
    }
}

/// What `command` runs, in a few words: its program, a subcommand or two
/// and the name of the file it acts on, from the last command of a chain,
/// without settings or `sudo` before it; `None` when nothing usable is
/// left.
#[must_use]
pub fn summary(command: &str) -> Option<String> {
    let masked = mask(command);
    let last = last_command(&masked)?;
    let tokens = tokens(&last);
    let mut rest = tokens.iter().map(String::as_str);
    let mut words = Vec::new();
    let program = loop {
        let token = rest.next()?;
        if !is_prefix(token) {
            break token;
        }
    };
    let program = program.rsplit('/').next().unwrap_or(program);
    if !is_program(program) {
        return None;
    }
    words.push(program.to_owned());
    let rest: Vec<&str> = rest.collect();
    let subcommands = rest
        .iter()
        .take(SUBCOMMANDS)
        .take_while(|token| is_word(token))
        .count();
    words.extend(rest.iter().take(subcommands).map(|word| (*word).to_owned()));
    let target = rest
        .iter()
        .skip(subcommands)
        .find(|token| !token.starts_with('-') && is_path(token))
        .and_then(|path| path.trim_end_matches('/').rsplit('/').next())
        .filter(|name| !name.is_empty() && *name != "~");
    words.extend(target.map(str::to_owned));
    Some(cut(&words.join(" ")))
}

/// `command` with every secret in it masked: a token-like value of a flag
/// or a setting, what follows Bearer, and long runs of hex or base64. A
/// flag's or setting's value is hidden to the end of its shell argument,
/// which quotes or a backslash may run past one word. Returns the result.
#[must_use]
pub fn mask(command: &str) -> String {
    let mut masked = String::with_capacity(command.len());
    let mut before = "";
    let mut earlier = "";
    let mut in_secret: Option<Quoting> = None;
    let mut read = 0;
    for piece in command.split_inclusive(char::is_whitespace) {
        let start = read;
        read += piece.len();
        if let Some(mut quoting) = in_secret {
            if let Some(at) = quoting.end(piece) {
                let (last, after) = piece.split_at(at);
                masked.push_str(
                    last.get(last.trim_end_matches(QUOTES).len()..)
                        .unwrap_or_default(),
                );
                masked.push_str(after);
                in_secret = None;
                before = last;
            } else {
                in_secret = Some(quoting);
            }
            continue;
        }
        let word = piece.trim_end();
        if word.is_empty() {
            masked.push_str(piece);
            continue;
        }
        let space = piece.strip_prefix(word).unwrap_or_default();
        let after_lead = word.trim_start_matches(QUOTES);
        let lead = word.strip_suffix(after_lead).unwrap_or_default();
        let core = after_lead.trim_end_matches(QUOTES);
        let trail = after_lead.strip_prefix(core).unwrap_or_default();
        let (hidden, value_at) = if follows_secret_flag(earlier, before, core) {
            (MASKED.to_owned(), Some(0))
        } else if let Some((name, _)) = core
            .split_once('=')
            .filter(|(name, value)| is_secret_name(name) && !value.is_empty())
        {
            (
                format!("{name}={MASKED}"),
                Some(lead.len() + name.len() + 1),
            )
        } else if looks_secret(core) {
            (MASKED.to_owned(), None)
        } else {
            (core.to_owned(), None)
        };
        masked.push_str(lead);
        masked.push_str(&hidden);
        masked.push_str(trail);
        in_secret = value_at.and_then(|at| open_value(command.get(..start)?, piece, at));
        if in_secret.is_none() {
            masked.push_str(space);
        }
        (earlier, before) = (before, word);
    }
    masked
}

/// How the secret value at byte `at` of `piece` stands when it runs past the
/// piece; `head` is the command before the piece. A quote the piece opens
/// before the value holds the value too. Where an earlier word opened one, a
/// plain value there ends with its word. Returns that quoting, or `None` when
/// the value ends in the piece.
fn open_value(head: &str, piece: &str, at: usize) -> Option<Quoting> {
    let value = piece.get(at..)?;
    let mut quoting = Quoting::default();
    if !inside_quotes(head) {
        quoting.end(piece.get(..at)?);
    } else if !value.starts_with(QUOTES) && !escapes_its_blank(value) {
        return None;
    }
    quoting.end(value).is_none().then_some(quoting)
}

/// Whether `text`, a command from its start, ends inside a quote. Returns it.
fn inside_quotes(text: &str) -> bool {
    let mut quoting = Quoting::default();
    let mut rest = text;
    while let Some(at) = quoting.end(rest) {
        rest = rest
            .get(at..)
            .map(|blank| {
                let mut chars = blank.chars();
                chars.next();
                chars.as_str()
            })
            .unwrap_or_default();
    }
    quoting.quote.is_some()
}

/// Whether an unquoted `value` ends in a backslash that escapes the blank
/// after it, so its argument runs on, inside an outer quote too. Returns it.
fn escapes_its_blank(value: &str) -> bool {
    let word = value.trim_end();
    word.len() < value.len() && (word.len() - word.trim_end_matches('\\').len()) % 2 == 1
}

/// A shell argument's quoting as it is read: the quote it is inside, and
/// whether a backslash escapes the next character. In single quotes a
/// backslash is plain, as in a shell.
#[derive(Debug, Clone, Copy, Default)]
struct Quoting {
    quote: Option<char>,
    escape: bool,
}

impl Quoting {
    /// Reads `text` on from where the argument stands: where a blank outside
    /// quotes ends it, or `None` when it runs past `text`.
    fn end(&mut self, text: &str) -> Option<usize> {
        for (at, c) in text.char_indices() {
            if self.escape {
                self.escape = false;
                continue;
            }
            match (self.quote, c) {
                (Some(quote), _) if c == quote => self.quote = None,
                (Some('\''), _) => {}
                (_, '\\') => self.escape = true,
                (None, '\'' | '"') => self.quote = Some(c),
                (None, _) if c.is_whitespace() => return Some(at),
                _ => {}
            }
        }
        None
    }
}

/// The last command of `command`'s first line, the first of its pipe:
/// `cd x && git status | head` is `git status`.
fn last_command(command: &str) -> Option<String> {
    let joined = command.replace("\\\n", " ");
    let first_line = split_outside_quotes(&joined, &["\n"]).into_iter().next()?;
    let chain = split_outside_quotes(&first_line, &["&&", "||", ";"]);
    let last = chain
        .into_iter()
        .rev()
        .find(|part| !part.trim().is_empty())?;
    split_outside_quotes(&last, &["|"])
        .into_iter()
        .next()
        .filter(|part| !part.trim().is_empty())
}

/// `text` split at each of `separators` that isn't inside quotes.
fn split_outside_quotes(text: &str, separators: &[&str]) -> Vec<String> {
    let mut parts = vec![String::new()];
    let mut quote = None;
    let mut rest = text;
    loop {
        if quote.is_none()
            && let Some(after) = separators.iter().find_map(|sep| rest.strip_prefix(*sep))
        {
            parts.push(String::new());
            rest = after;
            continue;
        }
        let mut chars = rest.chars();
        let Some(c) = chars.next() else { break };
        match quote {
            Some(open) if c == open => quote = None,
            None if QUOTES.contains(&c) => quote = Some(c),
            _ => {}
        }
        if let Some(part) = parts.last_mut() {
            part.push(c);
        }
        rest = chars.as_str();
    }
    parts
}

/// `command`'s words, split at spaces outside quotes, the quotes dropped.
fn tokens(command: &str) -> Vec<String> {
    let mut tokens = Vec::new();
    let mut token = String::new();
    let mut quote = None;
    let mut quoted = false;
    for c in command.chars() {
        match quote {
            Some(open) if c == open => quote = None,
            None if c == '\'' || c == '"' => {
                quote = Some(c);
                quoted = true;
            }
            None if c.is_whitespace() => {
                if !token.is_empty() || quoted {
                    tokens.push(std::mem::take(&mut token));
                }
                quoted = false;
            }
            _ => token.push(c),
        }
    }
    if !token.is_empty() || quoted {
        tokens.push(token);
    }
    tokens
}

/// Whether `token` comes before the program and says nothing of it: a
/// setting, `env`, `sudo` and their flags.
fn is_prefix(token: &str) -> bool {
    token == "sudo" || token == "env" || token.starts_with('-') || is_setting(token)
}

/// Whether `token` is `NAME=value`.
fn is_setting(token: &str) -> bool {
    token.split_once('=').is_some_and(|(name, _)| {
        name.chars()
            .next()
            .is_some_and(|c| c.is_ascii_alphabetic() || c == '_')
            && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
    })
}

/// Whether `name` reads as a program's.
fn is_program(name: &str) -> bool {
    name.chars().next().is_some_and(char::is_alphanumeric)
        && name
            .chars()
            .all(|c| c.is_alphanumeric() || matches!(c, '-' | '_' | '.' | '+'))
}

/// Whether `token` reads as a subcommand: a short plain word.
fn is_word(token: &str) -> bool {
    token.len() <= WORD
        && token.chars().next().is_some_and(char::is_alphanumeric)
        && token
            .chars()
            .all(|c| c.is_alphanumeric() || matches!(c, '-' | '_' | ':'))
}

/// Whether `token` names a file or a folder: a path, or a name with an
/// extension. An address isn't one.
pub(crate) fn is_path(token: &str) -> bool {
    if token.contains("://") {
        return false;
    }
    let extension = token.rsplit_once('.').is_some_and(|(stem, extension)| {
        !stem.is_empty()
            && (1..=5).contains(&extension.len())
            && extension
                .chars()
                .next()
                .is_some_and(|c| c.is_ascii_alphabetic())
            && extension.chars().all(|c| c.is_ascii_alphanumeric())
    });
    token.contains('/') || extension
}

/// Whether `before`, the word before `value`, says `value` is a secret: a
/// secret's flag, or an authorization scheme. "Bearer" and "Basic" are also
/// plain words, so they count only where `earlier`, the word before them, is
/// a header field (it ends in a colon) or speaks of auth, where a quoted
/// argument begins with them, or before a `value` that isn't a plain word.
/// Returns it.
fn follows_secret_flag(earlier: &str, before: &str, value: &str) -> bool {
    let opens_argument = before.starts_with(QUOTES) && !before.ends_with(QUOTES);
    let before = before.trim_matches(QUOTES).to_ascii_lowercase();
    if before == "bearer" || before == "basic" {
        let earlier = earlier.trim_matches(QUOTES).to_ascii_lowercase();
        return opens_argument
            || earlier.ends_with(':')
            || earlier.contains("auth")
            || !is_plain_word(value);
    }
    before.starts_with('-') && SECRET_FLAGS.contains(&before.trim_start_matches('-'))
}

/// Whether `value` reads as an ordinary word, such as "App" or
/// "error-handling": short, only letters and hyphens, and no capital after
/// its first. Returns it.
fn is_plain_word(value: &str) -> bool {
    value.len() < PLAIN_WORD
        && value.chars().all(|c| c.is_alphabetic() || c == '-')
        && !value.chars().skip(1).any(char::is_uppercase)
}

/// Whether a setting or flag called `name` holds a secret.
fn is_secret_name(name: &str) -> bool {
    let name = name.trim_start_matches('-').to_ascii_lowercase();
    SECRET_NAMES.iter().any(|secret| name.contains(secret)) || name.ends_with("key")
}

/// Whether `core` looks like a key: a long run of hex or base64 with both
/// letters and digits in it, not a path.
fn looks_secret(core: &str) -> bool {
    core.len() >= SECRET
        && !core.starts_with(['/', '~', '.'])
        && !core.contains("://")
        && core.chars().any(|c| c.is_ascii_digit())
        && core.chars().any(|c| c.is_ascii_alphabetic())
        && core
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '+' | '/' | '=' | '_' | '-'))
}

/// `text` cut to [`MOST`] characters, an ellipsis last.
fn cut(text: &str) -> String {
    crate::parts::ellipsized(text, MOST)
}

/// `description` in the call's tense: "Check the tree" reads "Checking the
/// tree" while it is `running` and "Checked the tree" once done. One already in
/// a tense, or not led by a verb of [`VERBS`], stays as it is. Returns it.
fn tensed(description: &str, running: bool) -> String {
    let (first, rest) = description
        .split_once(' ')
        .map_or((description, ""), |(first, rest)| (first, rest));
    if first.is_empty() || !first.chars().all(char::is_alphabetic) {
        return description.to_owned();
    }
    let lower = first.to_lowercase();
    if lower.ends_with("ing") || lower.ends_with("ed") {
        return description.to_owned();
    }
    let base = base_form(&lower);
    if !VERBS.split_whitespace().any(|verb| verb == base) {
        return description.to_owned();
    }
    let verb = if running { present(&base) } else { past(&base) };
    let capital = first.chars().next().is_some_and(char::is_uppercase);
    let verb = if capital { capitalised(&verb) } else { verb };
    if rest.is_empty() {
        verb
    } else {
        format!("{verb} {rest}")
    }
}

/// A verb's base from its third person: "Lists" is "list", "Fetches"
/// "fetch".
fn base_form(verb: &str) -> String {
    if verb == "does" || verb == "goes" {
        return verb.trim_end_matches("es").to_owned();
    }
    if let Some(stem) = verb.strip_suffix("ies").filter(|stem| stem.len() > 1) {
        return format!("{stem}y");
    }
    let third = ["ches", "shes", "sses", "xes"]
        .iter()
        .any(|ending| verb.ends_with(ending));
    let stem = if third {
        verb.strip_suffix("es")
    } else {
        verb.strip_suffix('s')
            .filter(|stem| stem.len() > 2 && !stem.ends_with('s'))
    };
    stem.unwrap_or(verb).to_owned()
}

/// The verbs a description is re-tensed for, in their base form. Any other
/// first word may not be a verb ("Full test run"), so it is left alone.
const VERBS: &str = "add analyze append apply archive ask assert begin bisect build bump cat \
    change check chop clean clear clone close collect commit compare compile compress compute \
    configure confirm connect convert copy count create cut debug decode define delete deploy \
    describe detect diff dig disable display do download drop dump echo edit enable encode ensure \
    enumerate evaluate examine execute expand export extract fetch filter find finish fix flush \
    format gather generate get give go grab grep group identify ignore import initialize inspect \
    install investigate invoke join keep kill launch let link list load locate lock log look make \
    map mark measure merge migrate modify monitor mount move open output package parse patch pause \
    perform pin ping plan poll prepare preview print probe process produce profile prune publish \
    pull push put query read rebase rebuild reload remove rename render repeat replace report \
    reproduce request rerun reset resolve restart restore retrieve retry return reverse revert \
    review rewrite run save scaffold scan search see select send serve set ship show shut sign \
    simulate skip sleep sort split spot stage start stash stop store strip study summarize swap \
    switch sync tag tail take test touch trace track trigger trim try tune type uninstall unlock \
    unpack unzip update upgrade upload use validate verify view wait walk watch wipe wrap write zip";

/// Verbs whose last letter doubles before -ing and -ed.
const DOUBLED: [&str; 37] = [
    "run", "get", "set", "put", "stop", "drop", "commit", "plan", "ship", "scan", "log", "skip",
    "grep", "tag", "trim", "zip", "unzip", "pin", "map", "strip", "wrap", "rerun", "reset", "cut",
    "let", "swap", "chop", "dig", "spot", "debug", "begin", "split", "shut", "grab", "cat",
    "format", "output",
];

/// Verbs whose past isn't -ed.
const IRREGULAR: [(&str, &str); 28] = [
    ("run", "ran"),
    ("get", "got"),
    ("set", "set"),
    ("put", "put"),
    ("cut", "cut"),
    ("let", "let"),
    ("make", "made"),
    ("build", "built"),
    ("find", "found"),
    ("read", "read"),
    ("write", "wrote"),
    ("send", "sent"),
    ("take", "took"),
    ("see", "saw"),
    ("do", "did"),
    ("go", "went"),
    ("give", "gave"),
    ("keep", "kept"),
    ("begin", "began"),
    ("split", "split"),
    ("rebuild", "rebuilt"),
    ("rerun", "reran"),
    ("reset", "reset"),
    ("rewrite", "rewrote"),
    ("shut", "shut"),
    ("dig", "dug"),
    ("sleep", "slept"),
    ("output", "output"),
];

/// `verb`, in its base form, in the past: "run" is "ran". Returns it.
fn past(verb: &str) -> String {
    if let Some((_, past)) = IRREGULAR.iter().find(|(base, _)| *base == verb) {
        return (*past).to_owned();
    }
    if DOUBLED.contains(&verb) {
        return format!("{verb}{}ed", last(verb));
    }
    if verb.ends_with('e') {
        return format!("{verb}d");
    }
    if let Some(stem) = verb.strip_suffix('y')
        && stem.chars().last().is_some_and(|c| !"aeiou".contains(c))
    {
        return format!("{stem}ied");
    }
    format!("{verb}ed")
}

/// `verb`, in its base form, with -ing: "run" is "running". Returns it.
fn present(verb: &str) -> String {
    if DOUBLED.contains(&verb) {
        return format!("{verb}{}ing", last(verb));
    }
    if verb.len() > 2
        && let Some(stem) = verb.strip_suffix('e')
        && !stem.ends_with(['e', 'y', 'o'])
    {
        return format!("{stem}ing");
    }
    format!("{verb}ing")
}

/// `verb`'s last letter, doubled before -ing and -ed.
fn last(verb: &str) -> String {
    verb.chars().last().map(String::from).unwrap_or_default()
}

#[cfg(test)]
mod tests;
