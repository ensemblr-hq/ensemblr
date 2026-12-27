//! The per-turn preamble: the only channel that tells an agent its modes,
//! since a Harness's system prompt is fixed when it starts and the modes
//! move per turn (Ensemblr 0.2 ADR 0057, 0060). The daemon gathers
//! [`BriefFacts`] for each turn it starts and wraps the user's prompt in
//! [`preamble`]'s blocks with [`compose_turn`].
//!
//! The blocks, each `None` when it has nothing to say, in this order:
//!
//! - [`plan_block`]: read and plan, then submit the whole plan with
//!   `exit_plan_mode`, or give the whole plan in the final message if the
//!   control tool is unavailable. A planning investigator reports to its
//!   parent.
//! - [`approved_block`]: the user approved the plan at its path; implement
//!   it. Once, on the turn Approve starts.
//! - [`refinement_block`]: revise, then submit the whole plan again.
//! - [`afk_block`]: the directive, and [`delivery_block`], the delivery
//!   loop (the plan's §1.3), written fresh in `brief/*.md` and rendered
//!   per role and delegation mechanism, `{tool:x}` in the caller's
//!   [`crate::Spelling`].
//! - [`fork_block`]: the repository to act on in a fork, and that commits
//!   carried from another one are merged, never rewritten (ADR 0272). Every
//!   turn it holds, after the blocks that say to rebase.
//! - [`linked_block`]: read-only references, not copies, not a new
//!   working directory, no permission to edit.
//! - [`worktree_block`]: where a Session works among a Workspace's Child
//!   worktrees (ADR 0205, 0206): a child's own block, and a root's line
//!   when its children changed and note after a merge back.
//! - [`continued_block`]: Continue moved the Workspace onto a successor
//!   branch after its pull or merge request merged (ADR 0243). Once per
//!   Session.
//! - [`branch_block`]: the worktree's `HEAD` is on another branch than the
//!   Workspace's, which Ensemblr doesn't follow (ADR 0243). Every turn it
//!   holds.
//! - [`restored_block`]: the user restored the workspace's files to
//!   before turn N. Until a plain turn has carried it.
//!
//! [`on_request_block`] goes after them, from the daemon, when the user
//! set `app.models.delegationInitiative` to `on-request`: a root that
//! isn't AFK delegates only when the user asks.
//!
//! [`switched_block`] is the one block sent mid-turn: Plan Mode's or AFK's
//! blocks when the user switches that mode on while a turn runs, which
//! the daemon steers into the turn.
//!
//! A brief that can't be built is sent empty: enforcement never depends on
//! it (Ensemblr 0.2 ADR 0044 §2).

use std::path::{Path, PathBuf};

use ensemblr_core::forge::Forge;
use ensemblr_core::modes::SessionModes;
use ensemblr_core::plan::{PlanRecord, PlanState};

pub use self::branch::{BranchMismatch, ContinuedBrief, branch_block, continued_block};
pub use self::fork::{ForkBrief, Upstream, fork_block};
use crate::gate::{Role, Spelling};

mod branch;
mod fork;

/// How a root delegates (phase 12): through Ensemblr's control layer, or
/// the Harness's own sub-agents. The delivery loop names the tools each
/// holds.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub enum Mechanism {
    /// Ensemblr's `start_conversation` and `wait_for_agents`.
    Ensemblr,
    /// The Harness's own sub-agents: a Claude Code root's when the user
    /// picked them (`app.providers.claudeSubagentMode`, pinned at open).
    #[default]
    Native,
}

/// What a turn's preamble is made from.
#[derive(Debug, Clone, Copy)]
pub struct BriefFacts<'a> {
    /// The Session's modes now.
    pub modes: SessionModes,
    /// Its role.
    pub role: Role,
    /// How it spells the control tools.
    pub spelling: Spelling,
    /// How it delegates.
    pub mechanism: Mechanism,
    /// Its plan, if it has submitted one: refining asks for the whole plan
    /// again.
    pub plan: Option<&'a PlanRecord>,
    /// The plan the user approved for this turn, by its path in the
    /// worktree: once, on the turn Approve starts.
    pub approved: Option<&'a str>,
    /// Its linked directories.
    pub linked: &'a [PathBuf],
    /// The turn the user restored the files to before, on every turn until a
    /// plain one has carried it: a slash command leads its turn, so the
    /// note stays pending past it.
    pub restored: Option<u32>,
    /// Where it works among the Workspace's worktrees.
    pub worktree: WorktreeBrief<'a>,
    /// The forge its Workspace's Project is on, when it has one. It words
    /// the delivery loop's commands and the change request's name: pull
    /// request or merge request.
    pub forge: Option<Forge>,
    /// Its fork's repositories and the commits it carries.
    pub fork: ForkBrief<'a>,
    /// Continue moved its Workspace onto a successor branch, and this
    /// Session hasn't been told.
    pub continued: Option<ContinuedBrief<'a>>,
    /// Its worktree's `HEAD` is on another branch than the Workspace's.
    pub mismatch: Option<BranchMismatch<'a>>,
}

