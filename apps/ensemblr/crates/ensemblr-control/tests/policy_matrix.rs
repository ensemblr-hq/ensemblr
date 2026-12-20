//! The policy matrix (phase 12's §8 test 2): every op × the plan's ten
//! audiences and phase 13's Bridge × seven moments, as `decide` answers it, held in the golden
//! `fixtures/policy-matrix.tsv`. `GOLDEN_UPDATE=1` rewrites it for review.
//! The sets the plan counts (§2.4) are asserted from the same answers, and
//! `tools/list` per audience is the matrix's listed cells.

use std::fmt::Write as _;
use std::path::PathBuf;

use ensemblr_control::audience::OpFacts;
use ensemblr_control::policy::{audience, automation_gate, decide, listed};
use ensemblr_control::table::Withheld;
use ensemblr_control::{
    Audience, Code, ConfirmKind, LeaseId, Moment, Op, Origin, OriginKind, Verdict,
};
use ensemblr_core::control::{Delegation, Lineage, SpawnKind};
use ensemblr_core::{
    AutomationName, AutomationRunId, HarnessId, PermissionMode, ProjectId, SessionId,
};
use ensemblr_policy::Spelling;

fn id(n: u128) -> SessionId {
    format!("0192f2a0-7c1e-7d3a-9b4e-{n:012x}")
        .parse()
        .unwrap_or_else(|_| panic!("{n} makes an id"))
}

fn session(lineage: Lineage) -> Origin {
    Origin {
        kind: OriginKind::Session {
            session: id(99),
            harness: HarnessId::ClaudeCode,
        },
        workspace: None,
        lineage,
        has_chat_tab: true,
        spelling: Spelling::Mcp,
    }
}

/// The plan's ten audiences, phase 13's Bridge and ADR 0251's automation run,
/// as the matrix holds them.
fn audiences() -> Vec<(&'static str, Audience)> {
    let root = Lineage::ROOT;
    let manager = Lineage::spawned(id(1), Some(&root), true, SpawnKind::Child);
    let leaf = Lineage::spawned(id(2), Some(&manager), true, SpawnKind::Child);
    let unproven = Lineage::spawned(id(3), None, true, SpawnKind::Child);
    let native = Lineage {
        delegation: Delegation::Native,
        ..root
    };
    let peer = Lineage::spawned(id(1), Some(&root), true, SpawnKind::Peer);
    let review = Lineage::spawned(id(1), Some(&root), true, SpawnKind::Review);
    let terminal = Origin {
        kind: OriginKind::Terminal {
            tree: "ws:x:run".to_owned(),
        },
        has_chat_tab: false,
        ..session(root)
    };
    let concierge = Origin {
        kind: OriginKind::Concierge {
            task: "task-1".to_owned(),
            title: "Plan the week".to_owned(),
            lease: LeaseId::from_bytes([1; 16]),
            projects: Vec::new(),
        },
        workspace: None,
        has_chat_tab: false,
        ..session(root)
    };
    let bridge = Origin {
        kind: OriginKind::Bridge,
        workspace: None,
        has_chat_tab: false,
        spelling: Spelling::Bare,
        ..session(root)
    };
    let automation = Origin {
        kind: OriginKind::Automation {
            project: "0192f2a0-7c1e-7d3a-9b4e-1f2a3b4c5d01"
                .parse::<ProjectId>()
                .unwrap_or_else(|_| panic!("a project id")),
            automation: AutomationName::new("factory-dispatch")
                .unwrap_or_else(|_| panic!("a name")),
            run: "0192f2a0-7c1e-7d3a-9b4e-1f2a3b4c5d02"
                .parse::<AutomationRunId>()
                .unwrap_or_else(|_| panic!("a run id")),
        },
        workspace: None,
        has_chat_tab: false,
        spelling: Spelling::Bare,
        ..session(root)
    };
    vec![
        ("root", audience(&session(root))),
        ("root-native", audience(&session(native))),
        ("peer", audience(&session(peer))),
        ("review", audience(&session(review))),
        ("manager", audience(&session(manager))),
        ("leaf", audience(&session(leaf))),
        ("unproven-leaf", audience(&session(unproven))),
        ("terminal", audience(&terminal)),
        ("concierge", audience(&concierge)),
        ("bridge", audience(&bridge)),
        ("automation", audience(&automation)),
    ]
}

