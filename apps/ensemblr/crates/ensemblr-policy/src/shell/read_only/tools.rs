//! The readers of commands whose reading forms a flag list can't describe:
//! `gh`, `just`, `sed`, `find`, `xxd`, `test` and `printf`; `glab`'s is in
//! [`super::glab`].

use super::super::Denial;
use super::super::glab_words::shows_token;
use super::super::lex::Word;
use super::super::words::long_match;
use super::opaque;

/// `gh`'s reading subcommands, by group.
const GH_READS: &[(&str, &[&str])] = &[
    ("pr", &["view", "list", "diff", "checks", "status"]),
    ("issue", &["view", "list", "status"]),
    ("run", &["view", "list"]),
    ("repo", &["view"]),
    ("release", &["view", "list"]),
    ("auth", &["status"]),
];

/// The first operand of `args` and the words after it. Only the repo flag
/// may come before it: `program` (`gh` or `glab`) reads any other flag there
/// as taking the next word.
///
/// # Errors
///
/// A [`Denial`] naming `program` when another flag comes before the operand.
pub(super) fn first_operand<'a>(
    program: &str,
    args: &'a [Word],
) -> Result<Option<(&'a Word, &'a [Word])>, Denial> {
    let mut rest = args;
    while let Some((word, after)) = rest.split_first() {
        let text = word.text.as_str();
        if matches!(text, "-R" | "--repo") {
            rest = after.get(1..).unwrap_or_default();
        } else if text.starts_with("--repo=") {
            rest = after;
        } else if text.starts_with('-') {
            // A bare `gh --version` has no operand after its flag.
            return if after.iter().any(|word| !word.text.starts_with('-')) {
                Err(Denial::new(format!(
                    "`{program} {text}` before the subcommand: only `-R` and `--repo` may come \
                     there."
                )))
            } else {
                Ok(None)
            };
        } else {
            return Ok(Some((word, after)));
        }
    }
    Ok(None)
}

/// `gh pr view|list|diff|checks|status`, `gh issue view|list|status`, `gh
/// run view|list`, `gh repo view`, `gh release view|list`, `gh auth
/// status` (without its token) and `gh api` with GET.
pub(super) fn gh(args: &[Word]) -> Result<(), Denial> {
    opaque("gh", args)?;
    let Some((group, rest)) = first_operand("gh", args)? else {
        return Ok(());
    };
    let group = group.text.as_str();
    if group == "api" {
        return api(rest);
    }
    if group == "version" {
        return Ok(());
    }
    listed_read(
        "gh",
        GH_READS,
        "`pr view|list|diff|checks|status`, `issue view|list|status`, `run view|list`, `repo \
         view`, `release view|list`, `auth status` and `api` with GET",
        group,
        rest,
    )?;
    Ok(())
}

/// The subcommand of `program`'s `group` in `rest`, and `rest`'s words, when
/// `table` lists it as a read and it doesn't print the token.
///
/// # Errors
///
/// The [`Denial`] for a subcommand not in `table`, which names `reads`, or
/// for `auth status --show-token`.
pub(super) fn listed_read<'a>(
    program: &str,
    table: &[(&str, &[&str])],
    reads: &str,
    group: &str,
    rest: &'a [Word],
) -> Result<(&'a str, Vec<&'a str>), Denial> {
    let sub = first_operand(program, rest)?.map_or("", |(sub, _)| sub.text.as_str());
    if !table
        .iter()
        .any(|(name, subs)| *name == group && subs.contains(&sub))
    {
        return Err(Denial::new(format!(
            "`{program} {group} {sub}` isn't one of `{program}`'s reads: {reads}."
        )));
    }
    let words: Vec<&str> = rest.iter().map(|word| word.text.as_str()).collect();
    if group == "auth" && shows_token(&words) {
        return Err(Denial::new(format!(
            "`{program} auth status --show-token` prints the user's token."
        )));
    }
    Ok((sub, words))
}

