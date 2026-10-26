//! The contract with Ensemblr 0.2 (ADR 0107, 0111): every tool's name, and
//! every argument's name and whether it is required, as the reference in
//! 0.2's `agent-control.md` lists them, transcribed by hand into
//! `fixtures/tools-0.2.json`. Any difference fails, either way round.

use std::collections::BTreeMap;

use ensemblr_control::Op;
use ensemblr_control::args::schema;
use serde::Deserialize;
use serde_json::Value;

#[derive(Debug, Deserialize)]
struct Fixture {
    tools: Vec<Row>,
    invoke: Vec<Row>,
}

#[derive(Debug, Deserialize)]
struct Row {
    #[serde(alias = "op")]
    name: String,
    args: Vec<Arg>,
}

#[derive(Debug, Deserialize)]
struct Arg {
    name: String,
    required: bool,
}

fn fixture() -> Fixture {
    let text = include_str!("fixtures/tools-0.2.json");
    serde_json::from_str(text).unwrap_or_else(|error| panic!("the fixture reads: {error}"))
}

/// `op`'s arguments as its schema has them: name → required.
fn arguments(op: Op) -> BTreeMap<String, bool> {
    let schema = schema(op);
    let required: Vec<&str> = schema["required"]
        .as_array()
        .map(|names| names.iter().filter_map(Value::as_str).collect())
        .unwrap_or_default();
    schema["properties"]
        .as_object()
        .map(|properties| {
            properties
                .keys()
                .map(|name| (name.clone(), required.contains(&name.as_str())))
                .collect()
        })
        .unwrap_or_default()
}

fn expected(row: &Row) -> BTreeMap<String, bool> {
    row.args
        .iter()
        .map(|arg| (arg.name.clone(), arg.required))
        .collect()
}

#[test]
fn every_tool_and_argument_matches_ensemblr_0_2() {
    let fixture = fixture();
    let mut seen = Vec::new();
    for row in &fixture.tools {
        let op =
            Op::from_tool(&row.name).unwrap_or_else(|| panic!("{} isn't in the table", row.name));
        assert_eq!(arguments(op), expected(row), "{}", row.name);
        seen.push(op);
    }
    for row in &fixture.invoke {
        let op =
            Op::from_name(&row.name).unwrap_or_else(|| panic!("{} isn't in the table", row.name));
        assert_eq!(op.tool(), None, "{} is served only over /invoke", row.name);
        assert_eq!(arguments(op), expected(row), "{}", row.name);
        seen.push(op);
    }
    seen.sort();
    seen.dedup();
    assert_eq!(
        seen,
        Op::ALL.to_vec(),
        "the table has ops the fixture lacks"
    );
    assert_eq!(fixture.tools.len(), 54);
    assert_eq!(fixture.invoke.len(), 5);
}
