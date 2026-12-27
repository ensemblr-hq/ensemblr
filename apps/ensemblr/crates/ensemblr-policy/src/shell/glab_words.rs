//! What the words of a `glab` line mean, for both classifiers: the
//! read-only one ([`super::read_only`]) and AFK's deny list
//! ([`super::afk`]). Checked against `glab` 1.133.
//!
//! `glab api` is a GET unless a field, a form or an input file is given
//! (then it is a POST) or `--method` says otherwise. Its flags that take
//! the next word as their value are `-F/--field`, `--form`,
//! `-H/--header`, `--hostname`, `--input`, `-X/--method`, `--output`,
//! `--placeholder` and `-f/--raw-field`; `-i/--include`, `--paginate` and
//! `--silent` take none. Unlike `gh api`, `glab api` has no `-p`, `-q` or
//! `-t`, so none of them may swallow a word here.

use super::words::long_match;

/// `glab api`'s short flags whose value is attached or the next word.
const API_SHORT_VALUES: &str = "FHXf";

/// `glab api`'s long flags whose value may be the next word, canonical.
const API_LONG_VALUES: &[&str] = &[
    "--field",
    "--form",
    "--header",
    "--hostname",
    "--input",
    "--method",
    "--output",
    "--placeholder",
    "--raw-field",
];

/// Path segments of a REST endpoint that hold a secret a GET returns:
/// CI/CD variables, every kind of token, trigger tokens and secure files.
const SECRET_SEGMENTS: &[&str] = &[
    "variables",
    "access_tokens",
    "personal_access_tokens",
    "impersonation_tokens",
    "deploy_tokens",
    "triggers",
    "secure_files",
    "pipeline_schedules",
];

/// What a `glab api` call's flags say it does.
#[derive(Debug, Default)]
pub(super) struct ApiCall<'a> {
    /// Every `--method` given.
    pub methods: Vec<&'a str>,
    /// A `--field` or `--raw-field` was given.
    pub fields: bool,
    /// An `--input` file or a `--form` was given: a request body.
    pub body: bool,
    /// The call reads what it sends from a file the line doesn't show: an
    /// `--input` file, a `--form`, or a field whose value is `@file`.
    pub from_file: bool,
    /// The words that are no flag nor a flag's value, the endpoint first.
    pub operands: Vec<&'a str>,
}

impl<'a> ApiCall<'a> {
    /// The first `--method` that isn't GET.
    pub(super) fn other_method(&self) -> Option<&'a str> {
        self.methods
            .iter()
            .copied()
            .find(|method| !method.eq_ignore_ascii_case("GET"))
    }

    /// Whether the call sends data or changes something: a body, a method
    /// that isn't GET, or fields with no `--method GET` (with it they are
    /// query parameters).
    pub(super) fn writes(&self) -> bool {
        let explicit_get = !self.methods.is_empty() && self.other_method().is_none();
        self.body || self.other_method().is_some() || (self.fields && !explicit_get)
    }
}

/// Reads the words after `glab api`.
///
/// # Arguments
///
/// * `args` - The words after `api`, flags and operands.
///
/// # Returns
///
/// What the flags say and the operands found.
pub(super) fn parse_api<'a>(args: &[&'a str]) -> ApiCall<'a> {
    let mut call = ApiCall::default();
    let mut words = args.iter().copied();
    let mut ended = false;
    while let Some(word) = words.next() {
        if ended || word == "-" || !word.starts_with('-') {
            call.operands.push(word);
        } else if word == "--" {
            ended = true;
        } else if let Some(long) = word.strip_prefix("--") {
            api_long(&mut call, long, &mut words);
        } else {
            api_short(
                &mut call,
                word.strip_prefix('-').unwrap_or(word),
                &mut words,
            );
        }
    }
    call
}

/// A long flag of `glab api` (past its `--`); its value is after an `=` or
/// the next of `words`.
fn api_long<'a>(call: &mut ApiCall<'a>, long: &'a str, words: &mut impl Iterator<Item = &'a str>) {
    let (name, attached) = long
        .split_once('=')
        .map_or((long, None), |(name, value)| (name, Some(value)));
    let Some(flag) = long_match(API_LONG_VALUES, name) else {
        return;
    };
    let value = attached.or_else(|| words.next()).unwrap_or_default();
    match flag {
        "--method" => call.methods.push(value),
        "--field" | "--raw-field" => {
            call.fields = true;
            call.from_file |= file_field(value);
        }
        "--input" | "--form" => {
            call.body = true;
            call.from_file = true;
        }
        _ => {}
    }
}

/// Whether the field `value` (`name=@path`) reads its content from a file.
fn file_field(value: &str) -> bool {
    value
        .split_once('=')
        .is_some_and(|(_, content)| content.starts_with('@'))
}

