//! The reference page, `apps/ensemblr/docs/control-tools.md`, is generated
//! from the table (the spec's "one tool table" drives it): each tool's
//! names, gate, who it is withheld from, whether it blocks, its
//! description and its arguments from the schema MCP serves. The page is
//! golden: `GOLDEN_UPDATE=1` rewrites it.

use std::fmt::Write as _;
use std::path::PathBuf;

use ensemblr_control::args::schema;
use ensemblr_control::describe::description;
use ensemblr_control::table::{Access, TOOLS, ToolDef, Withheld};
use ensemblr_policy::Spelling;
use serde_json::Value;

const INTRO: &str = "# Ensemblr's control tools

Generated from the control layer's table by
`apps/ensemblr/crates/ensemblr-control/tests/reference.rs`. Don't edit it by hand: change the
table, an argument's doc comment or a tool's description, then run
`GOLDEN_UPDATE=1 cargo nextest run -p ensemblr-control --test reference`.

Agents drive Ensemblr with these tools. Pi holds each tool as it is named here, and Claude Code,
Codex and Muse Code hold it with the prefix `mcp__ensemblr__`. The eleven ops at the end have no tool: only
`POST /invoke` serves them, and only the Ensemblr Bridge's token may call the last seven.

Each tool lists:

- its gate. A read runs in every Permission mode and may look at any Workspace. A write follows
  the Workspace's Permission mode and acts only on the caller's own Workspace. A settings change
  always asks the user, and a plan submission asks only under Read only. A memory write asks
  nothing, and Read only refuses it. Spawn, terminal and queue mean the call also spends that
  budget of the caller's tree.
- who it is withheld from. They don't see the tool, and a call to it is refused with
  `denied-scope`.
- whether it blocks. A blocking tool has no dispatch deadline, and over MCP it streams
  heartbeats while it waits.
";

const WITHHELD: [(Withheld, &str); 8] = [
    (Withheld::SUB, "sub-agents"),
    (Withheld::LEAF, "Leaves"),
    (Withheld::NO_TAB, "callers without a chat tab"),
    (Withheld::WORKSPACE, "every Workspace agent"),
    (Withheld::CONCIERGE, "the Concierge"),
    (
        Withheld::NATIVE,
        "roots that delegate through their Harness",
    ),
    (Withheld::NO_MEMORY, "callers without the shared memory"),
    (Withheld::NO_SAVE, "reviews and automation runs"),
];

fn gate(def: &ToolDef) -> String {
    let access = match def.gate.access {
        Access::Read => "read",
        Access::Write => "write",
        Access::Settings => "settings change",
        Access::Plan => "plan submission",
        Access::Memory => "memory write",
    };
    let budgets = [
        (def.gate.spawn, "spawn"),
        (def.gate.terminal, "terminal"),
        (def.gate.queue, "queue"),
    ];
    let mut words = vec![access];
    words.extend(budgets.iter().filter(|(on, _)| *on).map(|(_, word)| *word));
    words.join(", ")
}

fn withheld(def: &ToolDef) -> String {
    let from: Vec<&str> = WITHHELD
        .iter()
        .filter(|(flag, _)| def.withheld.has(*flag))
        .map(|(_, who)| *who)
        .collect();
    if from.is_empty() {
        "nobody".to_owned()
    } else {
        from.join("; ")
    }
}

/// A schema's type as the page writes it: `string`, `'first' | 'all'`,
/// `string[]`, `object`; `JSON` for anything at all.
fn kind(node: &Value) -> String {
    let quoted = |value: &Value| match value {
        Value::String(text) => format!("'{text}'"),
        other => other.to_string(),
    };
    if let Some(values) = node.get("enum").and_then(Value::as_array) {
        return values
            .iter()
            .filter(|value| !value.is_null())
            .map(quoted)
            .collect::<Vec<_>>()
            .join(" \\| ");
    }
    if let Some(value) = node.get("const") {
        return quoted(value);
    }
    for key in ["oneOf", "anyOf"] {
        if let Some(branches) = node.get(key).and_then(Value::as_array) {
            let mut kinds: Vec<String> = Vec::new();
            for branch in branches.iter().map(kind).filter(|kind| kind != "null") {
                if !kinds.contains(&branch) {
                    kinds.push(branch);
                }
            }
            return kinds.join(" \\| ");
        }
    }
    let types: Vec<&str> = match node.get("type") {
        Some(Value::String(one)) => vec![one.as_str()],
        Some(Value::Array(many)) => many.iter().filter_map(Value::as_str).collect(),
        _ => Vec::new(),
    };
    if !types.is_empty() && types.iter().all(|kind| *kind == "null") {
        return "null".to_owned();
    }
    let types: Vec<String> = types
        .into_iter()
        .filter(|kind| *kind != "null")
        .map(|kind| match (kind, node.get("items")) {
            ("array", Some(items)) => format!("{}[]", kind_of_item(items)),
            ("integer", _) => "number".to_owned(),
            (kind, _) => kind.to_owned(),
        })
        .collect();
    if types.is_empty() {
        "JSON".to_owned()
    } else {
        types.join(" \\| ")
    }
}