/// `gh api` with GET: no `--method` but GET, no field or input (which
/// make it a POST).
fn api(args: &[Word]) -> Result<(), Denial> {
    let mut words = args.iter();
    while let Some(word) = words.next() {
        let text = word.text.as_str();
        if let Some(long) = text.strip_prefix("--") {
            api_long(long, &mut words)?;
        } else if let Some(letters) = text.strip_prefix('-') {
            api_short(letters, &mut words)?;
        }
    }
    Ok(())
}

/// Refuses `gh api`'s option `flag`, which sends data.
fn api_sends(flag: &str) -> Result<(), Denial> {
    Err(Denial::new(format!(
        "`gh api {flag}` sends data, which makes the call a write."
    )))
}

/// Refuses a `gh api` method that isn't GET.
fn api_method(method: &str) -> Result<(), Denial> {
    if method.eq_ignore_ascii_case("GET") {
        Ok(())
    } else {
        Err(Denial::new(format!(
            "`gh api --method {method}` writes; only GET reads."
        )))
    }
}

/// A long option of `gh api` (past its `--`); `--method`'s value may be
/// the next of `words`.
fn api_long(long: &str, words: &mut std::slice::Iter<'_, Word>) -> Result<(), Denial> {
    let (flag, value) = long
        .split_once('=')
        .map_or((long, None), |(flag, value)| (flag, Some(value)));
    if let Some(flag) = long_match(&["--field", "--raw-field", "--input"], flag) {
        return api_sends(flag);
    }
    if long_match(&["--method"], flag).is_some() {
        let value = value.or_else(|| words.next().map(|word| word.text.as_str()));
        api_method(value.unwrap_or_default())?;
    }
    Ok(())
}

/// Short options of `gh api`; `-X`'s value is attached or the next of
/// `words`, as are those of `-H`, `-p`, `-q` and `-t`.
fn api_short(letters: &str, words: &mut std::slice::Iter<'_, Word>) -> Result<(), Denial> {
    for (at, letter) in letters.char_indices() {
        match letter {
            'f' => return api_sends("-f"),
            'F' => return api_sends("-F"),
            'X' => {
                let attached = letters.get(at + 1..).unwrap_or_default();
                let value = if attached.is_empty() {
                    words.next().map_or("", |word| word.text.as_str())
                } else {
                    attached
                };
                return api_method(value);
            }
            'H' | 'p' | 'q' | 't' => {
                if at + 1 == letters.len() {
                    words.next();
                }
                return Ok(());
            }
            _ => {}
        }
    }
    Ok(())
}

/// `just --list`, `--summary`, `--show <recipe>`, `--dump`, `--variables`
/// (`--evaluate` runs backticks, and anything else runs a recipe).
pub(super) fn just(args: &[Word]) -> Result<(), Denial> {
    opaque("just", args)?;
    let mut lists = false;
    let mut words = args.iter();
    while let Some(word) = words.next() {
        match word.text.as_str() {
            "--list" | "-l" | "--summary" | "--dump" | "--variables" => lists = true,
            "--show" | "-s" => lists = words.next().is_some(),
            "--unsorted" | "-u" => {}
            "--justfile" | "-f" | "--working-directory" | "-d" => {
                words.next();
            }
            other => {
                return Err(Denial::new(format!(
                    "`just {other}` runs a recipe or evaluates the justfile; `just --list`, \
                     `--summary`, `--show <recipe>`, `--dump` and `--variables` read."
                )));
            }
        }
    }
    if lists {
        Ok(())
    } else {
        Err(Denial::new("`just` alone runs the default recipe."))
    }
}

const SED: &str = "`sed` runs a script that can write files; only `sed -n '<N>p'`, \
                   `'<N>,<M>p'` and `'$p'` read.";

