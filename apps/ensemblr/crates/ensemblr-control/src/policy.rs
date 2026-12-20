//! The one decision (phase 12's §3.6, ADR 0111; Builder B): `decide` folds
//! the table's row, the [`Audience`] and, at dispatch, the [`Moment`] into
//! one [`Verdict`], and `listed` cuts `tools/list` from the same answer, so
//! the list and the refusal can't disagree. The order is the plan's: the
//! Bridge token's operations (ADR 0124 and ADR 0126), the retired
//! op, the Concierge-only and withheld sets, role and depth, the chat tab,
//! delegation, the flags, a review's review, the Concierge's peer refusal;
//! then Plan Mode
//! (`ensemblr_policy::control::plan_denial`), AFK (`afk_denial`), the
//! Permission mode by the gate, and the always-confirm overlays: a peer, a
//! named frontier model. A Concierge Task's settings change confirms here
//! by consuming the Bridge's one-use approval permit.
//!
//! Every refusal is an envelope whose sentence ends with what to do
//! instead; [`decide_spelled`] names tools as the caller holds them,
//! [`decide`] in the MCP spelling. Withheld, retired and Plan Mode
//! refusals are `denied-scope`; Read only's, AFK's and a declined
//! confirmation's `denied-permission`.

use ensemblr_core::PermissionMode;
use ensemblr_core::control::{Delegation, SpawnKind};
use ensemblr_policy::control::{afk_denial, plan_denial};
use ensemblr_policy::{Role, Spelling};

use crate::audience::{Audience, AudienceKind, ConfirmKind, Moment, OpFacts, Verdict};
use crate::envelope::{Code, Envelope};
use crate::op::Op;
use crate::origin::{Origin, OriginKind};
use crate::table::{Access, Withheld};

/// `op` for `audience`: with no `moment`, only the static axes (what the
/// list shows); with one, everything dispatch acts on. Refusals name tools
/// in the MCP spelling; the dispatcher uses [`decide_spelled`].
#[must_use]
pub fn decide(audience: &Audience, moment: Option<&Moment>, op: Op, facts: &OpFacts) -> Verdict {
    decide_spelled(audience, moment, op, facts, Spelling::Mcp)
}