/// The seven moments; `None` is the list's.
fn moments() -> [(&'static str, Option<Moment>); 7] {
    let at = |plan, afk, mode| Some(Moment { plan, afk, mode });
    [
        ("none", None),
        ("normal", at(false, false, PermissionMode::WorkspaceTrusted)),
        ("plan", at(true, false, PermissionMode::WorkspaceTrusted)),
        ("afk", at(false, true, PermissionMode::WorkspaceTrusted)),
        (
            "approval",
            at(false, false, PermissionMode::ApprovalRequired),
        ),
        ("read-only", at(false, false, PermissionMode::ReadOnly)),
        ("plan-read-only", at(true, false, PermissionMode::ReadOnly)),
    ]
}

fn cell(verdict: &Verdict) -> String {
    match verdict {
        Verdict::Allow => "allow".to_owned(),
        Verdict::Confirm(kind) => format!(
            "confirm:{}",
            match kind {
                ConfirmKind::ControlWrite => "write",
                ConfirmKind::Peer => "peer",
                ConfirmKind::Frontier => "frontier",
                ConfirmKind::AppSettings => "settings",
            }
        ),
        Verdict::Refuse(envelope) => format!(
            "refuse:{}",
            serde_json::to_value(envelope.code)
                .ok()
                .and_then(|code| code.as_str().map(str::to_owned))
                .unwrap_or_default()
        ),
    }
}

fn matrix() -> String {
    let mut text = String::from("op\taudience");
    for (name, _) in moments() {
        let _ = write!(text, "\t{name}");
    }
    text.push('\n');
    for op in Op::ALL {
        for (who, audience) in audiences() {
            let _ = write!(text, "{}\t{who}", op.name());
            for (_, moment) in moments() {
                let verdict = decide(&audience, moment.as_ref(), op, &OpFacts::default());
                let _ = write!(text, "\t{}", cell(&verdict));
            }
            text.push('\n');
        }
    }
    text
}

#[test]
fn every_op_for_every_audience_and_moment_is_the_golden_matrix() {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/policy-matrix.tsv");
    let matrix = matrix();
    if std::env::var_os("GOLDEN_UPDATE").is_some() {
        std::fs::write(&path, &matrix).unwrap_or_else(|error| panic!("{error}"));
        return;
    }
    let golden = std::fs::read_to_string(&path)
        .unwrap_or_else(|error| panic!("{}: {error}; run with GOLDEN_UPDATE=1", path.display()));
    let changed: Vec<_> = golden
        .lines()
        .zip(matrix.lines())
        .filter(|(was, is)| was != is)
        .take(10)
        .collect();
    assert!(
        changed.is_empty() && golden.lines().count() == matrix.lines().count(),
        "the matrix changed (GOLDEN_UPDATE=1 rewrites it):\n{changed:#?}"
    );
}

/// The ops `of` refuses statically that `than` doesn't.
fn refused_beyond(of: Audience, than: Audience) -> Vec<&'static str> {
    let refused = |audience: Audience, op| {
        matches!(
            decide(&audience, None, op, &OpFacts::default()),
            Verdict::Refuse(_)
        )
    };
    Op::ALL
        .into_iter()
        .filter(|op| refused(of, *op) && !refused(than, *op))
        .map(Op::name)
        .collect()
}

