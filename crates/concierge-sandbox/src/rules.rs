//! Layer one: the Claude Code settings a Task below Full access starts
//! with, passed with `--settings` (ADR 0004).
//!
//! Claude Code's deny rules win over every allow rule, the user's own
//! included, but they can't say "everything except". So the rules name each
//! part of the file system the level doesn't reach: a walk lists every
//! directory on the way to what it does reach, and denies its other
//! entries. Sandboxed also denies the Bash tool. What a file tool may read
//! is what the OS sandbox shows, less the paths an MCP server's exception
//! adds; what it may write is the level's workspace.

use std::path::Path;

use concierge_core::AccessLevel;
use serde_json::{Value, json};

use crate::reach::{Reach, Show};
use crate::tree::{Entry, Node, Rules};

/// The settings for `reach`, as a JSON object.
#[must_use]
pub(crate) fn claude_settings(reach: &Reach) -> Value {
    let mut deny = Vec::new();
    if reach.level() == AccessLevel::Sandboxed {
        deny.push("Bash".to_owned());
    }
    deny.extend(denied("Read", &readable(reach)));
    deny.extend(denied("Edit", reach.editable()));
    json!({ "permissions": { "deny": deny } })
}

/// What Claude Code's file tools may read.
fn readable(reach: &Reach) -> Rules<bool> {
    let mut readable = reach.shown().map(false, |show| show != Show::Omit);
    for exception in reach.exceptions() {
        readable.set(exception, false);
    }
    readable
}

/// A deny rule for `tool` on every path `rules` keeps out.
fn denied(tool: &str, rules: &Rules<bool>) -> Vec<String> {
    let mut denied = Vec::new();
    rules.walk(|node| {
        if let Node::Uniform {
            path,
            value: false,
            kind: Some(kind),
        } = node
        {
            denied.extend(pattern(tool, &path, kind == Entry::Directory));
        }
    });
    denied
}

/// The rule that denies `tool` on `path`, and everything in it when it's a
/// directory. `//` starts an absolute path in Claude Code's rules, which
/// match like `.gitignore` patterns. A path that isn't Unicode can't be
/// written into a rule; the OS sandbox still keeps it out. A trailing space
/// is escaped too, or the pattern would drop it.
fn pattern(tool: &str, path: &Path, directory: bool) -> Option<String> {
    let text = path.to_str()?;
    let mut escaped: String = text
        .chars()
        .flat_map(|character| {
            let special = matches!(character, '\\' | '*' | '?' | '[' | ']' | '(' | ')');
            special.then_some('\\').into_iter().chain([character])
        })
        .collect();
    if !directory && escaped.ends_with(' ') {
        escaped.pop();
        escaped.push_str("\\ ");
    }
    let suffix = if directory { "/**" } else { "" };
    Some(format!("{tool}(/{escaped}{suffix})"))
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use super::pattern;

    #[test]
    fn a_directory_rule_covers_everything_in_it() {
        assert_eq!(
            pattern("Read", Path::new("/home/ada/Documents"), true).as_deref(),
            Some("Read(//home/ada/Documents/**)")
        );
        assert_eq!(
            pattern("Edit", Path::new("/home/ada/.netrc"), false).as_deref(),
            Some("Edit(//home/ada/.netrc)")
        );
    }

    #[test]
    fn characters_that_mean_something_in_a_pattern_are_escaped() {
        assert_eq!(
            pattern("Read", Path::new("/home/ada/a*b [1] (2)?"), false).as_deref(),
            Some(r"Read(//home/ada/a\*b \[1\] \(2\)\?)")
        );
    }

    #[test]
    fn a_trailing_space_is_kept() {
        assert_eq!(
            pattern("Read", Path::new("/home/ada/notes "), false).as_deref(),
            Some(r"Read(//home/ada/notes\ )")
        );
        assert_eq!(
            pattern("Read", Path::new("/home/ada/notes "), true).as_deref(),
            Some("Read(//home/ada/notes /**)")
        );
    }
}
