//! What the words of a `glab` line mean, for both classifiers: the
//! read-only one ([`super::read_only`]) and AFK's deny list
//! ([`super::afk`]), and what the words of `gh api` mean for the latter.
//! Checked against `glab` 1.133 and `gh` 2.108.
//!
//! `glab api` is a GET unless a field, a form or an input file is given
//! (then it is a POST) or `--method` says otherwise. Its flags that take
//! the next word as their value are `-F/--field`, `--form`,
//! `-H/--header`, `--hostname`, `--input`, `-X/--method`, `--output`,
//! `--placeholder` and `-f/--raw-field`; `-i/--include`, `--paginate` and
//! `--silent` take none. Unlike `gh api`, `glab api` has no `-p`, `-q` or
//! `-t`, so none of them may swallow a word here.
//!
//! `gh api` is read the same way, with those three flags and `--jq`,
//! `--template`, `--cache` and `--preview` taking a value, and `--form`,
//! `--output` and `--placeholder` unknown to it. Both CLIs read a short
//! flag's `=value` as `value`.

use super::words::long_match;

/// The flags of one CLI's `api` command that take a value.
#[derive(Debug, Clone, Copy)]
pub(super) struct ApiFlags {
    /// Short flags whose value is attached or the next word.
    short: &'static str,
    /// Long flags whose value may be the next word, canonical.
    long: &'static [&'static str],
}

/// `glab api`'s.
pub(super) const GLAB_API_FLAGS: ApiFlags = ApiFlags {
    short: "FHXf",
    long: &[
        "--field",
        "--form",
        "--header",
        "--hostname",
        "--input",
        "--method",
        "--output",
        "--placeholder",
        "--raw-field",
    ],
};

/// `gh api`'s.
pub(super) const GH_API_FLAGS: ApiFlags = ApiFlags {
    short: "FHXfpqt",
    long: &[
        "--cache",
        "--field",
        "--header",
        "--hostname",
        "--input",
        "--jq",
        "--method",
        "--preview",
        "--raw-field",
        "--template",
    ],
};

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

/// What a `gh api` or `glab api` call's flags say it does.
#[derive(Debug, Default)]
pub(super) struct ApiCall<'a> {
    /// Every `--method` given.
    pub methods: Vec<&'a str>,
    /// Every `--field` and `--raw-field` value, `name=value`.
    pub fields: Vec<&'a str>,
    /// An `--input` file or a `--form` was given: a request body.
    pub body: bool,
    /// The call reads what it sends from a file the line doesn't show: an
    /// `--input` file, a `--form`, or an `-F/--field` whose value is `@file`.
    pub from_file: bool,
    /// The `query` field is one of those: an `-F/--field` `query=@file`.
    pub query_from_file: bool,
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

    /// Whether any `--method` is DELETE.
    pub(super) fn deletes(&self) -> bool {
        self.methods
            .iter()
            .any(|method| method.eq_ignore_ascii_case("DELETE"))
    }

    /// Whether the call sends data or changes something: a body, a method
    /// that isn't GET, or fields with no `--method GET` (with it they are
    /// query parameters).
    pub(super) fn writes(&self) -> bool {
        let explicit_get = !self.methods.is_empty() && self.other_method().is_none();
        self.body || self.other_method().is_some() || (!self.fields.is_empty() && !explicit_get)
    }
}

/// Reads the words of an `api` command.
///
/// # Arguments
///
/// * `args` - The words after `api`, flags and operands.
/// * `flags` - The CLI's flags that take a value.
///
/// # Returns
///
/// What the flags say and the operands found.
pub(super) fn parse_api<'a>(args: &[&'a str], flags: ApiFlags) -> ApiCall<'a> {
    let mut call = ApiCall::default();
    let mut words = args.iter().copied();
    let mut ended = false;
    while let Some(word) = words.next() {
        if ended || word == "-" || !word.starts_with('-') {
            call.operands.push(word);
        } else if word == "--" {
            ended = true;
        } else if let Some(long) = word.strip_prefix("--") {
            api_long(&mut call, long, flags, &mut words);
        } else {
            api_short(
                &mut call,
                word.strip_prefix('-').unwrap_or(word),
                flags,
                &mut words,
            );
        }
    }
    call
}

/// Reads one long flag into `call`.
///
/// # Arguments
///
/// * `call` - What the earlier words said.
/// * `long` - The flag past its `--`; its value is after an `=` or the next
///   of `words`.
/// * `flags` - The CLI's flags that take a value.
/// * `words` - The words after this one.
fn api_long<'a>(
    call: &mut ApiCall<'a>,
    long: &'a str,
    flags: ApiFlags,
    words: &mut impl Iterator<Item = &'a str>,
) {
    let (name, attached) = long
        .split_once('=')
        .map_or((long, None), |(name, value)| (name, Some(value)));
    let Some(flag) = long_match(flags.long, name) else {
        return;
    };
    let value = attached.or_else(|| words.next()).unwrap_or_default();
    match flag {
        "--method" => call.methods.push(value),
        "--field" => api_field(call, value, true),
        "--raw-field" => api_field(call, value, false),
        "--input" | "--form" => {
            call.body = true;
            call.from_file = true;
        }
        _ => {}
    }
}

