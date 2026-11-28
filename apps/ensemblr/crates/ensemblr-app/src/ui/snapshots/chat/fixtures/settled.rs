//! Settled turns for the shared timeline's scenes (ADR 0131): one folded
//! to its work line with its diff summary and Checkpoint, one whose last
//! call failed, and an answer that draws a chart.

use ensemblr_core::checkpoint::TurnId;
use ensemblr_core::timeline::EntryKind;
use serde_json::json;

use super::{START, alone, entry, entry_at, prompt, seconds, text, timed_call};
use crate::model::chat::timeline::Row;

/// The turn every scene here settles.
pub(crate) const TURN: u32 = 1;

/// The `cargo nextest` call of [`settled`], which fails two tests.
pub(crate) const TEST_RUN: u64 = 9;

/// What the test run printed.
const NEXTEST: &str = "    Starting 214 tests across 3 binaries\n\
        PASS [   0.012s] ensemblr-app model::login::keeps_the_query\n\
        FAIL [   0.004s] ensemblr-app model::login::redirect_strips_the_fragment\n\
        FAIL [   0.006s] ensemblr-app model::login::redirect_keeps_a_relative_path\n\
     Summary [   1.204s] 214 tests run: 212 passed, 2 failed, 0 skipped";

/// A settled turn: thought, read, searched, edited, tested, answered.
pub(crate) fn settled() -> Vec<Row> {
    vec![
        alone(entry(
            1,
            TURN,
            EntryKind::UserPrompt {
                text: "Make the login redirect keep the query string.".to_owned(),
                steered: false,
                tokens: Vec::new(),
                tray: Vec::new(),
                linked: Vec::new(),
                checkpoint: Some(TurnId::from_uuid(uuid::Uuid::from_u128(7))),
                prompt_id: None,
                continued_by: None,
            },
        )),
        alone(entry_at(
            2,
            TURN,
            START + seconds(1) + 6_000,
            EntryKind::Thinking {
                text: "The redirect is built in one place. Read it before touching it.".to_owned(),
                incomplete: false,
            },
        )),
        timed_call(
            (3, TURN),
            "Read",
            json!({"file_path": "src/model/login.rs", "offset": 40, "limit": 31}),
            (90, "fn redirect(to: &Url) -> Url { … }", false),
        ),
        timed_call(
            (5, TURN),
            "Grep",
            json!({"pattern": "fn redirect", "path": "src/"}),
            (210, "src/model/login.rs:44", false),
        ),
        timed_call(
            (7, TURN),
            "Edit",
            json!({
                "file_path": "src/model/login.rs",
                "old_string": "    let mut to = base.join(path)?;\n    to.set_query(None);\n    Ok(to)",
                "new_string": "    let mut to = base.join(path)?;\n    to.set_query(from.query());\n    to.set_fragment(None);\n    Ok(to)"
            }),
            (130, "The file has been updated.", false),
        ),
        timed_call(
            (TEST_RUN, TURN),
            "Bash",
            json!({"command": "cargo nextest run -p ensemblr-app login"}),
            (14_200, NEXTEST, true),
        ),
        text(
            11,
            TURN,
            "The redirect now keeps the query string and drops the fragment. Two tests still \
             expect the old behaviour, `redirect_strips_the_fragment` and \
             `redirect_keeps_a_relative_path`; they need their expectations updated.",
        ),
    ]
}

/// A settled turn whose last call failed with nothing said after it.
pub(crate) fn failed_last() -> Vec<Row> {
    vec![
        prompt(1, TURN, "Run the Mac check again."),
        timed_call(
            (2, TURN),
            "Read",
            json!({"file_path": "justfile"}),
            (40, "mac-check:\n    ./scripts/mac-check.sh", false),
        ),
        timed_call(
            (4, TURN),
            "Bash",
            json!({"command": "just mac-check"}),
            (
                6_400,
                "ssh: connect to host 10.24.24.6 port 22: Connection refused",
                true,
            ),
        ),
    ]
}

/// An answer that draws a chart.
pub(crate) fn charted() -> Vec<Row> {
    let answer = "The switch got faster on every size of Workspace list:\n\n\
```chart\n\
{ \"mark\": \"bar\", \"title\": \"Switch time by Workspaces\",\n\
  \"data\": { \"values\": [\n\
    { \"workspaces\": \"10\", \"ms\": 18, \"build\": \"before\" },\n\
    { \"workspaces\": \"10\", \"ms\": 12, \"build\": \"after\" },\n\
    { \"workspaces\": \"50\", \"ms\": 63, \"build\": \"before\" },\n\
    { \"workspaces\": \"50\", \"ms\": 41, \"build\": \"after\" },\n\
    { \"workspaces\": \"100\", \"ms\": 131, \"build\": \"before\" },\n\
    { \"workspaces\": \"100\", \"ms\": 77, \"build\": \"after\" } ] },\n\
  \"encoding\": {\n\
    \"x\": { \"field\": \"workspaces\", \"type\": \"ordinal\", \"title\": \"Workspaces\" },\n\
    \"y\": { \"field\": \"ms\", \"type\": \"quantitative\", \"title\": \"Switch\", \"unit\": \"ms\" },\n\
    \"color\": { \"field\": \"build\" } } }\n\
```\n\n\
Fifty Workspaces now switch in 41 ms, inside the 100 ms budget.";
    vec![
        prompt(1, TURN, "Chart the switch time before and after."),
        timed_call(
            (2, TURN),
            "Bash",
            json!({"command": "just bench"}),
            (92_000, "wrote target/bench/report.json", false),
        ),
        text(4, TURN, answer),
    ]
}
