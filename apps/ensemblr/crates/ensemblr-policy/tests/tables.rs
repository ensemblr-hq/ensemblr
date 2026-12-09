//! The shell classifiers against their tables in `tests/fixtures/`: one
//! row a command, `verdict<TAB>command<TAB>why`; `{NL}` is a newline in
//! the command and `{TAB}` a tab. Every failing row is listed, not just
//! the first.

use std::collections::BTreeMap;

use ensemblr_core::queue::QueueSettings;
use ensemblr_policy::shell::{afk_denial, harness_launch, heavy, read_only};

/// One row of a table.
struct Row {
    line: usize,
    verdict: &'static str,
    command: String,
    why: &'static str,
}

/// The rows of `table`, comments and blank lines skipped.
fn rows(table: &'static str) -> Vec<Row> {
    table
        .lines()
        .enumerate()
        .filter(|(_, line)| !line.trim().is_empty() && !line.starts_with('#'))
        .map(|(at, line)| {
            let mut fields = line.split('\t');
            let (Some(verdict), Some(command), Some(why), None) =
                (fields.next(), fields.next(), fields.next(), fields.next())
            else {
                panic!("line {}: not three columns: {line:?}", at + 1);
            };
            Row {
                line: at + 1,
                verdict,
                command: command.replace("{NL}", "\n").replace("{TAB}", "\t"),
                why,
            }
        })
        .collect()
}

/// Fails with every row in `wrong`.
fn report(table: &str, wrong: &[String]) {
    assert!(
        wrong.is_empty(),
        "{} rows of {table} disagree:\n{}",
        wrong.len(),
        wrong.join("\n")
    );
}

/// The plan's minimum rows per category (§1.1.1).
const MINIMUMS: [(&str, usize); 15] = [
    ("quotes", 25),
    ("redirect", 25),
    ("separators", 15),
    ("substitution", 15),
    ("assignment", 10),
    ("reader", 30),
    ("guard", 25),
    ("search", 20),
    ("sed", 8),
    ("git-allowed", 30),
    ("git-denied", 35),
    ("gh", 15),
    ("just", 10),
    ("interpreter", 15),
    ("opaque", 10),
];

#[test]
fn plan_bash_table() {
    let rows = rows(include_str!("fixtures/plan-bash.tsv"));
    let mut wrong = Vec::new();
    let mut categories: BTreeMap<&str, usize> = BTreeMap::new();
    for row in &rows {
        let category = row.why.split(':').next().unwrap_or_default();
        *categories.entry(category).or_default() += 1;
        let verdict = read_only(&row.command);
        let agrees = match row.verdict {
            "allow" => verdict.is_ok(),
            "deny" => verdict
                .as_ref()
                .is_err_and(|denial| !denial.message.is_empty()),
            other => panic!("line {}: no verdict {other:?}", row.line),
        };
        if !agrees {
            wrong.push(format!(
                "line {}: {} {:?} ({}): got {verdict:?}",
                row.line, row.verdict, row.command, row.why
            ));
        }
    }
    report("plan-bash.tsv", &wrong);
    assert!(rows.len() >= 200, "{} rows", rows.len());
    for (category, minimum) in MINIMUMS {
        let count = categories.get(category).copied().unwrap_or_default();
        assert!(
            count >= minimum,
            "{category}: {count} rows, {minimum} at least"
        );
    }
    assert_eq!(categories.len(), MINIMUMS.len(), "{categories:?}");
}

/// Codex runs the string under the user's login shell, zsh on macOS, so the
/// read-only classifier must also refuse what only zsh runs or writes.
#[test]
fn plan_zsh_table() {
    let rows = rows(include_str!("fixtures/plan-zsh.tsv"));
    let mut wrong = Vec::new();
    for row in &rows {
        let verdict = read_only(&row.command);
        let agrees = match row.verdict {
            "allow" => verdict.is_ok(),
            "deny" => verdict
                .as_ref()
                .is_err_and(|denial| !denial.message.is_empty()),
            other => panic!("line {}: no verdict {other:?}", row.line),
        };
        if !agrees {
            wrong.push(format!(
                "line {}: {} {:?} ({}): got {verdict:?}",
                row.line, row.verdict, row.command, row.why
            ));
        }
    }
    report("plan-zsh.tsv", &wrong);
    assert!(rows.len() >= 30, "{} rows", rows.len());
}

#[test]
fn afk_bash_table() {
    let rows = rows(include_str!("fixtures/afk-bash.tsv"));
    let mut wrong = Vec::new();
    for row in &rows {
        let denial = afk_denial(&row.command);
        let agrees = match row.verdict {
            "deny" => denial.is_some(),
            "allow" => denial.is_none(),
            other => panic!("line {}: no verdict {other:?}", row.line),
        };
        if !agrees {
            wrong.push(format!(
                "line {}: {} {:?} ({}): got {denial:?}",
                row.line, row.verdict, row.command, row.why
            ));
        }
    }
    report("afk-bash.tsv", &wrong);
    assert!(rows.len() >= 40, "{} rows", rows.len());
}

#[test]
fn heavy_table() {
    let rows = rows(include_str!("fixtures/heavy.tsv"));
    let settings = QueueSettings::default();
    let mut wrong = Vec::new();
    for row in &rows {
        let found = heavy(&row.command, &settings).map(|found| found.label);
        let expected = (row.verdict != "-").then_some(row.verdict);
        if found.as_deref() != expected {
            wrong.push(format!(
                "line {}: {:?} ({}): expected {expected:?}, got {found:?}",
                row.line, row.command, row.why
            ));
        }
    }
    report("heavy.tsv", &wrong);
    assert!(rows.len() >= 60, "{} rows", rows.len());
}

#[test]
fn harness_table() {
    let rows = rows(include_str!("fixtures/harness.tsv"));
    let mut wrong = Vec::new();
    for row in &rows {
        let found = harness_launch(&row.command).map(|launch| launch.label);
        let expected = (row.verdict != "-").then_some(row.verdict);
        if found.as_deref() != expected {
            wrong.push(format!(
                "line {}: {:?} ({}): expected {expected:?}, got {found:?}",
                row.line, row.command, row.why
            ));
        }
    }
    report("harness.tsv", &wrong);
    assert!(rows.len() >= 40, "{} rows", rows.len());
}