#[test]
fn the_sets_hold_their_counts() {
    let all = audiences();
    let by = |name: &str| {
        all.iter()
            .find(|(who, _)| *who == name)
            .map_or_else(|| panic!("{name}"), |(_, audience)| *audience)
    };
    let root = by("root");
    assert_eq!(refused_beyond(by("leaf"), root).len(), 21);
    assert_eq!(refused_beyond(by("unproven-leaf"), root).len(), 21);
    assert_eq!(refused_beyond(by("manager"), root).len(), 16);
    assert_eq!(refused_beyond(by("root-native"), root).len(), 5);
    assert_eq!(
        refused_beyond(by("terminal"), root),
        ["setName", "setSummary", "askUserQuestion", "exitPlanMode"]
    );
    assert_eq!(
        refused_beyond(root, by("concierge")),
        [
            "focusWorkspace",
            "createWorkspace",
            "listProjects",
            "getAppSettings",
            "updateAppSettings"
        ]
    );
    assert_eq!(refused_beyond(by("review"), root), ["startReview"]);
    assert_eq!(refused_beyond(by("peer"), root), Vec::<&str>::new());
    let concierge_withheld: Vec<_> = refused_beyond(by("concierge"), by("terminal"));
    for op in &concierge_withheld {
        let op = Op::from_name(op).unwrap_or_else(|| panic!("{op}"));
        assert!(op.def().withheld.has(Withheld::CONCIERGE), "{op:?}");
    }
    for (who, audience) in &all {
        assert!(
            matches!(
                decide(audience, None, Op::RecallMemory, &OpFacts::default()),
                Verdict::Refuse(_)
            ),
            "{who}"
        );
    }
}

/// The Concierge's 38 tools (phase 13's §2.5): 54 (ADR 0141 took three of
/// phase 12's 54, phase 21 added three), less the 14 withheld from it, `askUserQuestion` (no chat tab) and the retired
/// `recallMemory`. The linked Projects opened six of phase 13's first 17: the run and setup
/// scripts, stopping a terminal, a merge, a branch's name and a review.
const CONCIERGE_TOOLS: [&str; 44] = [
    "ensemblr_start_conversation",
    "ensemblr_send_follow_up",
    "ensemblr_wait_for_agents",
    "ensemblr_list_models",
    "ensemblr_close_tab",
    "ensemblr_start_terminal",
    "ensemblr_list_run_scripts",
    "ensemblr_stop_terminal",
    "ensemblr_read_terminal_output",
    "ensemblr_focus_tab",
    "ensemblr_focus_dock_tab",
    "ensemblr_focus_panel",
    "ensemblr_focus_workspace",
    "ensemblr_create_workspace",
    "ensemblr_set_workspace_status",
    "ensemblr_merge_pull_request",
    "ensemblr_get_workspace_status",
    "ensemblr_list_projects",
    "ensemblr_list_workspaces",
    "ensemblr_list_tabs",
    "ensemblr_list_terminals",
    "ensemblr_set_branch_name",
    "ensemblr_get_conversation_status",
    "ensemblr_get_last_message",
    "ensemblr_read_conversation",
    "ensemblr_get_workspace_diff",
    "ensemblr_get_diff_comments",
    "ensemblr_add_diff_comments",
    "ensemblr_resolve_diff_comments",
    "ensemblr_start_review",
    "ensemblr_linear_list_issues",
    "ensemblr_linear_get_issue",
    "ensemblr_linear_get_metadata",
    "ensemblr_linear_create_comment",
    "ensemblr_linear_create_issue",
    "ensemblr_linear_update_issue",
    "ensemblr_kaneo_list_issues",
    "ensemblr_kaneo_get_issue",
    "ensemblr_kaneo_get_metadata",
    "ensemblr_kaneo_create_comment",
    "ensemblr_kaneo_create_issue",
    "ensemblr_kaneo_update_issue",
    "ensemblr_get_app_settings",
    "ensemblr_update_app_settings",
];

fn by(name: &str) -> Audience {
    audiences()
        .into_iter()
        .find(|(who, _)| *who == name)
        .map_or_else(|| panic!("{name}"), |(_, audience)| audience)
}

