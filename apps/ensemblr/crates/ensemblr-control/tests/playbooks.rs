//! What the model reads, held to the table (phase 12's §6, after Ensemblr
//! 0.2 ADR 0053): every tool a playbook, a description or the skill names
//! is in `TOOLS`; a playbook and a description name only tools their
//! audience holds; every `settings.toml` key the skill names is in the
//! schema; the plugin is a Claude Code plugin.
//!
//! Who holds what is worked out here from the table's `Withheld` sets, not
//! from `policy::listed`, so the texts are checked against the plan's sets
//! however the policy grows.

use std::collections::BTreeSet;
use std::path::Path;

use ensemblr_control::audience::{Audience, AudienceKind, MemoryUse};
use ensemblr_control::describe::{description, instructions};
use ensemblr_control::op::Op;
use ensemblr_control::plugin::FILES;
use ensemblr_control::table::{TOOLS, ToolDef, Withheld};
use ensemblr_core::control::Delegation;
use ensemblr_policy::Spelling;
use serde_json::Value;

fn audience(kind: AudienceKind) -> Audience {
    Audience {
        memory: MemoryUse::Off,
        kind,
        has_chat_tab: !matches!(kind, AudienceKind::Terminal | AudienceKind::Concierge),
        delegation: Delegation::Ensemblr,
        review: false,
        concierge_tree: false,
    }
}

/// Every audience a playbook is written for.
fn audiences() -> Vec<Audience> {
    let kinds = [
        AudienceKind::Root,
        AudienceKind::Manager,
        AudienceKind::Leaf,
        AudienceKind::Terminal,
        AudienceKind::Concierge,
    ];
    let mut all: Vec<Audience> = kinds.into_iter().map(audience).collect();
    let root = audience(AudienceKind::Root);
    all.push(Audience {
        delegation: Delegation::Native,
        ..root
    });
    all.push(Audience {
        review: true,
        ..root
    });
    all.push(Audience {
        review: true,
        delegation: Delegation::Native,
        ..root
    });
    all.push(Audience {
        memory: MemoryUse::Everywhere,
        ..root
    });
    all.push(Audience {
        memory: MemoryUse::Repository,
        ..audience(AudienceKind::Leaf)
    });
    all.push(Audience {
        memory: MemoryUse::Recall,
        review: true,
        ..root
    });
    all
}

/// Whether `audience` holds `def` as an MCP tool, by the plan's §2.4 sets.
fn holds(audience: Audience, def: &ToolDef) -> bool {
    let kind = audience.kind;
    let descendant = matches!(kind, AudienceKind::Manager | AudienceKind::Leaf);
    let concierge = kind == AudienceKind::Concierge;
    let native = kind == AudienceKind::Root && audience.delegation == Delegation::Native;
    let applies = [
        (Withheld::NO_MEMORY, audience.memory == MemoryUse::Off),
        (Withheld::NO_SAVE, audience.memory < MemoryUse::Repository),
        (Withheld::SUB, descendant),
        (Withheld::LEAF, kind == AudienceKind::Leaf),
        (Withheld::NO_TAB, !audience.has_chat_tab),
        (Withheld::WORKSPACE, !concierge),
        (Withheld::CONCIERGE, concierge),
        (Withheld::NATIVE, native),
    ];
    let withheld = applies
        .iter()
        .any(|(flag, applies)| *applies && def.withheld.has(*flag));
    // A review may not open a review.
    let reviews_a_review = audience.review && def.op == Op::StartReview;
    def.tool.is_some() && !withheld && !reviews_a_review
}

fn held(audience: Audience) -> BTreeSet<&'static str> {
    TOOLS
        .iter()
        .filter(|def| holds(audience, def))
        .filter_map(|def| def.tool)
        .collect()
}

/// Every control tool `text` names, spelled `ensemblr_<name>`; a
/// placeholder such as `ensemblr_<name>` names none.
fn named(text: &str) -> BTreeSet<String> {
    let text = text.replace("mcp__ensemblr__", "");
    let mut found = BTreeSet::new();
    for (at, _) in text.match_indices("ensemblr_") {
        let before = text[..at].chars().next_back();
        if before.is_some_and(|letter| letter.is_ascii_alphanumeric() || letter == '_') {
            continue;
        }
        let name: String = text[at..]
            .chars()
            .take_while(|letter| letter.is_ascii_lowercase() || *letter == '_')
            .collect();
        if name != "ensemblr_" {
            found.insert(name.trim_end_matches('_').to_owned());
        }
    }
    found
}

