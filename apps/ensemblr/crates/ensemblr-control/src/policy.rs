//! The one decision (phase 12's §3.6, ADRs 0111 and 0270): whether a caller
//! may make a call, from its Origin, the arguments and what the daemon saw of
//! them. It answers in three layers, the first refusal winning:
//!
//! 1. The op isn't this caller's at all ([`withheld`]): the Bridge token's
//!    operations (ADRs 0124 and 0126), the shared memory's, the Concierge-only and
//!    withheld sets, role and depth, the chat tab, delegation, a review's
//!    review, and an automation run's five ops (ADR 0251).
//! 2. What the call names isn't this caller's ([`reach`]).
//! 3. Not now: Plan Mode (`ensemblr_policy::control::plan_denial`), AFK
//!    (`afk_denial`), then the Permission mode, with the always-confirm
//!    overlays: a peer, a named frontier model.
//!
//! A lasting refusal is told before a passing one, so an agent doesn't wait
//! for a mode to change only to be refused for good. [`listed`] cuts
//! `tools/list` with the first layer, so the list and the refusal can't
//! disagree.
//!
//! Every refusal is an envelope whose sentence ends with what to do instead,
//! naming tools as the caller holds them.

mod reach;

use ensemblr_core::PermissionMode;
use ensemblr_core::control::{Delegation, SpawnKind};
use ensemblr_policy::control::{OpFacts, afk_denial, plan_denial};
use ensemblr_policy::{Role, Spelling};

use crate::args::OpArgs;
use crate::args::conversation::{Args as Conversation, NEW_WORKTREE};
use crate::args::workspace::{Args as Workspace, MemoryScope};
use crate::audience::{Audience, AudienceKind, ConfirmKind, MemoryUse, Moment, Seen};
use crate::envelope::{Code, Envelope};
use crate::op::Op;
use crate::origin::{Origin, OriginKind};
use crate::table::{Access, Withheld};

pub use reach::{linked, reach};

/// Whether `origin` may call `args`' op now, with what it names as `seen` has
/// it. Returns what the user is asked before it runs, in order; none means
/// run it.
///
/// # Errors
///
/// The refusal of the first layer that has one: `denied-scope` or, for an
/// automation run's withheld op, AFK and Read only, `denied-permission`.
pub fn decide(
    origin: &Origin,
    args: &OpArgs,
    seen: &Seen,
) -> Result<&'static [ConfirmKind], Envelope> {
    let audience = Audience {
        concierge_tree: seen.concierge_tree,
        ..audience(origin)
    };
    let op = args.op();
    withheld(&audience, op, origin.spelling)?;
    everywhere(&audience, args)?;
    reach(origin, args, seen)?;
    now(
        role(audience.kind),
        op,
        seen.moment,
        facts(args, seen),
        origin.spelling,
    )
}

/// Refuses a save or a deletion for all repositories from a caller who
/// writes only its repository's memory.
///
/// # Errors
///
/// `denied-scope` saying what to do instead.
fn everywhere(audience: &Audience, args: &OpArgs) -> Result<(), Envelope> {
    let place = match args {
        OpArgs::Workspace(Workspace::SaveMemory(save)) => Some(save.place),
        OpArgs::Workspace(Workspace::DeleteMemory(delete)) => Some(delete.place),
        _ => None,
    };
    if place == Some(MemoryScope::All) && audience.memory < MemoryUse::Everywhere {
        return Err(Envelope::new(
            Code::DeniedScope,
            "Only a conversation the user opened saves for all repositories. Save it for this \
             repository, or report it.",
        ));
    }
    Ok(())
}

/// What the denials and the confirmations read of `args`, with what was seen
/// of them.
fn facts(args: &OpArgs, seen: &Seen) -> OpFacts {
    let start = match args {
        OpArgs::Conversation(Conversation::StartConversation(start)) => Some(start),
        _ => None,
    };
    OpFacts {
        peer: start.is_some_and(|start| start.peer == Some(true)),
        frontier_model: seen.frontier,
        target_planning: seen
            .sessions
            .first()
            .is_some_and(|session| session.planning),
        afk_wait: start
            .is_some_and(|start| start.afk_mode == Some(true) && start.wait == Some(true)),
        new_worktree: start
            .and_then(|start| start.worktree.as_deref())
            .is_some_and(|worktree| worktree.trim() == NEW_WORKTREE),
    }
}