/// An array's item type, in parentheses when it is a union.
fn kind_of_item(items: &Value) -> String {
    let item = kind(items);
    if item.contains('|') {
        format!("({item})")
    } else {
        item
    }
}

fn cell(text: &str) -> String {
    text.split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .replace('|', "\\|")
}

fn arguments(def: &ToolDef) -> String {
    let schema = schema(def.op);
    let required: Vec<&str> = schema["required"]
        .as_array()
        .map(|names| names.iter().filter_map(Value::as_str).collect())
        .unwrap_or_default();
    let Some(properties) = schema["properties"]
        .as_object()
        .filter(|map| !map.is_empty())
    else {
        return "No arguments.\n".to_owned();
    };
    let mut table =
        String::from("| Argument | Type | Required | What it is |\n| --- | --- | --- | --- |\n");
    // By name: a build with serde_json's `preserve_order` (the workspace's,
    // through ensemblr-sandbox) keeps the schema's order, one without sorts.
    let mut properties: Vec<_> = properties.iter().collect();
    properties.sort_unstable_by_key(|(name, _)| name.as_str());
    for (name, property) in properties {
        let what = property["description"].as_str().unwrap_or_default();
        let needed = if required.contains(&name.as_str()) {
            "yes"
        } else {
            "no"
        };
        let _ = writeln!(
            table,
            "| `{name}` | {} | {needed} | {} |",
            kind(property),
            cell(what)
        );
    }
    table
}

fn entry(def: &ToolDef) -> String {
    let title = def.tool.unwrap_or(def.name);
    let mut text = format!("### `{title}`\n\n");
    if def.tool.is_some() {
        let blocks = if def.blocking { ". Blocks" } else { "" };
        let _ = writeln!(
            text,
            "Op `{}`. Gate: {}. Withheld from {}{blocks}.\n",
            def.name,
            gate(def),
            withheld(def)
        );
    }
    let _ = writeln!(text, "{}\n", description(def.op, Spelling::Bare));
    text.push_str(&arguments(def));
    text
}

fn page() -> String {
    let mut page = format!("{INTRO}\n## Tools\n");
    for def in TOOLS.iter().filter(|def| def.tool.is_some()) {
        let _ = write!(page, "\n{}", entry(def));
    }
    page.push_str("\n## Served only over `/invoke`\n");
    for def in TOOLS.iter().filter(|def| def.tool.is_none()) {
        let _ = write!(page, "\n{}", entry(def));
    }
    page
}

fn path() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../docs/control-tools.md")
}

#[test]
fn the_reference_page_is_generated_from_the_table() {
    let page = page();
    let path = path();
    if std::env::var_os("GOLDEN_UPDATE").is_some() {
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir).unwrap();
        }
        std::fs::write(&path, &page).unwrap();
        return;
    }
    let kept = std::fs::read_to_string(&path).unwrap_or_default();
    assert!(
        kept == page,
        "{} is out of date: run GOLDEN_UPDATE=1 cargo nextest run -p ensemblr-control --test reference",
        path.display()
    );
}

#[test]
fn every_tool_and_argument_is_on_the_page() {
    let page = page();
    for def in &TOOLS {
        let title = def.tool.unwrap_or(def.name);
        assert!(page.contains(&format!("### `{title}`\n")), "{title}");
        if let Some(properties) = schema(def.op)["properties"].as_object() {
            for name in properties.keys() {
                assert!(page.contains(&format!("| `{name}` |")), "{title}: {name}");
            }
        }
    }
    assert!(!page.contains("|  |"), "an argument without a type");
    // Only this deliberate pass-through value takes arbitrary JSON; every
    // other argument has a named type.
    let json_arguments = page
        .lines()
        .filter(|line| line.contains("| JSON |"))
        .collect::<Vec<_>>();
    assert_eq!(
        json_arguments,
        [
            "| `input` | JSON | yes | The exact `updateAppSettings` arguments the user approved. Ensemblr parses them through that operation's normal strict parser. |",
        ]
    );
}

/// Verifies every Kaneo tool description and schema excludes the unsupported projectId argument.
#[test]
fn kaneo_tools_never_advertise_project_id() {
    for def in TOOLS
        .iter()
        .filter(|def| def.op.name().starts_with("kaneo"))
    {
        assert!(
            !description(def.op, Spelling::Bare).contains("projectId"),
            "{} advertises projectId",
            def.op.name()
        );
        assert!(
            schema(def.op)["properties"].get("projectId").is_none(),
            "{} accepts projectId",
            def.op.name()
        );
    }
}