#[test]
fn the_concierge_holds_its_38_tools_and_none_of_the_14() {
    let concierge = by("concierge");
    let listed: Vec<_> = Op::ALL
        .into_iter()
        .filter(|op| listed(&concierge, *op))
        .filter_map(Op::tool)
        .collect();
    assert_eq!(listed, CONCIERGE_TOOLS);
    let withheld: Vec<_> = ensemblr_control::table::withheld_by(Withheld::CONCIERGE).collect();
    assert_eq!(withheld.len(), 14);
    for op in withheld {
        let verdict = decide(&concierge, None, op, &OpFacts::default());
        assert!(
            matches!(&verdict, Verdict::Refuse(envelope) if envelope.code == Code::DeniedScope),
            "{op:?}: {verdict:?}"
        );
    }
    let concierge_only = [
        Op::FocusWorkspace,
        Op::CreateWorkspace,
        Op::ListProjects,
        Op::GetAppSettings,
        Op::UpdateAppSettings,
    ];
    for (who, audience) in audiences() {
        for op in concierge_only {
            let allowed = decide(&audience, None, op, &OpFacts::default()) == Verdict::Allow;
            let automation_creates = who == "automation" && op == Op::CreateWorkspace;
            assert_eq!(
                allowed,
                who == "concierge" || automation_creates,
                "{who} {op:?}"
            );
        }
    }
}

#[test]
fn a_concierge_settings_change_requires_the_daemons_permit_confirmation() {
    let concierge = by("concierge");
    for (_, moment) in moments() {
        let Some(moment) = moment else { continue };
        assert_eq!(
            decide(
                &concierge,
                Some(&moment),
                Op::UpdateAppSettings,
                &OpFacts::default()
            ),
            Verdict::Confirm(ConfirmKind::AppSettings),
            "{moment:?}"
        );
    }
}

#[test]
fn the_concierge_may_not_start_a_peer_in_any_mode() {
    let concierge = by("concierge");
    let peer = OpFacts {
        peer: true,
        ..OpFacts::default()
    };
    for (name, moment) in moments() {
        let Some(moment) = moment else { continue };
        let verdict = decide(&concierge, Some(&moment), Op::StartConversation, &peer);
        assert!(
            matches!(&verdict, Verdict::Refuse(envelope) if envelope.code == Code::DeniedScope),
            "{name}: {verdict:?}"
        );
    }
}

#[test]
fn the_bridge_holds_only_its_own_operations() {
    let bridge_ops = [
        Op::MintConciergeToken,
        Op::ReleaseConciergeToken,
        Op::TakeConciergeMessages,
        Op::ApproveConciergeSettings,
        Op::RenewConciergeToken,
        Op::ExchangeUpdates,
        Op::ListConciergeProjects,
    ];
    let bridge = by("bridge");
    let mut refused = 0;
    for op in Op::ALL {
        let verdict = decide(&bridge, None, op, &OpFacts::default());
        if bridge_ops.contains(&op) {
            assert_eq!(verdict, Verdict::Allow, "{op:?}");
        } else {
            assert!(
                matches!(&verdict, Verdict::Refuse(envelope) if envelope.code == Code::DeniedScope),
                "{op:?}: {verdict:?}"
            );
            refused += 1;
        }
        assert!(!listed(&bridge, op), "the Bridge lists no tools");
    }
    assert_eq!(refused, 65);
    for (who, audience) in audiences().into_iter().filter(|(who, _)| *who != "bridge") {
        for op in bridge_ops {
            let verdict = decide(&audience, None, op, &OpFacts::default());
            let code = if who == "automation" {
                Code::DeniedPermission
            } else {
                Code::DeniedScope
            };
            assert!(
                matches!(&verdict, Verdict::Refuse(envelope) if envelope.code == code),
                "{who} {op:?}: {verdict:?}"
            );
        }
    }
    assert_eq!(
        ensemblr_control::describe::instructions(&bridge, Spelling::Bare),
        "",
        "the Bridge reads no playbook"
    );
}

#[test]
fn the_tool_list_is_the_listed_cells() {
    for (who, audience) in audiences() {
        for op in Op::ALL {
            let allowed = decide(&audience, None, op, &OpFacts::default()) == Verdict::Allow;
            let expected = allowed && op.tool().is_some();
            assert_eq!(listed(&audience, op), expected, "{who} {op:?}");
        }
    }
}