/// The third layer: whether `op` may run at `moment` for a caller of `role`,
/// given `facts`, and what the user is asked first. Refusals name tools in
/// `spelling`.
///
/// # Errors
///
/// `denied-scope` for Plan Mode; `denied-permission` for AFK and Read only.
fn now(
    role: Role,
    op: Op,
    moment: Moment,
    facts: OpFacts,
    spelling: Spelling,
) -> Result<&'static [ConfirmKind], Envelope> {
    if moment.plan
        && let Some(refusal) = plan_denial(op.name(), role, &facts, spelling)
    {
        return Err(Envelope::new(Code::DeniedScope, refusal.message));
    }
    if moment.afk
        && let Some(refusal) = afk_denial(op.name(), &facts)
    {
        return Err(Envelope::new(Code::DeniedPermission, refusal.message));
    }
    let by_mode: &[ConfirmKind] = match (op.def().gate.access, moment.mode) {
        (Access::Read, _)
        | (Access::Write | Access::Plan | Access::Memory, PermissionMode::WorkspaceTrusted)
        | (Access::Plan | Access::Memory, PermissionMode::ApprovalRequired) => &[],
        (Access::Write, PermissionMode::ApprovalRequired)
        | (Access::Plan, PermissionMode::ReadOnly) => &[ConfirmKind::ControlWrite],
        (Access::Write | Access::Memory, PermissionMode::ReadOnly) => {
            return Err(Envelope::new(
                Code::DeniedPermission,
                format!(
                    "{} changes the workspace. {}",
                    named(op, spelling),
                    ensemblr_policy::reason::READ_ONLY
                ),
            ));
        }
        // The daemon confirms Concierge's settings calls by consuming the
        // Bridge's exact one-use permit (ADR 0126), without an app prompt.
        (Access::Settings, _) => &[ConfirmKind::AppSettings],
    };
    Ok(match (facts.peer, facts.frontier_model) {
        (true, true) => &[ConfirmKind::Peer, ConfirmKind::Frontier],
        (true, false) => &[ConfirmKind::Peer],
        (false, true) => &[ConfirmKind::Frontier],
        (false, false) => by_mode,
    })
}

/// Whether `tools/list` shows `op` to `audience`: it is an MCP tool and
/// isn't [`withheld`] from it.
#[must_use]
pub fn listed(audience: &Audience, op: Op) -> bool {
    op.def().tool.is_some() && withheld(audience, op, Spelling::Mcp).is_ok()
}

/// `origin`'s audience. A descendant
/// always delegates through Ensemblr; a review is a Session spawned as one.
#[must_use]
pub fn audience(origin: &Origin) -> Audience {
    let kind = match origin.kind {
        OriginKind::Session { .. } => match origin.role() {
            Role::Root => AudienceKind::Root,
            Role::Manager => AudienceKind::Manager,
            Role::Leaf => AudienceKind::Leaf,
        },
        OriginKind::Terminal { .. } => AudienceKind::Terminal,
        OriginKind::Concierge { .. } => AudienceKind::Concierge,
        OriginKind::Bridge => AudienceKind::Bridge,
        OriginKind::Automation { .. } => AudienceKind::Automation,
    };
    let session = matches!(origin.kind, OriginKind::Session { .. });
    Audience {
        kind,
        has_chat_tab: session && origin.has_chat_tab,
        delegation: if descends(kind) {
            Delegation::Ensemblr
        } else {
            origin.lineage.delegation
        },
        review: session && origin.lineage.spawn == Some(SpawnKind::Review),
        concierge_tree: false,
        memory: origin.memory,
    }
}

/// The role phase 11's Plan Mode denials read: a terminal, the Concierge,
/// the Bridge and an automation run act as roots.
const fn role(kind: AudienceKind) -> Role {
    match kind {
        AudienceKind::Root
        | AudienceKind::Terminal
        | AudienceKind::Concierge
        | AudienceKind::Bridge
        | AudienceKind::Automation => Role::Root,
        AudienceKind::Manager => Role::Manager,
        AudienceKind::Leaf => Role::Leaf,
    }
}

const fn descends(kind: AudienceKind) -> bool {
    matches!(kind, AudienceKind::Manager | AudienceKind::Leaf)
}

/// `op` as the caller holds it, in backticks: its tool in `spelling`, or
/// its name for an `/invoke`-only op.
fn named(op: Op, spelling: Spelling) -> String {
    let def = op.def();
    let name = def
        .tool
        .and_then(|tool| tool.strip_prefix("ensemblr_"))
        .map_or_else(|| def.name.to_owned(), |tool| spelling.tool(tool));
    format!("`{name}`")
}

/// The only ops an automation run may call (ADR 0251); every other answers
/// `denied-permission`.
pub const AUTOMATION_OPS: [Op; 5] = [
    Op::ListModels,
    Op::ListWorkspaces,
    Op::CreateWorkspace,
    Op::ListTabs,
    Op::StartConversation,
];

/// What an automation run is told for an op it may not call.
fn automation_refusal(op: Op, spelling: Spelling) -> Envelope {
    let allowed: Vec<&str> = AUTOMATION_OPS.iter().map(|op| op.name()).collect();
    Envelope::new(
        Code::DeniedPermission,
        format!(
            "{} isn't open to an automation run, which calls only {}. Say what you need in the \
             run's output instead.",
            named(op, spelling),
            allowed.join(", ")
        ),
    )
}