/// The Child worktree a Session works in (ADR 0206).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ChildBrief<'a> {
    /// The child's name.
    pub name: &'a str,
    /// Its folder.
    pub folder: &'a Path,
    /// Its branch.
    pub branch: &'a str,
    /// The root's branch, which its work merges into.
    pub root_branch: &'a str,
}

/// A child merged back since a root Session's last turn.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MergedBrief<'a> {
    /// The child's name.
    pub name: &'a str,
    /// The files that changed under it; empty when not known.
    pub files: &'a [String],
}

/// What a turn's preamble says about worktrees.
#[derive(Debug, Clone, Copy, Default)]
pub struct WorktreeBrief<'a> {
    /// The child the Session works in; `None` is the root worktree.
    pub child: Option<ChildBrief<'a>>,
    /// A root's: the names of its live children, when they changed since
    /// its last turn; `None` when they didn't.
    pub live_children: Option<&'a [String]>,
    /// A root's: the children merged back since its last turn.
    pub merged: &'a [MergedBrief<'a>],
}

/// The most files a merge note names.
const MERGED_FILES_SHOWN: usize = 20;

const PLAN: &str = include_str!("brief/plan.md");
const PLAN_INVESTIGATOR: &str = include_str!("brief/plan-investigator.md");
const AFK: &str = include_str!("brief/afk.md");
const DELIVERY: &str = include_str!("brief/delivery.md");
const CHECKS_GITHUB: &str = include_str!("brief/delivery-checks-github.md");
const CHECKS_GITLAB: &str = include_str!("brief/delivery-checks-gitlab.md");
const DELEGATION_ENSEMBLR: &str = include_str!("brief/delegation-ensemblr.md");
const DELEGATION_NATIVE: &str = include_str!("brief/delegation-native.md");
const DELIVERY_SUB_AGENT: &str = include_str!("brief/delivery-sub-agent.md");
const ON_REQUEST: &str = include_str!("brief/on-request.md");

/// What opens the preamble in the text a Harness is sent.
pub const OPEN: &str = "<ensemblr-context>\nFrom Ensemblr, the app this conversation runs in, \
                        for this turn; the user's message, if any, follows it.";

/// What closes it.
pub const CLOSE: &str = "</ensemblr-context>";

/// `text` with each `{tool:x}` as `spelling` holds the control tool `x`,
/// its trailing newline gone. Phase 12's playbooks and tool descriptions
/// render through it too.
#[must_use]
pub fn render(text: &str, spelling: Spelling) -> String {
    let mut rendered = String::with_capacity(text.len() + 64);
    let mut rest = text;
    while let Some((before, after)) = rest.split_once("{tool:") {
        let Some((tool, next)) = after.split_once('}') else {
            break;
        };
        rendered.push_str(before);
        rendered.push_str(&spelling.tool(tool));
        rest = next;
    }
    rendered.push_str(rest);
    rendered.truncate(rendered.trim_end().len());
    rendered
}

/// Plan Mode's block: a root's, or a planning investigator's.
#[must_use]
pub fn plan_block(facts: &BriefFacts<'_>) -> Option<String> {
    facts.modes.normalized().plan.then(|| match facts.role {
        Role::Root => render(PLAN, facts.spelling),
        Role::Manager | Role::Leaf => render(PLAN_INVESTIGATOR, facts.spelling),
    })
}

/// The approved plan's block, on the turn Approve starts, or the next one
/// when that couldn't start; never while Plan Mode is on again, whose block
/// says the opposite.
#[must_use]
pub fn approved_block(facts: &BriefFacts<'_>) -> Option<String> {
    let planning = facts.modes.normalized().plan;
    facts.approved.filter(|_| !planning).map(|path| {
        format!(
            "The user approved the plan in `{path}`, and Plan Mode is off: implement it now. \
             Where you have to depart from the plan, say where and why in your final message."
        )
    })
}