#[test]
fn native_roots_can_read_model_preferences_without_ensemblr_spawn_tools() {
    let native = audiences()
        .into_iter()
        .find(|(name, _)| *name == "root-native")
        .unwrap()
        .1;
    assert!(listed(&native, Op::ListModels));
    assert!(!listed(&native, Op::StartConversation));
}

/// The five ops an automation run may call, as `/invoke` names them.
const AUTOMATION_OPS: [Op; 5] = [
    Op::ListModels,
    Op::ListWorkspaces,
    Op::CreateWorkspace,
    Op::ListTabs,
    Op::StartConversation,
];

#[test]
fn the_automation_origin_calls_five_ops_and_every_other_is_denied_permission() {
    let automation = by("automation");
    for op in Op::ALL {
        let verdict = decide(&automation, None, op, &OpFacts::default());
        if AUTOMATION_OPS.contains(&op) {
            assert_eq!(verdict, Verdict::Allow, "{op:?}");
        } else {
            assert!(
                matches!(&verdict, Verdict::Refuse(envelope) if envelope.code == Code::DeniedPermission),
                "{op:?}: {verdict:?}"
            );
        }
    }
    for refused in [Op::SetWorkspaceStatus, Op::MessageConcierge] {
        let verdict = decide(&automation, None, refused, &OpFacts::default());
        assert!(
            matches!(&verdict, Verdict::Refuse(envelope) if envelope.code == Code::DeniedPermission),
            "{refused:?}: {verdict:?}"
        );
    }
    let mut listed: Vec<_> = Op::ALL
        .into_iter()
        .filter(|op| listed(&automation, *op))
        .collect();
    let mut five = AUTOMATION_OPS;
    listed.sort();
    five.sort();
    assert_eq!(listed, five, "the tool list is the five");
    assert_eq!(
        ensemblr_control::describe::instructions(&automation, Spelling::Bare),
        "",
        "an automation run reads no playbook"
    );
}

#[test]
fn a_frontier_model_and_a_peer_are_refused_to_the_automation_origin_as_afk_refuses_them() {
    let automation = by("automation");
    let afk = Moment {
        plan: false,
        afk: true,
        mode: PermissionMode::WorkspaceTrusted,
    };
    let frontier = OpFacts {
        frontier_model: true,
        ..OpFacts::default()
    };
    let peer = OpFacts {
        peer: true,
        ..OpFacts::default()
    };
    for facts in [frontier, peer] {
        let verdict = decide(&automation, Some(&afk), Op::StartConversation, &facts);
        assert!(
            matches!(&verdict, Verdict::Refuse(envelope) if envelope.code == Code::DeniedPermission),
            "{facts:?}: {verdict:?}"
        );
    }
    let plain = decide(
        &automation,
        Some(&afk),
        Op::StartConversation,
        &OpFacts::default(),
    );
    assert_eq!(plain, Verdict::Allow);
    let write = decide(
        &automation,
        Some(&afk),
        Op::CreateWorkspace,
        &OpFacts::default(),
    );
    assert_eq!(write, Verdict::Allow);
}

#[test]
fn a_forbidden_op_is_refused_for_the_automation_origin_before_its_arguments_are_parsed() {
    let origin = Origin {
        kind: OriginKind::Automation {
            project: "0192f2a0-7c1e-7d3a-9b4e-1f2a3b4c5d01"
                .parse::<ProjectId>()
                .unwrap_or_else(|_| panic!("a project id")),
            automation: AutomationName::new("factory-dispatch")
                .unwrap_or_else(|_| panic!("a name")),
            run: "0192f2a0-7c1e-7d3a-9b4e-1f2a3b4c5d02"
                .parse::<AutomationRunId>()
                .unwrap_or_else(|_| panic!("a run id")),
        },
        workspace: None,
        has_chat_tab: false,
        spelling: Spelling::Bare,
        ..session(Lineage::ROOT)
    };
    let refused = automation_gate(&origin, Op::MessageConcierge);
    assert!(matches!(&refused, Err(envelope) if envelope.code == Code::DeniedPermission));
    assert!(automation_gate(&origin, Op::StartConversation).is_ok());
    assert!(automation_gate(&session(Lineage::ROOT), Op::MessageConcierge).is_ok());
}