/// `sed -n` with a line-range print script and its files.
pub(super) fn sed(args: &[Word]) -> Result<(), Denial> {
    opaque("sed", args)?;
    let mut quiet = false;
    let mut script = false;
    let mut ended = false;
    let mut words = args.iter();
    while let Some(word) = words.next() {
        let text = word.text.as_str();
        let flag = !ended && text.starts_with('-') && text != "-";
        let given = match text {
            _ if !flag && !script => Some(text),
            "-n" | "--quiet" | "--silent" if flag => {
                quiet = true;
                None
            }
            "--" if flag => {
                ended = true;
                None
            }
            "-e" | "--expression" if flag => {
                Some(words.next().map_or("", |word| word.text.as_str()))
            }
            _ if flag => match text.strip_prefix("--expression=") {
                Some(given) => Some(given),
                None => return Err(Denial::new(SED)),
            },
            _ => None,
        };
        if let Some(given) = given {
            if script || !prints_lines(given) {
                return Err(Denial::new(SED));
            }
            script = true;
        }
    }
    if quiet && script {
        Ok(())
    } else {
        Err(Denial::new(SED))
    }
}

/// `<N>p`, `<N>,<M>p` or `$p`.
fn prints_lines(script: &str) -> bool {
    let address = |address: &str| {
        address == "$" || (!address.is_empty() && address.bytes().all(|byte| byte.is_ascii_digit()))
    };
    script.strip_suffix('p').is_some_and(|range| {
        let (from, to) = range.split_once(',').unwrap_or((range, "1"));
        address(from) && address(to)
    })
}

/// `find`'s primaries that run commands or write files.
const FIND_DENIED: &[&str] = &[
    "-exec", "-execdir", "-ok", "-okdir", "-delete", "-fprint", "-fprint0", "-fprintf", "-fls",
];

/// `find` without its running and writing primaries.
pub(super) fn find(args: &[Word]) -> Result<(), Denial> {
    opaque("find", args)?;
    match args
        .iter()
        .find(|word| FIND_DENIED.contains(&word.text.as_str()))
    {
        Some(word) => Err(Denial::new(format!(
            "`find {}` runs a command or writes files.",
            word.text
        ))),
        None => Ok(()),
    }
}

/// `xxd`'s options whose value is the next word.
const XXD_VALUES: &[&str] = &[
    "-c",
    "-cols",
    "-g",
    "-groupsize",
    "-l",
    "-len",
    "-s",
    "-seek",
    "-o",
    "-n",
    "-name",
    "-R",
];

/// `xxd` without `-r` (any word it starts) or a second operand, which is
/// the file it writes.
pub(super) fn xxd(args: &[Word]) -> Result<(), Denial> {
    opaque("xxd", args)?;
    let mut operands = 0;
    let mut words = args.iter();
    while let Some(word) = words.next() {
        let text = word.text.as_str();
        if text.starts_with("-r") {
            return Err(Denial::new("`xxd -r` writes binary back."));
        }
        if text.starts_with('-') && text != "-" {
            if XXD_VALUES.contains(&text) {
                words.next();
            }
            continue;
        }
        operands += 1;
        if operands > 1 {
            return Err(Denial::new("`xxd` writes its second operand."));
        }
    }
    Ok(())
}

/// `test` and `[` without `-v` and `-R`, which evaluate a variable's
/// subscript (and so can run what it holds).
pub(super) fn test(name: &str, args: &[Word]) -> Result<(), Denial> {
    opaque(name, args)?;
    match args
        .iter()
        .find(|word| matches!(word.text.as_str(), "-v" | "-R"))
    {
        Some(word) => Err(Denial::new(format!(
            "`{name} {}` evaluates a variable's subscript, which can run commands.",
            word.text
        ))),
        None => Ok(()),
    }
}

/// `printf` without `-v`, which sets a shell variable.
pub(super) fn printf(args: &[Word]) -> Result<(), Denial> {
    match args.first() {
        Some(first) if first.opaque => opaque("printf", std::slice::from_ref(first)),
        Some(first)
            if first.text.starts_with('-') && first.text != "--" && first.text.contains('v') =>
        {
            Err(Denial::new("`printf -v` sets a shell variable."))
        }
        _ => Ok(()),
    }
}