/// The refinement's block, while a planning root's plan is being refined.
#[must_use]
pub fn refinement_block(facts: &BriefFacts<'_>) -> Option<String> {
    let plan = facts.plan?;
    let refining = facts.modes.normalized().plan
        && facts.role == Role::Root
        && plan.state == PlanState::Refining;
    refining.then(|| {
        format!(
            "The user sent your plan in `{}` (revision {}) back for changes; their message \
             follows. Revise the plan, then submit the whole revised plan again, the same way as \
             before, rather than answering in prose: only a submitted plan reaches their review.",
            plan.path, plan.revision
        )
    })
}

/// AFK's directive.
#[must_use]
pub fn afk_block(facts: &BriefFacts<'_>) -> Option<String> {
    let noun = match facts.forge {
        Some(Forge::Github) => "pull request",
        Some(Forge::Gitlab) => "merge request",
        None => "pull request or merge request",
    };
    facts
        .modes
        .normalized()
        .afk
        .then(|| render(&AFK.replace("{change}", noun), facts.spelling))
}

/// AFK's delivery loop: a root's on its delegation mechanism, or a
/// sub-agent's body (no loop, no sizing, no pull request).
#[must_use]
pub fn delivery_block(facts: &BriefFacts<'_>) -> Option<String> {
    facts.modes.normalized().afk.then(|| match facts.role {
        Role::Root => {
            let delegation = match facts.mechanism {
                Mechanism::Ensemblr => DELEGATION_ENSEMBLR,
                Mechanism::Native => DELEGATION_NATIVE,
            };
            let (noun, checks) = match facts.forge {
                Some(Forge::Gitlab) => ("merge request", CHECKS_GITLAB),
                Some(Forge::Github) | None => ("pull request", CHECKS_GITHUB),
            };
            let text = DELIVERY
                .replace("{checks}", checks.trim_end())
                .replace("{delegation}", delegation.trim_end())
                .replace("{change}", noun);
            render(&text, facts.spelling)
        }
        Role::Manager | Role::Leaf => render(DELIVERY_SUB_AGENT, facts.spelling),
    })
}

/// Agents delegate "When asked" (`app.models.delegationInitiative`): a root works
/// alone until the user asks it to delegate. Advisory: a spawn the user
/// asked for and one the agent chose look the same to the gate. `None`
/// for a sub-agent, whose spawns its role bounds already, and under AFK,
/// where nobody is there to ask.
#[must_use]
pub fn on_request_block(facts: &BriefFacts<'_>) -> Option<String> {
    (facts.role == Role::Root && !facts.modes.normalized().afk).then(|| {
        let how = match facts.mechanism {
            Mechanism::Ensemblr => "don't call `{tool:start_conversation}`",
            Mechanism::Native => "don't use your Harness's own sub-agent tool",
        };
        render(&ON_REQUEST.replace("{how}", how), facts.spelling)
    })
}

/// What a turn that runs is told when the user switches Plan Mode or AFK
/// on during it: the blocks of the modes on now, after a line saying they
/// hold from here on. The preamble rides only on a turn's start, so a run
/// the user left mid-turn would otherwise finish without them. `None` with
/// both off.
#[must_use]
pub fn switched_block(facts: &BriefFacts<'_>) -> Option<String> {
    if !facts.modes.plan && !facts.modes.afk {
        return None;
    }
    let blocks: Vec<String> = [plan_block, afk_block, delivery_block, fork_block]
        .iter()
        .filter_map(|block| block(facts))
        .collect();
    (!blocks.is_empty()).then(|| format!("{SWITCHED}\n\n{}", blocks.join("\n\n")))
}

/// What opens [`switched_block`].
const SWITCHED: &str = "The user switched this mode on while you were working. It holds from \
                        now on, for the work in hand, not only for their next message.";

/// The linked directories' block, every turn while there are some.
#[must_use]
pub fn linked_block(facts: &BriefFacts<'_>) -> Option<String> {
    (!facts.linked.is_empty()).then(|| {
        let dirs: Vec<String> = facts
            .linked
            .iter()
            .map(|dir| format!("`{}`", dir.display()))
            .collect();
        format!(
            "Linked directories, read-only references (not copies, not a new working directory, \
             and no permission to edit): {}. Read them as you need, but don't change anything \
             under them, with any tool.",
            dirs.join(", ")
        )
    })
}

/// Where the Session works: a child's block (its name, folder and branch,
/// where its work goes, and what it must not do), or for a root its line
/// about the live children when they changed and a note per child merged
/// back since its last turn.
#[must_use]
pub fn worktree_block(facts: &BriefFacts<'_>) -> Option<String> {
    let brief = &facts.worktree;
    if let Some(child) = &brief.child {
        return Some(child_block(child));
    }
    if facts.role != Role::Root {
        return None;
    }
    let mut lines = Vec::new();
    if let Some(names) = brief.live_children {
        lines.push(if names.is_empty() {
            "You have no live child worktrees now.".to_owned()
        } else {
            let named: Vec<String> = names.iter().map(|name| format!("`{name}`")).collect();
            format!("Your live child worktrees now: {}.", named.join(", "))
        });
    }
    lines.extend(brief.merged.iter().map(merged_note));
    (!lines.is_empty()).then(|| lines.join("\n"))
}