fn tools() -> BTreeSet<&'static str> {
    TOOLS.iter().filter_map(|def| def.tool).collect()
}

#[test]
fn every_tool_a_text_names_is_in_the_table() {
    let tools = tools();
    let mut texts: Vec<(String, String)> = audiences()
        .iter()
        .map(|audience| {
            (
                format!("{audience:?}"),
                instructions(audience, Spelling::Bare),
            )
        })
        .collect();
    texts.extend(
        Op::ALL
            .iter()
            .map(|op| (op.name().to_owned(), description(*op, Spelling::Bare))),
    );
    texts.extend(
        FILES
            .iter()
            .map(|(path, text)| ((*path).to_owned(), (*text).to_owned())),
    );
    for (what, text) in texts {
        for tool in named(&text) {
            assert!(tools.contains(tool.as_str()), "{what} names {tool}");
        }
    }
}

#[test]
fn the_skills_tool_reference_names_every_tool_someone_holds() {
    let reference = FILES
        .iter()
        .find(|(path, _)| *path == "skills/ensemblr/references/control-tools.md")
        .map_or("", |(_, text)| *text);
    let named = named(reference);
    for audience in audiences() {
        for tool in held(audience) {
            assert!(
                named.contains(tool),
                "control-tools.md never names {tool}, which {audience:?} holds"
            );
        }
    }
}

#[test]
fn no_playbook_names_a_tool_its_audience_is_withheld() {
    for audience in audiences() {
        let held = held(audience);
        let text = instructions(&audience, Spelling::Bare);
        assert!(!text.is_empty(), "{audience:?} has no playbook");
        assert!(!text.contains("{tool:"), "{audience:?}: {text}");
        for tool in named(&text) {
            assert!(
                held.contains(tool.as_str()),
                "{audience:?} is told of {tool}, which it doesn't hold"
            );
        }
    }
}

#[test]
fn a_description_names_only_tools_everyone_who_holds_it_holds() {
    for audience in audiences() {
        let held = held(audience);
        for def in TOOLS.iter().filter(|def| holds(audience, def)) {
            for tool in named(&description(def.op, Spelling::Bare)) {
                assert!(
                    held.contains(tool.as_str()),
                    "{audience:?}: {}'s description names {tool}",
                    def.name
                );
            }
        }
    }
}

#[test]
fn every_op_is_described_in_the_callers_spelling() {
    for op in Op::ALL {
        let bare = description(op, Spelling::Bare);
        let mcp = description(op, Spelling::Mcp);
        assert!(bare.len() > 40, "{} has no description", op.name());
        assert!(!bare.contains("{tool:") && !bare.contains('\n'), "{bare}");
        if bare.contains("`ensemblr_") {
            assert!(mcp.contains("`mcp__ensemblr__ensemblr_"), "{mcp}");
            assert!(!bare.contains("mcp__"), "{bare}");
        }
    }
}

#[test]
fn a_playbook_follows_the_role_and_the_spelling() {
    let root = audience(AudienceKind::Root);
    let orchestrator = instructions(&root, Spelling::Bare);
    assert!(orchestrator.contains("`ensemblr_start_conversation`"));
    assert!(orchestrator.contains("`ensemblr_start_review`"));
    let spelled = instructions(&root, Spelling::Mcp);
    assert!(spelled.contains("`mcp__ensemblr__ensemblr_start_conversation`"));
    let native = instructions(
        &Audience {
            delegation: Delegation::Native,
            ..root
        },
        Spelling::Bare,
    );
    assert!(native.contains("`Agent`"));
    let review = instructions(
        &Audience {
            review: true,
            ..root
        },
        Spelling::Bare,
    );
    assert!(review.contains("can't open a review"));
    for kind in [AudienceKind::Manager, AudienceKind::Leaf] {
        assert!(instructions(&audience(kind), Spelling::Bare).contains("`Open questions`"));
    }
    let terminal = instructions(&audience(AudienceKind::Terminal), Spelling::Bare);
    assert!(terminal.contains("explicit `model`"));
}