/// [`decide`], naming tools in `spelling`.
#[must_use]
pub fn decide_spelled(
    audience: &Audience,
    moment: Option<&Moment>,
    op: Op,
    facts: &OpFacts,
    spelling: Spelling,
) -> Verdict {
    if let Some(refusal) = withheld(*audience, op, spelling) {
        return Verdict::Refuse(refusal);
    }
    if audience.kind == AudienceKind::Concierge && facts.peer {
        return Verdict::Refuse(Envelope::new(
            Code::DeniedScope,
            format!(
                "{} can't start a peer from the Concierge. Call it without `peer` to start a root \
                 conversation instead.",
                named(op, spelling)
            ),
        ));
    }
    let Some(moment) = moment else {
        return Verdict::Allow;
    };
    if moment.plan
        && let Some(refusal) = plan_denial(op.name(), role(audience.kind), facts, spelling)
    {
        return Verdict::Refuse(Envelope::new(Code::DeniedScope, refusal.message));
    }
    if moment.afk
        && let Some(refusal) = afk_denial(op.name(), facts)
    {
        return Verdict::Refuse(Envelope::new(Code::DeniedPermission, refusal.message));
    }
    let verdict = match (op.def().gate.access, moment.mode) {
        (Access::Read, _)
        | (Access::Write | Access::Plan, PermissionMode::WorkspaceTrusted)
        | (Access::Plan, PermissionMode::ApprovalRequired) => Verdict::Allow,
        (Access::Write, PermissionMode::ApprovalRequired)
        | (Access::Plan, PermissionMode::ReadOnly) => Verdict::Confirm(ConfirmKind::ControlWrite),
        (Access::Write, PermissionMode::ReadOnly) => {
            return Verdict::Refuse(Envelope::new(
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
        (Access::Settings, _) => Verdict::Confirm(ConfirmKind::AppSettings),
    };
    if facts.peer {
        Verdict::Confirm(ConfirmKind::Peer)
    } else if facts.frontier_model {
        Verdict::Confirm(ConfirmKind::Frontier)
    } else {
        verdict
    }
}

/// Whether `tools/list` shows `op` to `audience`: [`decide`] with no
/// moment allows it, and it is an MCP tool.
#[must_use]
pub fn listed(audience: &Audience, op: Op) -> bool {
    op.def().tool.is_some() && decide(audience, None, op, &OpFacts::default()) == Verdict::Allow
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

/// Refuses an op outside [`AUTOMATION_OPS`] for an automation run's `origin`,
/// before its arguments are parsed, so a forbidden op never answers with an
/// argument error.
///
/// # Errors
///
/// `denied-permission`, naming the ops a run may call.
pub fn automation_gate(origin: &Origin, op: Op) -> Result<(), Envelope> {
    if origin.automation().is_some() && !AUTOMATION_OPS.contains(&op) {
        return Err(automation_refusal(op, origin.spelling));
    }
    Ok(())
}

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
const WITHHELD: [Rule; 8] = [
    (
        Withheld::BRIDGE,
        |audience| audience.kind != AudienceKind::Bridge,
        "{tool} is the Ensemblr Bridge's alone: only the token in Ensemblr's control file may \
         call it. Use the tools you were given instead.",
    ),
    (
        Withheld::EVERYONE,
        |_| true,
        "{tool} is retired: what Ensemblr remembers about a Project is the Concierge's Project \
         Memory now, and agents don't read it through a tool. Work from the workspace, its \
         files and its conversations instead.",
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

/// The static refusal of `op` for `audience`, if it is withheld from it.
fn withheld(audience: Audience, op: Op, spelling: Spelling) -> Option<Envelope> {
    if audience.kind == AudienceKind::Automation {
        return (!AUTOMATION_OPS.contains(&op)).then(|| automation_refusal(op, spelling));
    }
    let refusal =
        if audience.kind == AudienceKind::Bridge && !op.def().withheld.has(Withheld::BRIDGE) {
            format!(
                "{} isn't open to the Ensemblr Bridge's token, which takes only the Bridge's six \
             ops. Mint a Concierge Task token and call it with that.",
                named(op, spelling)
            )
        } else if let Some((_, _, refusal)) = WITHHELD.iter().find(|(set, holds, _)| {
            op.def().withheld.has(*set) && holds(&audience) && !reports_up(audience, op, *set)
        }) {
            refusal.replace("{tool}", &named(op, spelling))
        } else if op == Op::StartReview && audience.review {
            "A review may not open a review. Finish this one and report what you found.".to_owned()
        } else {
            return None;
        };
    Some(Envelope::new(Code::DeniedScope, refusal))
}

#[cfg(test)]
mod tests {
    use ensemblr_core::PermissionMode;
    use ensemblr_core::control::Delegation;

    use super::{decide, decide_spelled, listed};
    use crate::audience::{Audience, AudienceKind, ConfirmKind, Moment, OpFacts, Verdict};
    use crate::envelope::Code;
    use crate::op::Op;

    const ROOT: Audience = Audience {
        kind: AudienceKind::Root,
        has_chat_tab: true,
        delegation: Delegation::Ensemblr,
        review: false,
        concierge_tree: false,
    };

    const fn moment(plan: bool, afk: bool, mode: PermissionMode) -> Moment {
        Moment { plan, afk, mode }
    }

    fn code(verdict: &Verdict) -> Option<Code> {
        match verdict {
            Verdict::Refuse(envelope) => Some(envelope.code),
            _ => None,
        }
    }

    #[test]
    fn a_sub_agent_of_a_concierge_tree_may_write_to_its_task_alone() {
        let manager = Audience {
            kind: AudienceKind::Manager,
            ..ROOT
        };
        let none = OpFacts::default();
        let refused = decide(&manager, None, Op::MessageConcierge, &none);
        assert_eq!(code(&refused), Some(Code::DeniedScope));
        let reporting = Audience {
            concierge_tree: true,
            ..manager
        };
        assert!(listed(&reporting, Op::MessageConcierge));
        let other = decide(&reporting, None, Op::SetBranchName, &none);
        assert_eq!(code(&other), Some(Code::DeniedScope), "only its message");
    }

    #[test]
    fn the_permission_mode_follows_the_gate() {
        let none = OpFacts::default();
        let trusted = moment(false, false, PermissionMode::WorkspaceTrusted);
        let approval = moment(false, false, PermissionMode::ApprovalRequired);
        let read_only = moment(false, false, PermissionMode::ReadOnly);
        let write = Op::SetWorkspaceStatus;
        assert_eq!(decide(&ROOT, Some(&trusted), write, &none), Verdict::Allow);
        assert_eq!(
            decide(&ROOT, Some(&approval), write, &none),
            Verdict::Confirm(ConfirmKind::ControlWrite)
        );
        let refused = decide(&ROOT, Some(&read_only), write, &none);
        assert_eq!(code(&refused), Some(Code::DeniedPermission));
        assert_eq!(
            decide(&ROOT, Some(&read_only), Op::GetWorkspaceDiff, &none),
            Verdict::Allow
        );
    }

    #[test]
    fn cutting_a_worktree_is_refused_while_planning_where_a_plain_spawn_is_not() {
        let spawn = Op::StartConversation;
        let plain = OpFacts::default();
        let cutting = OpFacts {
            new_worktree: true,
            ..plain
        };
        let trusted = moment(false, false, PermissionMode::WorkspaceTrusted);
        let approval = moment(false, false, PermissionMode::ApprovalRequired);
        let read_only = moment(false, false, PermissionMode::ReadOnly);
        let planning = moment(true, false, PermissionMode::WorkspaceTrusted);

        assert_eq!(
            decide(&ROOT, Some(&planning), spawn, &plain),
            Verdict::Allow
        );
        let refused = decide(&ROOT, Some(&planning), spawn, &cutting);
        assert_eq!(code(&refused), Some(Code::DeniedScope));
        // The Permission mode treats a cut as it treats any spawn.
        assert_eq!(
            decide(&ROOT, Some(&trusted), spawn, &cutting),
            Verdict::Allow
        );
        assert_eq!(
            decide(&ROOT, Some(&approval), spawn, &cutting),
            Verdict::Confirm(ConfirmKind::ControlWrite)
        );
        let refused = decide(&ROOT, Some(&read_only), spawn, &cutting);
        assert_eq!(code(&refused), Some(Code::DeniedPermission));
    }

    #[test]
    fn a_peer_and_a_frontier_model_always_ask_and_afk_refuses_them() {
        let trusted = moment(false, false, PermissionMode::WorkspaceTrusted);
        let afk = moment(false, true, PermissionMode::WorkspaceTrusted);
        let peer = OpFacts {
            peer: true,
            ..OpFacts::default()
        };
        let frontier = OpFacts {
            frontier_model: true,
            ..OpFacts::default()
        };
        let op = Op::StartConversation;
        assert_eq!(
            decide(&ROOT, Some(&trusted), op, &peer),
            Verdict::Confirm(ConfirmKind::Peer)
        );
        assert_eq!(
            decide(&ROOT, Some(&trusted), op, &frontier),
            Verdict::Confirm(ConfirmKind::Frontier)
        );
        assert_eq!(
            code(&decide(&ROOT, Some(&afk), op, &peer)),
            Some(Code::DeniedPermission)
        );
        assert_eq!(
            code(&decide(&ROOT, Some(&afk), op, &frontier)),
            Some(Code::DeniedPermission)
        );
    }

    #[test]
    fn a_refusal_names_the_tool_as_the_caller_holds_it() {
        let read_only = moment(false, false, PermissionMode::ReadOnly);
        let none = OpFacts::default();
        let Verdict::Refuse(mcp) = decide(&ROOT, Some(&read_only), Op::FocusTab, &none) else {
            panic!("refused");
        };
        assert!(mcp.error.contains("`mcp__ensemblr__ensemblr_focus_tab`"));
        let Verdict::Refuse(bare) = decide_spelled(
            &ROOT,
            Some(&read_only),
            Op::FocusTab,
            &none,
            ensemblr_policy::Spelling::Bare,
        ) else {
            panic!("refused");
        };
        assert!(
            bare.error.contains("`ensemblr_focus_tab`"),
            "{}",
            bare.error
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
}