/// The short flags of `glab api` in `letters` (past the `-`); a letter
/// that takes a value ends the cluster, the value attached or the next of
/// `words`.
fn api_short<'a>(
    call: &mut ApiCall<'a>,
    letters: &'a str,
    words: &mut impl Iterator<Item = &'a str>,
) {
    for (at, letter) in letters.char_indices() {
        if !API_SHORT_VALUES.contains(letter) {
            continue;
        }
        let attached = letters.get(at + letter.len_utf8()..).unwrap_or_default();
        let value = if attached.is_empty() {
            words.next().unwrap_or_default()
        } else {
            attached
        };
        match letter {
            'X' => call.methods.push(value),
            'F' | 'f' => {
                call.fields = true;
                call.from_file |= file_field(value);
            }
            _ => {}
        }
        return;
    }
}

/// Whether `endpoint` is GraphQL's.
pub(super) fn is_graphql(endpoint: &str) -> bool {
    endpoint.trim_matches('/').eq_ignore_ascii_case("graphql")
}

/// `endpoint`'s path segments, its query and fragment cut off.
fn segments(endpoint: &str) -> impl Iterator<Item = &str> {
    let path = endpoint.split(['?', '#']).next().unwrap_or_default();
    path.split('/').filter(|segment| !segment.is_empty())
}

/// Whether `endpoint` is one that returns a secret: a CI/CD variable or a
/// token.
pub(super) fn secret_endpoint(endpoint: &str) -> bool {
    segments(endpoint).any(|segment| {
        SECRET_SEGMENTS
            .iter()
            .any(|secret| segment.eq_ignore_ascii_case(secret))
    })
}

/// What `endpoint` names of a merge request: the segment after
/// `merge_requests/<iid>/` (`merge`, `notes`), `Some("")` for the merge
/// request itself, `None` when it names none.
pub(super) fn merge_request_part(endpoint: &str) -> Option<&str> {
    let mut parts = segments(endpoint).skip_while(|segment| *segment != "merge_requests");
    parts.next()?;
    parts.next()?;
    Some(parts.next().unwrap_or_default())
}

/// Whether `args` (the words after `status` of `glab auth status` or `gh
/// auth status`) ask
/// for the token: `-t`, `--show-token`, in a cluster or abbreviated.
pub(super) fn shows_token(args: &[&str]) -> bool {
    args.iter().any(|word| {
        word.strip_prefix("--").map_or_else(
            || word.starts_with('-') && word.contains('t'),
            |long| long_match(&["--show-token"], long.split('=').next().unwrap_or(long)).is_some(),
        )
    })
}

#[cfg(test)]
mod tests {
    use super::{merge_request_part, parse_api, secret_endpoint, shows_token};

    #[test]
    fn a_value_is_not_an_operand_and_a_method_is_found_wherever_it_sits() {
        let call = parse_api(&["--hostname", "git.x", "-XPOST", "projects/1", "-H", "A: b"]);
        assert_eq!(call.operands, ["projects/1"]);
        assert_eq!(call.other_method(), Some("POST"));
        assert!(call.writes());
        let call = parse_api(&["-F", "per_page=5", "-X", "get", "projects/1"]);
        assert!(call.fields && !call.writes());
        let call = parse_api(&["-f", "a=b", "projects/1"]);
        assert!(call.writes());
    }

    #[test]
    fn a_body_always_writes() {
        assert!(parse_api(&["-X", "GET", "--input", "b.json", "x"]).writes());
        assert!(parse_api(&["--form=a=b", "x"]).writes());
    }

    #[test]
    fn a_body_the_line_does_not_show_comes_from_a_file() {
        assert!(parse_api(&["--input", "b.json", "x"]).from_file);
        assert!(parse_api(&["-F", "query=@m.graphql", "graphql"]).from_file);
        assert!(parse_api(&["--field=a=@x", "x"]).from_file);
        assert!(parse_api(&["-fa=@x", "x"]).from_file);
        assert!(!parse_api(&["-F", "state_event=close", "x"]).from_file);
        assert!(parse_api(&["--form", "file=@x", "x"]).from_file);
    }

    #[test]
    fn what_a_path_names_of_a_merge_request() {
        assert_eq!(
            merge_request_part("projects/g%2Fp/merge_requests/7/merge"),
            Some("merge")
        );
        assert_eq!(
            merge_request_part("https://h/api/v4/projects/1/merge_requests/7/notes?x=1"),
            Some("notes")
        );
        assert_eq!(merge_request_part("projects/1/merge_requests/7"), Some(""));
        assert_eq!(merge_request_part("projects/1/merge_requests"), None);
        assert_eq!(merge_request_part("projects/1/issues/7/notes"), None);
    }

    #[test]
    fn secrets_and_tokens_are_spotted() {
        assert!(secret_endpoint("projects/1/variables"));
        assert!(secret_endpoint("/groups/9/access_tokens?x=1"));
        assert!(secret_endpoint("projects/1/pipeline_schedules/2"));
        assert!(!secret_endpoint("projects/1/merge_requests/7/notes"));
    }

    #[test]
    fn the_token_is_asked_for_in_every_spelling() {
        assert!(shows_token(&["-t"]));
        assert!(shows_token(&["--show-token"]));
        assert!(shows_token(&["--show-token=true"]));
        assert!(shows_token(&["-at"]));
        assert!(!shows_token(&["--hostname", "gitlab.com", "-a"]));
    }
}
