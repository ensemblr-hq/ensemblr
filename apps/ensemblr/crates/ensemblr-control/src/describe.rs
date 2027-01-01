//! What the model reads (phase 12's §6; Builder C): each tool's
//! description and the MCP `instructions` (the role playbook), written
//! fresh in `playbook/*.md` (ADR 0103) and rendered with the caller's
//! spelling, so a note names the tool the caller holds.
//!
//! A description is its op's section of `playbook/tools.md`, its lines
//! joined into one paragraph. A playbook is put together per audience: the
//! Session's introduction, its role (Orchestrator, a root that delegates
//! through its Harness, a review, Manager, Leaf, a Workspace
//! terminal, the Concierge), the parts only the roots hold (reviews and
//! Linear writes), and what every Workspace agent shares. Each part names only tools
//! its audience holds; `tests/playbooks.rs` holds them to the table.

use std::sync::OnceLock;

use ensemblr_core::control::Delegation;
use ensemblr_policy::Spelling;
use ensemblr_policy::brief::render;

use crate::audience::{Audience, AudienceKind, MemoryUse};
use crate::op::Op;

const DESCRIPTIONS: &str = include_str!("playbook/tools.md");
const INTRO: &str = include_str!("playbook/intro.md");
const ORCHESTRATOR: &str = include_str!("playbook/orchestrator.md");
const NATIVE_ROOT: &str = include_str!("playbook/native_root.md");
const REVIEW: &str = include_str!("playbook/review.md");
const REVIEW_TOOL: &str = include_str!("playbook/review_tool.md");
const MANAGER: &str = include_str!("playbook/manager.md");
const MODEL_SELECTION: &str = include_str!("playbook/model_selection.md");
const LEAF: &str = include_str!("playbook/leaf.md");
const SUB_AGENT: &str = include_str!("playbook/sub_agent.md");
const TERMINAL: &str = include_str!("playbook/terminal.md");
const CONCIERGE: &str = include_str!("playbook/concierge.md");
const KANEO_WRITES: &str = include_str!("playbook/kaneo_writes.md");
const LINEAR_WRITES: &str = include_str!("playbook/linear_writes.md");
const WAITING: &str = include_str!("playbook/waiting.md");
const WORKSPACE: &str = include_str!("playbook/workspace.md");
const MEMORY: &str = include_str!("playbook/memory.md");
const MEMORY_RECALL: &str = include_str!("playbook/memory_recall.md");

/// What stands where `workspace.md` says `{native_memory}` for a caller whose
/// Harness keeps its own memory.
const NATIVE_MEMORY: &str = " Claude Code's memory folder (`~/.claude/projects/<project>/memory/`) \
     is the exception: a memory saved there asks no one, AFK on or off.";

/// `op`'s description for a caller who spells the tools `spelling`.
#[must_use]
pub fn description(op: Op, spelling: Spelling) -> String {
    let template = templates().get(op as usize).map_or("", String::as_str);
    render(template, spelling)
}

/// The playbook `audience` gets at `initialize` and at open; empty for a
/// Bridge.
#[must_use]
pub fn instructions(audience: &Audience, spelling: Spelling) -> String {
    let text = parts(*audience)
        .iter()
        .map(|part| part.trim_end())
        .collect::<Vec<_>>()
        .join("\n\n");
    let native = if audience.memory == MemoryUse::Off {
        NATIVE_MEMORY
    } else {
        ""
    };
    render(&text.replace("{native_memory}", native), spelling)
}

/// Every op's description template, by `Op as usize`, read once.
fn templates() -> &'static [String] {
    static TEMPLATES: OnceLock<Vec<String>> = OnceLock::new();
    TEMPLATES.get_or_init(|| Op::ALL.iter().map(|op| section(op.name())).collect())
}

/// The section of `playbook/tools.md` under `## <name>`, its lines joined:
/// empty when there is none (the playbook test fails on that).
fn section(name: &str) -> String {
    let heading = format!("\n## {name}\n");
    let body = DESCRIPTIONS
        .split_once(heading.as_str())
        .and_then(|(_, rest)| rest.split("\n## ").next())
        .unwrap_or_default();
    body.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// The parts of `audience`'s playbook, in order. The Bridge token and an
/// automation run's call `/invoke` and read no playbook, so theirs is empty.
fn parts(audience: Audience) -> Vec<&'static str> {
    let kind = audience.kind;
    let root = kind == AudienceKind::Root;
    let ensemblr = audience.delegation == Delegation::Ensemblr;
    let reaches_roots = root || kind == AudienceKind::Terminal;
    let role: &[&'static str] = match kind {
        AudienceKind::Concierge => return vec![CONCIERGE],
        AudienceKind::Bridge | AudienceKind::Automation => return Vec::new(),
        AudienceKind::Terminal => &[TERMINAL],
        AudienceKind::Root if ensemblr => &[INTRO, ORCHESTRATOR, WAITING],
        AudienceKind::Root => &[INTRO, NATIVE_ROOT, WAITING],
        AudienceKind::Manager => &[INTRO, MANAGER, SUB_AGENT],
        AudienceKind::Leaf => &[INTRO, LEAF, SUB_AGENT],
    };
    let extras = [
        (
            matches!(
                kind,
                AudienceKind::Root | AudienceKind::Manager | AudienceKind::Terminal
            ),
            MODEL_SELECTION,
        ),
        (root && audience.review, REVIEW),
        (
            (root && ensemblr && !audience.review) || kind == AudienceKind::Terminal,
            REVIEW_TOOL,
        ),
        (reaches_roots, LINEAR_WRITES),
        (reaches_roots, KANEO_WRITES),
        (true, WORKSPACE),
        (audience.memory >= MemoryUse::Repository, MEMORY),
        (audience.memory == MemoryUse::Recall, MEMORY_RECALL),
    ];
    role.iter()
        .copied()
        .chain(extras.iter().filter(|(on, _)| *on).map(|(_, part)| *part))
        .collect()
}