/// Records the field `value` (`name=value`) in `call`. `typed` says it was
/// given with `-F/--field`, the only flag that reads `name=@path` from the
/// file; `-f/--raw-field` sends the text.
fn api_field<'a>(call: &mut ApiCall<'a>, value: &'a str, typed: bool) {
    if typed
        && let Some((name, content)) = value.split_once('=')
        && content.starts_with('@')
    {
        call.from_file = true;
        call.query_from_file |= name == "query";
    }
    call.fields.push(value);
}

/// Reads a cluster of short flags into `call`.
///
/// # Arguments
///
/// * `call` - What the earlier words said.
/// * `letters` - The cluster past its `-`; a letter that takes a value ends
///   it, the value attached (with or without `=`) or the next of `words`.
/// * `flags` - The CLI's flags that take a value.
/// * `words` - The words after this one.
fn api_short<'a>(
    call: &mut ApiCall<'a>,
    letters: &'a str,
    flags: ApiFlags,
    words: &mut impl Iterator<Item = &'a str>,
) {
    for (at, letter) in letters.char_indices() {
        if !flags.short.contains(letter) {
            continue;
        }
        let attached = letters.get(at + letter.len_utf8()..).unwrap_or_default();
        let value = if attached.is_empty() {
            words.next().unwrap_or_default()
        } else {
            attached.strip_prefix('=').unwrap_or(attached)
        };
        match letter {
            'X' => call.methods.push(value),
            'F' => api_field(call, value, true),
            'f' => api_field(call, value, false),
            _ => {}
        }
        return;
    }
}

/// Whether `endpoint` is GraphQL's, by path or by full URL, and no REST path
/// that ends in a project or repository named `graphql`.
pub(super) fn is_graphql(endpoint: &str) -> bool {
    let rest = |segment: &str| matches!(segment, "repos" | "projects");
    segments(endpoint)
        .last()
        .is_some_and(|last| last.eq_ignore_ascii_case("graphql"))
        && !segments(endpoint).any(rest)
}

/// `endpoint`'s path segments, its query and fragment cut off. A full URL's
/// scheme and host come first.
pub(super) fn segments(endpoint: &str) -> impl Iterator<Item = &str> {
    let path = split_outside(endpoint, &['?', '#']);
    split_outside(path.first().copied().unwrap_or_default(), &['/'])
        .into_iter()
        .filter(|segment| !segment.is_empty())
}

/// `text` split at each of `cuts` that stands outside every `${…}`, whose `#`,
/// `?` and `/` belong to the expansion and not to the address around it.
pub(super) fn split_outside<'a>(text: &'a str, cuts: &[char]) -> Vec<&'a str> {
    let mut parts = Vec::new();
    let (mut start, mut depth, mut dollar) = (0, 0_usize, false);
    for (at, letter) in text.char_indices() {
        match letter {
            '{' if dollar || depth > 0 => depth += 1,
            '}' if depth > 0 => depth -= 1,
            _ if depth == 0 && cuts.contains(&letter) => {
                parts.push(&text[start..at]);
                start = at + letter.len_utf8();
            }
            _ => {}
        }
        dollar = letter == '$';
    }
    parts.push(&text[start..]);
    parts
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
    use super::{
        GH_API_FLAGS, GLAB_API_FLAGS, is_graphql, merge_request_part, secret_endpoint, shows_token,
    };

    /// Reads `args` as `glab api`'s.
    fn parse_api<'a>(args: &[&'a str]) -> super::ApiCall<'a> {
        super::parse_api(args, GLAB_API_FLAGS)
    }

    #[test]
    fn a_value_is_not_an_operand_and_a_method_is_found_wherever_it_sits() {
        let call = parse_api(&["--hostname", "git.x", "-XPOST", "projects/1", "-H", "A: b"]);
        assert_eq!(call.operands, ["projects/1"]);
        assert_eq!(call.other_method(), Some("POST"));
        assert!(call.writes());
        let call = parse_api(&["-F", "per_page=5", "-X", "get", "projects/1"]);
        assert!(!call.fields.is_empty() && !call.writes());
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
        assert!(!parse_api(&["-fa=@x", "x"]).from_file);
        assert!(!parse_api(&["--raw-field", "query=@x", "x"]).from_file);
        assert!(parse_api(&["-Fquery=@x", "x"]).query_from_file);
        assert!(!parse_api(&["-F", "a=@x", "x"]).query_from_file);
        assert!(!parse_api(&["-F", "state_event=close", "x"]).from_file);
        assert!(parse_api(&["--form", "file=@x", "x"]).from_file);
    }

    #[test]
    fn a_short_value_may_follow_an_equals_sign() {
        let call = parse_api(&["-X=DELETE", "-F=a=@x", "p"]);
        assert!(call.deletes() && call.from_file);
        assert_eq!(call.fields, ["a=@x"]);
    }

    #[test]
    fn gh_has_flags_of_its_own_that_take_a_value() {
        let call = super::parse_api(&["-t", "-XGET", "-q", ".state", "p"], GH_API_FLAGS);
        assert_eq!((call.methods.len(), call.operands), (0, vec!["p"]));
    }

    #[test]
    fn graphql_is_named_by_path_or_url() {
        assert!(is_graphql("/graphql"));
        assert!(is_graphql("https://api.github.com/graphql"));
        assert!(is_graphql("https://host/api/graphql"));
        assert!(!is_graphql("repos/o/graphql"));
        assert!(!is_graphql("graphql/x"));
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