/// The schema of `.ensemblr/settings.toml`, as phase 4 copied it.
fn schema() -> Value {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../schemas/settings.schema.json");
    let text = std::fs::read_to_string(&path).unwrap_or_else(|error| panic!("{error}"));
    serde_json::from_str(&text).unwrap_or_else(|error| panic!("{error}"))
}

/// `node` with `$ref`s followed into `root`'s `$defs`.
fn deref<'a>(root: &'a Value, node: &'a Value) -> &'a Value {
    node.get("$ref")
        .and_then(Value::as_str)
        .and_then(|reference| reference.strip_prefix("#/$defs/"))
        .and_then(|name| root["$defs"].get(name))
        .unwrap_or(node)
}

/// Whether `path` (`scripts.run.<name>.command`) is a key of `node`.
fn resolves(root: &Value, node: &Value, path: &[&str]) -> bool {
    let node = deref(root, node);
    let Some((first, rest)) = path.split_first() else {
        return true;
    };
    let branches = ["oneOf", "anyOf"]
        .iter()
        .filter_map(|key| node.get(*key).and_then(Value::as_array))
        .flatten();
    let next = if *first == "<name>" {
        node.get("additionalProperties")
            .filter(|next| next.is_object())
    } else {
        node.get("properties")
            .and_then(|properties| properties.get(*first))
    };
    next.is_some_and(|next| resolves(root, next, rest))
        || branches
            .into_iter()
            .any(|branch| resolves(root, branch, path))
}

/// The `settings.toml` keys `text` names: each inline code span that is a
/// dotted path, or a `[table]` header, starting at one of the schema's
/// top-level keys. Fenced blocks are examples and left out.
fn keys(text: &str, top: &BTreeSet<String>) -> Vec<String> {
    let prose: String = text.split("```").step_by(2).collect::<Vec<_>>().join("\n");
    prose
        .split('`')
        .skip(1)
        .step_by(2)
        .map(|span| span.trim_start_matches('[').trim_end_matches(']'))
        .filter(|span| {
            !span.is_empty()
                && span.split('.').all(|part| {
                    part == "<name>" || part.chars().all(|c| c.is_ascii_lowercase() || c == '_')
                })
        })
        .filter(|span| {
            span.split('.')
                .next()
                .is_some_and(|first| top.contains(first))
        })
        .map(str::to_owned)
        .collect()
}

#[test]
fn every_settings_key_the_skill_names_is_in_the_schema() {
    let schema = schema();
    let top: BTreeSet<String> = schema["properties"]
        .as_object()
        .map(|properties| properties.keys().cloned().collect())
        .unwrap_or_default();
    let mut checked = 0;
    for (path, text) in FILES {
        for key in keys(text, &top) {
            let parts: Vec<&str> = key.split('.').collect();
            assert!(resolves(&schema, &schema, &parts), "{path} names `{key}`");
            checked += 1;
        }
    }
    assert!(checked >= 30, "the settings reference names {checked} keys");
}

#[test]
fn the_plugin_is_a_claude_code_plugin_with_one_skill() {
    let paths: BTreeSet<&str> = FILES.iter().map(|(path, _)| *path).collect();
    assert_eq!(paths.len(), FILES.len(), "a path twice");
    for path in &paths {
        assert!(
            !path.starts_with('/') && !path.split('/').any(|part| part == ".."),
            "{path}"
        );
    }
    let manifest = FILES
        .iter()
        .find(|(path, _)| *path == ".claude-plugin/plugin.json")
        .map(|(_, text)| serde_json::from_str::<Value>(text).ok());
    assert_eq!(
        manifest
            .flatten()
            .and_then(|manifest| manifest["name"].as_str().map(str::to_owned)),
        Some("ensemblr".to_owned())
    );
    let skill = FILES
        .iter()
        .find(|(path, _)| *path == "skills/ensemblr/SKILL.md")
        .map_or("", |(_, text)| *text);
    let front = skill
        .strip_prefix("---\n")
        .and_then(|rest| rest.split_once("\n---\n"))
        .map_or("", |(front, _)| front);
    assert!(
        front.lines().any(|line| line == "name: ensemblr"),
        "{front}"
    );
    assert!(front.lines().any(|line| line.starts_with("description: ")));
    for reference in ["control-tools", "settings-toml", "workspaces-and-git"] {
        let path = format!("skills/ensemblr/references/{reference}.md");
        assert!(paths.contains(path.as_str()), "{path}");
        assert!(skill.contains(&format!("`references/{reference}.md`")));
    }
}