/// A child's block.
fn child_block(child: &ChildBrief<'_>) -> String {
    format!(
        "You work in the child worktree `{name}` at `{folder}`, on branch `{branch}`. Your work \
         merges into `{root}` when your orchestrator merges it. Never push, open a pull request \
         or touch the Base branch. You write only here and in `.context/`, which is a link to the \
         Workspace's `.context/`, shared with the root and every other child: name your files so \
         they can't collide with theirs. A write anywhere else in the root or in another child is \
         refused, so report what should change there and your orchestrator makes it. Commit your \
         work before you report. Merge `{root}` into your branch only when you are asked to \
         resolve a conflict.",
        name = child.name,
        folder = child.folder.display(),
        branch = child.branch,
        root = child.root_branch,
    )
}

/// The note after `merged` went back into the root.
fn merged_note(merged: &MergedBrief<'_>) -> String {
    let name = merged.name;
    if merged.files.is_empty() {
        return format!(
            "The child worktree `{name}` was merged back into your branch. Re-run your checks \
             before you merge the next one."
        );
    }
    let shown: Vec<String> = merged
        .files
        .iter()
        .take(MERGED_FILES_SHOWN)
        .map(|file| format!("`{file}`"))
        .collect();
    let more = merged.files.len().saturating_sub(MERGED_FILES_SHOWN);
    let tail = if more > 0 {
        format!(" and {more} more")
    } else {
        String::new()
    };
    format!(
        "The child worktree `{name}` was merged back into your branch. Files that changed: \
         {}{tail}. Re-run your checks before you merge the next one.",
        shown.join(", ")
    )
}

/// A restore's note. It may be said again after turns that changed files
/// since the restore, so it claims nothing about what is in the tree now.
#[must_use]
pub fn restored_block(facts: &BriefFacts<'_>) -> Option<String> {
    facts.restored.map(|turn| {
        format!(
            "The user restored the workspace's files to how they were before turn {turn}. \
             Changes made between that turn and the restore may be gone. Check the files before \
             you rely on earlier messages."
        )
    })
}

/// The preamble of a turn with `facts`: every block that has something to
/// say, in the order of this module's doc, or `None` when none has.
#[must_use]
pub fn preamble(facts: &BriefFacts<'_>) -> Option<String> {
    let blocks: [fn(&BriefFacts<'_>) -> Option<String>; 11] = [
        plan_block,
        approved_block,
        refinement_block,
        afk_block,
        delivery_block,
        fork_block,
        linked_block,
        worktree_block,
        continued_block,
        branch_block,
        restored_block,
    ];
    let said: Vec<String> = blocks.iter().filter_map(|block| block(facts)).collect();
    (!said.is_empty()).then(|| said.join("\n\n"))
}

/// What the Harness is sent for a turn: `prompt` (the message the user
/// sent, composed with its attachments) after the preamble, which
/// [`OPEN`] and [`CLOSE`] set apart. Without one it is `prompt`, byte for
/// byte; with a blank prompt (Approve with no draft) it is the preamble.
#[must_use]
pub fn compose_turn(preamble: Option<&str>, prompt: &str) -> String {
    let Some(preamble) = preamble
        .map(str::trim)
        .filter(|preamble| !preamble.is_empty())
    else {
        return prompt.to_owned();
    };
    let context = format!("{OPEN}\n\n{preamble}\n{CLOSE}");
    if prompt.trim().is_empty() {
        context
    } else {
        format!("{context}\n\n{prompt}")
    }
}

#[cfg(test)]
mod tests {
    use super::{CLOSE, OPEN, compose_turn};

    #[test]
    fn a_turn_without_a_preamble_is_its_prompt() {
        assert_eq!(compose_turn(None, "fix it"), "fix it");
        assert_eq!(compose_turn(Some("  "), "fix it"), "fix it");
        let turn = compose_turn(Some("Plan Mode is on."), "fix it");
        assert!(turn.starts_with(OPEN));
        assert!(turn.ends_with(&format!("{CLOSE}\n\nfix it")));
        assert!(compose_turn(Some("Plan Mode is on."), "").ends_with(CLOSE));
    }
}