/// A withheld set, whether it holds an op back from an audience, and the
/// refusal.
type Rule = (Withheld, fn(&Audience) -> bool, &'static str);

/// Who each withheld set holds an op back from, and what they are told
/// (`{tool}` is the op as the caller holds it), in the order they are
/// checked.
const WITHHELD: [Rule; 9] = [
    (
        Withheld::BRIDGE,
        |audience| audience.kind != AudienceKind::Bridge,
        "{tool} is the Ensemblr Bridge's alone: only the token in Ensemblr's control file may \
         call it. Use the tools you were given instead.",
    ),
    (
        Withheld::NO_MEMORY,
        |audience| audience.memory == MemoryUse::Off,
        "{tool} isn't open here: this caller keeps no shared memory. Work from the workspace, \
         its files and its conversations instead.",
    ),
    (
        Withheld::NO_SAVE,
        |audience| audience.memory < MemoryUse::Repository,
        "{tool} isn't open to a review or an automation's run, which only recall. Put anything \
         worth keeping in your report.",
    ),
    (
        Withheld::WORKSPACE,
        |audience| audience.kind != AudienceKind::Concierge,
        "{tool} is the Concierge's alone. Work inside your own workspace, or say what you need \
         in your report.",
    ),
    (
        Withheld::CONCIERGE,
        |audience| audience.kind == AudienceKind::Concierge,
        "{tool} acts from inside a workspace's own conversation, so the Concierge doesn't hold \
         it. Start a conversation in that workspace and ask it there.",
    ),
    (
        Withheld::SUB,
        |audience| descends(audience.kind),
        "{tool} isn't open to a sub-agent. Report what you need to the agent that started you.",
    ),
    (
        Withheld::LEAF,
        |audience| audience.kind == AudienceKind::Leaf,
        "{tool} isn't open at the bottom of the delegation tree. Do the work yourself and \
         report to the agent that started you.",
    ),
    (
        Withheld::NO_TAB,
        |audience| !audience.has_chat_tab,
        "{tool} needs a chat tab, and this caller has none. Say it in your output instead.",
    ),
    (
        Withheld::NATIVE,
        |audience| audience.delegation == Delegation::Native,
        "This conversation delegates through its Harness's own sub-agents, so {tool} is \
         withheld. Use your Harness's sub-agent tool instead.",
    ),
];

/// A sub-agent in a tree a Concierge Task started may write to that Task
/// too: `message_concierge`'s `SUB` doesn't hold it back.
fn reports_up(audience: Audience, op: Op, set: Withheld) -> bool {
    op == Op::MessageConcierge && set == Withheld::SUB && audience.concierge_tree
}

/// The first layer: refuses `op` when it isn't `audience`'s at all, whatever
/// it names and whenever. The server asks it before it parses arguments, so a
/// withheld op never answers with an argument error. The refusal names tools
/// in `spelling`.
///
/// # Errors
///
/// `denied-permission` for an automation run, else `denied-scope`.
pub fn withheld(audience: &Audience, op: Op, spelling: Spelling) -> Result<(), Envelope> {
    if audience.kind == AudienceKind::Automation {
        return if AUTOMATION_OPS.contains(&op) {
            Ok(())
        } else {
            Err(automation_refusal(op, spelling))
        };
    }
    let refusal =
        if audience.kind == AudienceKind::Bridge && !op.def().withheld.has(Withheld::BRIDGE) {
            format!(
                "{} isn't open to the Ensemblr Bridge's token, which takes only the Bridge's own \
             ops. Mint a Concierge Task token and call it with that.",
                named(op, spelling)
            )
        } else if let Some((_, _, refusal)) = WITHHELD.iter().find(|(set, holds, _)| {
            op.def().withheld.has(*set) && holds(audience) && !reports_up(*audience, op, *set)
        }) {
            refusal.replace("{tool}", &named(op, spelling))
        } else if op == Op::StartReview && audience.review {
            "A review may not open a review. Finish this one and report what you found.".to_owned()
        } else {
            return Ok(());
        };
    Err(Envelope::new(Code::DeniedScope, refusal))
}

#[cfg(test)]
mod tests {
    use ensemblr_core::PermissionMode;
    use ensemblr_core::control::Delegation;
    use ensemblr_policy::control::OpFacts;
    use ensemblr_policy::{Role, Spelling};
    use serde_json::json;

    use super::{everywhere, listed, now, withheld};
    use crate::audience::{Audience, AudienceKind, ConfirmKind, MemoryUse, Moment};
    use crate::envelope::Code;
    use crate::op::Op;

    const ROOT: Audience = Audience {
        kind: AudienceKind::Root,
        has_chat_tab: true,
        delegation: Delegation::Ensemblr,
        review: false,
        concierge_tree: false,
        memory: MemoryUse::Off,
    };

    /// The code `audience` is refused `op` with, if it is.
    fn code(audience: Audience, op: Op) -> Option<Code> {
        withheld(&audience, op, Spelling::Mcp)
            .err()
            .map(|envelope| envelope.code)
    }

    #[test]
    fn the_bridge_is_refused_without_a_count_of_its_ops() {
        let bridge = Audience {
            kind: AudienceKind::Bridge,
            ..ROOT
        };
        let refused = withheld(&bridge, Op::ListModels, Spelling::Mcp).unwrap_err();
        assert_eq!(refused.code, Code::DeniedScope);
        let message = format!("{refused:?}");
        assert!(
            message.contains("takes only the Bridge's own ops"),
            "{message}"
        );
    }

    #[test]
    fn a_sub_agent_of_a_concierge_tree_may_write_to_its_task_alone() {
        let manager = Audience {
            kind: AudienceKind::Manager,
            ..ROOT
        };
        assert_eq!(code(manager, Op::MessageConcierge), Some(Code::DeniedScope));
        let reporting = Audience {
            concierge_tree: true,
            ..manager
        };
        assert!(listed(&reporting, Op::MessageConcierge));
        assert_eq!(
            code(reporting, Op::SetBranchName),
            Some(Code::DeniedScope),
            "only its message"
        );
    }

    #[test]
    fn every_sub_agent_holds_the_dock_and_its_scripts() {
        let terminal_ops = [
            Op::StartTerminal,
            Op::ListRunScripts,
            Op::StopTerminal,
            Op::WriteTerminal,
            Op::ReadTerminalOutput,
            Op::ListTerminals,
            Op::FocusDockTab,
        ];
        for kind in [
            AudienceKind::Root,
            AudienceKind::Manager,
            AudienceKind::Leaf,
        ] {
            let audience = Audience { kind, ..ROOT };
            for op in terminal_ops {
                assert!(listed(&audience, op), "{kind:?} {op:?}");
            }
        }
        assert!(!listed(&ROOT, Op::GetSessionBrief), "invoke-only");
    }

    #[test]
    fn a_review_may_not_open_a_review() {
        let review = Audience {
            review: true,
            ..ROOT
        };
        assert!(listed(&ROOT, Op::StartReview));
        assert!(!listed(&review, Op::StartReview));
    }

    #[test]
    fn a_memory_write_asks_nothing_and_read_only_and_plan_mode_refuse_it() {
        let at = |op, plan, afk, mode| {
            let moment = Moment { plan, afk, mode };
            now(Role::Root, op, moment, OpFacts::default(), Spelling::Mcp).map_err(|no| no.code)
        };
        let nothing: Result<&[ConfirmKind], Code> = Ok(&[]);
        for op in [Op::SaveMemory, Op::DeleteMemory] {
            for mode in [
                PermissionMode::WorkspaceTrusted,
                PermissionMode::ApprovalRequired,
            ] {
                assert_eq!(at(op, false, true, mode), nothing, "{op:?}");
            }
            assert_eq!(
                at(op, false, false, PermissionMode::ReadOnly),
                Err(Code::DeniedPermission)
            );
            assert_eq!(
                at(op, true, false, PermissionMode::WorkspaceTrusted),
                Err(Code::DeniedScope)
            );
        }
        for plan in [false, true] {
            assert_eq!(
                at(Op::RecallMemory, plan, false, PermissionMode::ReadOnly),
                nothing
            );
        }
    }

    #[test]
    fn only_the_users_own_conversation_writes_for_all_repositories() {
        let writes = |memory, place| {
            let args = crate::args::parse(Op::DeleteMemory, json!({"id": "a", "place": place}));
            let audience = Audience { memory, ..ROOT };
            args.and_then(|args| everywhere(&audience, &args))
                .map_err(|no| no.code)
        };
        assert_eq!(writes(MemoryUse::Everywhere, "all"), Ok(()));
        assert_eq!(writes(MemoryUse::Repository, "all"), Err(Code::DeniedScope));
        assert_eq!(writes(MemoryUse::Repository, "repository"), Ok(()));
    }

    #[test]
    fn the_memory_tools_follow_what_the_launch_settled() {
        let held = |memory| {
            [Op::SaveMemory, Op::RecallMemory, Op::DeleteMemory]
                .map(|op| listed(&Audience { memory, ..ROOT }, op))
        };
        assert_eq!(held(MemoryUse::Off), [false, false, false]);
        assert_eq!(held(MemoryUse::Recall), [false, true, false]);
        assert_eq!(held(MemoryUse::Repository), [true, true, true]);
        assert_eq!(held(MemoryUse::Everywhere), [true, true, true]);
    }
}