#[test]
fn every_delegating_audience_reads_the_model_selection_guidance() {
    for audience in audiences().into_iter().filter(|audience| {
        matches!(
            audience.kind,
            AudienceKind::Root | AudienceKind::Manager | AudienceKind::Terminal
        )
    }) {
        for spelling in [Spelling::Bare, Spelling::Mcp] {
            let text = instructions(&audience, spelling);
            for rule in [
                "Before delegating, call",
                "Prefer a model tagged for the sub-agent's advisory role",
                "preferences, not restrictions",
                "Choose thinking separately for each task",
                "Do not default every sub-agent to your own model",
            ] {
                assert!(text.contains(rule), "{audience:?}: missing {rule}");
            }
        }
    }
}

#[test]
fn merge_worktree_warns_in_both_tool_spellings() {
    const WARNING: &str = "deletes any files git ignores there, except the shared .context";
    for spelling in [Spelling::Bare, Spelling::Mcp] {
        assert!(description(Op::MergeWorktree, spelling).contains(WARNING));
        let text = instructions(&audience(AudienceKind::Root), spelling);
        assert!(text.contains(WARNING), "{spelling:?}");
    }
    let (_, skill) = FILES
        .iter()
        .find(|(path, _)| path.ends_with("workspaces-and-git.md"))
        .expect("the skill ships the reference");
    assert!(skill.contains(WARNING));
}

#[test]
fn the_git_rule_lets_afk_bring_in_the_base_whenever_the_branch_is_behind() {
    const RULE: &str = "may rebase the Workspace's branch onto its base whenever it is behind, \
                        with or without a conflict or an open request, and push it with `git push \
                        --force-with-lease`. A branch that carries another repository's commits \
                        gets the base merged in instead, and no forced push.";
    let text = instructions(&audience(AudienceKind::Root), Spelling::Bare);
    let (_, skill) = FILES
        .iter()
        .find(|(path, _)| path.ends_with("workspaces-and-git.md"))
        .expect("the skill ships the reference");
    for said in [text.as_str(), *skill] {
        assert!(said.contains(RULE), "{said}");
    }
    assert!(text.contains("unless the user asked for exactly that."));
}

#[test]
fn a_playbook_says_which_memory_its_caller_has() {
    let with = |memory| {
        instructions(
            &Audience {
                memory,
                ..audience(AudienceKind::Root)
            },
            Spelling::Bare,
        )
    };
    let native = "Claude Code's memory folder (`~/.claude/projects/<project>/memory/`) is the \
                  exception: a memory saved there asks no one, AFK on or off.";

    let off = with(MemoryUse::Off);
    assert!(off.contains(&format!("is refused. {native}\n")), "{off}");
    assert!(!off.contains("## Memory"));
    assert!(!off.contains("{native_memory}"));
    for memory in [
        MemoryUse::Recall,
        MemoryUse::Repository,
        MemoryUse::Everywhere,
    ] {
        let text = with(memory);
        assert!(!text.contains("memory folder"), "{memory:?}");
        assert!(!text.contains("{native_memory}"), "{memory:?}");
        assert!(text.contains("## Memory"), "{memory:?}");
        assert_eq!(
            text.contains("ensemblr_save_memory"),
            memory != MemoryUse::Recall,
            "{memory:?}"
        );
        assert_eq!(
            text.contains("You can't save."),
            memory == MemoryUse::Recall,
            "{memory:?}"
        );
    }
}

/// A root may end its turn on a background command, which starts the next one.
/// A sub-agent's ended turn is its report, so it waits instead.
#[test]
fn each_audience_is_told_how_to_wait_for_a_command() {
    const ROOT: &str = "a new turn starts with its notice";
    const SUB_AGENT: &str = "Run a command you have to wait for in the foreground.";
    for audience in audiences() {
        let text = instructions(&audience, Spelling::Bare);
        let root = audience.kind == AudienceKind::Root;
        let descendant = matches!(audience.kind, AudienceKind::Manager | AudienceKind::Leaf);
        assert_eq!(text.contains(ROOT), root, "{audience:?}");
        assert_eq!(text.contains(SUB_AGENT), descendant, "{audience:?}");
        assert_eq!(
            text.contains("Don't end your turn to wait for it"),
            descendant,
            "{audience:?}"
        );
    }
}
