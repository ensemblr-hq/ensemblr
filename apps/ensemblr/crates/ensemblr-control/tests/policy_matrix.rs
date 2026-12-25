//! The policy, held in two golden tables (ADR 0270): every op × the plan's
//! ten audiences, phase 13's Bridge and ADR 0251's automation run.
//! `fixtures/policy-matrix.tsv` crosses them with seven moments, what is
//! named being the caller's own; `fixtures/reach-matrix.tsv` crosses the ops
//! that name something with whose thing it is. `GOLDEN_UPDATE=1` rewrites
//! both for review. The sets the plan counts (§2.4) are asserted from the
//! same answers.

use std::fmt::Write as _;
use std::path::PathBuf;

use std::str::FromStr;

use ensemblr_control::args::parse;
use ensemblr_control::policy::{audience, decide, listed, reach, withheld};
use ensemblr_control::table::Withheld;
use ensemblr_control::{
    Code, ConfirmKind, Envelope, LeaseId, Moment, Op, OpArgs, Origin, OriginKind, Seen,
    SeenProject, SeenSession,
};
use ensemblr_core::control::{Delegation, Lineage, SpawnKind};
use ensemblr_core::{
    AutomationName, AutomationRunId, HarnessId, PermissionMode, ProjectId, SessionId, WorkspaceId,
};
use ensemblr_policy::Spelling;
use serde_json::{Value, json};

/// The id numbered `n`, of whatever kind is asked for.
fn id<T: FromStr>(n: u128) -> T {
    format!("0192f2a0-7c1e-7d3a-9b4e-{n:012x}")
        .parse()
        .unwrap_or_else(|_| panic!("{n} makes an id"))
}

/// The caller's own Workspace.
const OWN: u128 = 0x100;
/// Another Workspace of the same, linked, Project.
const OTHER: u128 = 0x200;
/// A Workspace of a Project nobody here links or owns.
const UNLINKED: u128 = 0x300;
/// The Project `OWN` and `OTHER` are in.
const LINKED_PROJECT: u128 = 0x1;
/// The Project `UNLINKED` is in.
const UNLINKED_PROJECT: u128 = 0x3;
/// The caller's Session.
const CALLER: u128 = 99;

/// A Session origin of `lineage`, in `OWN`.
fn session(lineage: Lineage) -> Origin {
    Origin {
        kind: OriginKind::Session {
            session: id(CALLER),
            harness: HarnessId::ClaudeCode,
        },
        workspace: Some(id(OWN)),
        lineage,
        has_chat_tab: true,
        spelling: Spelling::Mcp,
    }
}

/// The plan's ten audiences, phase 13's Bridge and ADR 0251's automation run,
/// as the matrix holds them.
fn audiences() -> Vec<(&'static str, Origin)> {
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
            projects: vec![id(LINKED_PROJECT)],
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
            project: id::<ProjectId>(LINKED_PROJECT),
            automation: AutomationName::new("factory-dispatch")
                .unwrap_or_else(|_| panic!("a name")),
            run: id::<AutomationRunId>(2),
        },
        workspace: None,
        has_chat_tab: false,
        spelling: Spelling::Bare,
        ..session(root)
    };
    vec![
        ("root", session(root)),
        ("root-native", session(native)),
        ("peer", session(peer)),
        ("review", session(review)),
        ("manager", session(manager)),
        ("leaf", session(leaf)),
        ("unproven-leaf", session(unproven)),
        ("terminal", terminal),
        ("concierge", concierge),
        ("bridge", bridge),
        ("automation", automation),
    ]
}

/// The origin the matrix calls `name`.
fn by(name: &str) -> Origin {
    audiences()
        .into_iter()
        .find(|(who, _)| *who == name)
        .map_or_else(|| panic!("{name}"), |(_, origin)| origin)
}

/// The arguments `op` takes with `extra` over the least it needs, naming the
/// Session `named` wherever it takes one.
fn call_with(op: Op, named: u128, extra: Value) -> OpArgs {
    let target = id::<SessionId>(named).to_string();
    let token = "0123456789abcdef0123456789abcdef";
    let mut args = match op {
        Op::StartConversation => json!({"prompt": "x"}),
        Op::SendFollowUp => json!({"agentSessionId": target, "prompt": "x"}),
        Op::WaitForAgents => json!({"targets": [target]}),
        Op::NotifyOrchestrator | Op::MessageConcierge => json!({"reason": "done", "message": "x"}),
        Op::CloseTab | Op::FocusTab => json!({"chatTabId": target}),
        Op::SetName => json!({"title": "x"}),
        Op::SetBranchName => json!({"name": "x"}),
        Op::SetSummary => json!({"title": "x", "summary": "x"}),
        Op::GetConversationStatus | Op::GetLastMessage | Op::ReadConversation => {
            json!({"agentSessionId": target})
        }
        Op::AskUserQuestion => json!({"questions": [
            {"question": "x", "options": [{"label": "a"}, {"label": "b"}]},
        ]}),
        Op::ExitPlanMode => json!({"title": "x", "plan": "x"}),
        Op::ReportToolInventory => json!({"tools": []}),
        Op::OpenTab => json!({"variant": "file", "filePath": "a"}),
        Op::FocusDockTab | Op::StartTerminal | Op::StopTerminal | Op::ReadTerminalOutput => {
            json!({"kind": "run"})
        }
        Op::FocusPanel => json!({"panel": "files"}),
        Op::FocusWorkspace => json!({"workspaceId": id::<WorkspaceId>(OWN).to_string()}),
        Op::CreateWorkspace => json!({"name": "Fix login"}),
        Op::SetWorkspaceStatus => json!({"status": "done"}),
        Op::MergeWorktree | Op::DiscardWorktree => json!({"worktreeId": "x"}),
        Op::AddDiffComments => json!({"comments": [{"filePath": "a", "body": "x"}]}),
        Op::ResolveDiffComments => json!({"commentIds": ["x"]}),
        Op::LinearGetIssue => json!({"issueId": "x"}),
        Op::LinearCreateComment => json!({"issueId": "x", "commentBody": "x"}),
        Op::LinearCreateIssue => json!({"teamId": "x", "title": "x"}),
        Op::LinearUpdateIssue => json!({"issueId": "x", "title": "x"}),
        Op::KaneoListIssues | Op::KaneoGetMetadata => json!({"organization": "x"}),
        Op::KaneoGetIssue => json!({"organization": "x", "issueId": "x"}),
        Op::KaneoCreateComment => {
            json!({"organization": "x", "issueId": "x", "commentBody": "x"})
        }
        Op::KaneoCreateIssue => json!({"organization": "x", "teamId": "x", "title": "x"}),
        Op::KaneoUpdateIssue => json!({"organization": "x", "issueId": "x", "title": "x"}),
        Op::RecallMemory => json!({"query": "x"}),
        Op::UpdateAppSettings => json!({"git": {}}),
        Op::CheckPlanModeTool => json!({"tool": "x"}),
        Op::WriteTerminal => json!({"terminalId": "x", "input": "x"}),
        Op::RunQueued => json!({"command": "x"}),
        Op::CancelJob => json!({"jobId": "x"}),
        Op::RedactText => json!({"text": "x"}),
        Op::MintConciergeToken => json!({"task": "t", "title": "x", "projects": ["p"]}),
        Op::ReleaseConciergeToken | Op::RenewConciergeToken => json!({"token": token}),
        Op::ApproveConciergeSettings => json!({"token": token, "input": {}}),
        _ => json!({}),
    };
    if let (Some(args), Value::Object(extra)) = (args.as_object_mut(), extra) {
        args.extend(extra);
    }
    parse(op, args).unwrap_or_else(|refused| panic!("{op:?}: {}", refused.error))
}

/// The least arguments `op` takes, naming the Session `named`.
fn sample(op: Op, named: u128) -> OpArgs {
    call_with(op, named, json!({}))
}

/// Whose thing a call names, as `origin` sees it.
#[derive(Debug, Clone, Copy)]
enum Relation {
    /// Its own Workspace, or a sub-agent it started.
    Own,
    /// A Session of its Workspace that isn't its child.
    Sibling,
    /// The Session above it.
    Parent,
    /// Another Workspace of a linked Project.
    OtherWorkspace,
    /// A Workspace of a Project it doesn't link or own.
    Unlinked,
}

const RELATIONS: [(&str, Relation); 5] = [
    ("own", Relation::Own),
    ("sibling", Relation::Sibling),
    ("parent", Relation::Parent),
    ("other-workspace", Relation::OtherWorkspace),
    ("unlinked", Relation::Unlinked),
];

impl Relation {
    /// The Workspace what is named sits in.
    const fn workspace(self) -> u128 {
        match self {
            Self::Own | Self::Sibling | Self::Parent => OWN,
            Self::OtherWorkspace => OTHER,
            Self::Unlinked => UNLINKED,
        }
    }
}

/// The Project of the Workspace numbered `workspace`.
fn project_of(workspace: u128) -> SeenProject {
    let project = if workspace == UNLINKED {
        UNLINKED_PROJECT
    } else {
        LINKED_PROJECT
    };
    SeenProject {
        id: id(project),
        name: Some(
            if project == LINKED_PROJECT {
                "Parser"
            } else {
                "Secret"
            }
            .to_owned(),
        ),
    }
}

/// The Sessions above `origin`'s, its parent first.
fn above(origin: &Origin) -> Vec<SessionId> {
    let mut above: Vec<SessionId> = origin.lineage.parent.into_iter().collect();
    if origin.lineage.depth > 1 {
        above.extend(origin.lineage.root);
    }
    above
}

/// The number of the Session `relation` names to `origin`.
fn target(origin: &Origin, relation: Relation) -> u128 {
    match relation {
        Relation::Own => 10,
        Relation::Parent if origin.lineage.parent == Some(id(1)) => 1,
        Relation::Parent if origin.lineage.parent == Some(id(2)) => 2,
        Relation::Parent if origin.lineage.parent == Some(id(3)) => 3,
        Relation::Parent => 11,
        Relation::Sibling => 12,
        Relation::OtherWorkspace | Relation::Unlinked => 13,
    }
}

/// The Session `relation` names to `origin`, as the records hold it.
fn named_session(origin: &Origin, relation: Relation) -> SeenSession {
    let child = origin
        .session()
        .map(|caller| Lineage::spawned(caller, Some(&origin.lineage), true, SpawnKind::Child));
    let stranger = Lineage::spawned(id(50), Some(&Lineage::ROOT), true, SpawnKind::Child);
    let parent = origin.lineage.parent;
    let (lineage, above) = match relation {
        Relation::Own => (
            child.unwrap_or(Lineage::ROOT),
            origin.session().into_iter().chain(above(origin)).collect(),
        ),
        Relation::Parent => (Lineage::ROOT, above(origin).into_iter().skip(1).collect()),
        Relation::Sibling => (
            parent.map_or(stranger, |parent| {
                Lineage::spawned(parent, Some(&Lineage::ROOT), true, SpawnKind::Child)
            }),
            above(origin),
        ),
        Relation::OtherWorkspace | Relation::Unlinked => (stranger, vec![id(50)]),
    };
    SeenSession {
        id: id(target(origin, relation)),
        workspace: id(relation.workspace()),
        lineage,
        planning: false,
        above,
    }
}

/// What the daemon sees of `args` from `origin` at `moment`, naming what
/// `relation` says.
fn seen(origin: &Origin, args: &OpArgs, relation: Relation, moment: Moment) -> Seen {
    let names = args.names();
    let mut projects = Vec::new();
    if names.project.is_some() {
        projects.push(project_of(relation.workspace()));
    }
    if names.workspace.is_some() {
        projects.push(project_of(relation.workspace()));
    }
    let sessions: Vec<SeenSession> = names
        .sessions
        .iter()
        .map(|_| named_session(origin, relation))
        .collect();
    projects.extend(sessions.iter().map(|_| project_of(relation.workspace())));
    Seen {
        workspace: origin.workspace.or(Some(id(relation.workspace()))),
        moment,
        concierge_tree: false,
        frontier: false,
        projects,
        sessions,
        above: above(origin),
    }
}

/// `args` with every id it takes naming what `relation` says.
fn naming(op: Op, origin: &Origin, relation: Relation) -> OpArgs {
    let workspace = id::<WorkspaceId>(relation.workspace()).to_string();
    let extra = match op {
        Op::StartConversation
        | Op::ListTabs
        | Op::SetBranchName
        | Op::StartReview
        | Op::ListTerminals
        | Op::StartTerminal
        | Op::ListRunScripts
        | Op::StopTerminal
        | Op::FocusDockTab
        | Op::FocusPanel
        | Op::FocusWorkspace
        | Op::SetWorkspaceStatus
        | Op::MergePullRequest
        | Op::GetWorkspaceStatus
        | Op::GetWorkspaceDiff
        | Op::GetDiffComments
        | Op::AddDiffComments
        | Op::ResolveDiffComments => json!({"workspaceId": workspace}),
        Op::CreateWorkspace => {
            json!({"projectId": project_of(relation.workspace()).id.to_string()})
        }
        _ => json!({}),
    };
    call_with(op, target(origin, relation), extra)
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

/// The answer as a table cell.
fn cell(answer: &Result<&[ConfirmKind], Envelope>) -> String {
    match answer {
        Ok([]) => "allow".to_owned(),
        Ok(asks) => format!(
            "confirm:{}",
            asks.iter()
                .map(|kind| match kind {
                    ConfirmKind::ControlWrite => "write",
                    ConfirmKind::Peer => "peer",
                    ConfirmKind::Frontier => "frontier",
                    ConfirmKind::AppSettings => "settings",
                })
                .collect::<Vec<_>>()
                .join("+")
        ),
        Err(envelope) => format!(
            "refuse:{}",
            serde_json::to_value(envelope.code)
                .ok()
                .and_then(|code| code.as_str().map(str::to_owned))
                .unwrap_or_default()
        ),
    }
}

/// A table of `rows`, one per op and audience, under `columns`.
fn table<'a>(
    columns: impl IntoIterator<Item = &'a str>,
    ops: impl Iterator<Item = Op>,
    row: impl Fn(Op, &Origin) -> Vec<String>,
) -> String {
    let mut text = String::from("op\taudience");
    for name in columns {
        let _ = write!(text, "\t{name}");
    }
    text.push('\n');
    for op in ops {
        for (who, origin) in audiences() {
            let _ = writeln!(
                text,
                "{}\t{who}\t{}",
                op.name(),
                row(op, &origin).join("\t")
            );
        }
    }
    text
}

/// Holds `matrix` against the golden file `name`, which `GOLDEN_UPDATE=1`
/// rewrites.
fn golden(name: &str, matrix: &str) {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures")
        .join(name);
    if std::env::var_os("GOLDEN_UPDATE").is_some() {
        std::fs::write(&path, matrix).unwrap_or_else(|error| panic!("{error}"));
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

#[test]
fn every_op_for_every_audience_and_moment_is_the_golden_matrix() {
    let columns = moments().map(|(name, _)| name);
    let matrix = table(columns, Op::ALL.into_iter(), |op, origin| {
        moments()
            .map(|(_, moment)| match moment {
                None => cell(&withheld(&audience(origin), op, origin.spelling).map(|()| &[][..])),
                Some(moment) => {
                    let args = sample(op, target(origin, Relation::Own));
                    let seen = seen(origin, &args, Relation::Own, moment);
                    cell(&decide(origin, &args, &seen))
                }
            })
            .to_vec()
    });
    golden("policy-matrix.tsv", &matrix);
}

#[test]
fn whose_thing_a_call_names_is_the_golden_matrix() {
    let trusted = Moment {
        plan: false,
        afk: false,
        mode: PermissionMode::WorkspaceTrusted,
    };
    let columns = RELATIONS.map(|(name, _)| name);
    let named = Op::ALL.into_iter().filter(|op| {
        let names = naming(*op, &by("root"), Relation::Own);
        let names = names.names();
        names.workspace.is_some() || names.project.is_some() || !names.sessions.is_empty()
    });
    let matrix = table(columns, named, |op, origin| {
        RELATIONS
            .map(|(_, relation)| {
                let args = naming(op, origin, relation);
                let seen = seen(origin, &args, relation, trusted);
                cell(&decide(origin, &args, &seen))
            })
            .to_vec()
    });
    golden("reach-matrix.tsv", &matrix);
}

/// The ops `of` is withheld from that `than` isn't.
fn refused_beyond(of: &Origin, than: &Origin) -> Vec<&'static str> {
    let refused = |origin: &Origin, op| withheld(&audience(origin), op, origin.spelling).is_err();
    Op::ALL
        .into_iter()
        .filter(|op| refused(of, *op) && !refused(than, *op))
        .map(Op::name)
        .collect()
}

#[test]
fn the_sets_hold_their_counts() {
    let root = by("root");
    assert_eq!(refused_beyond(&by("leaf"), &root).len(), 21);
    assert_eq!(refused_beyond(&by("unproven-leaf"), &root).len(), 21);
    assert_eq!(refused_beyond(&by("manager"), &root).len(), 16);
    assert_eq!(refused_beyond(&by("root-native"), &root).len(), 5);
    assert_eq!(
        refused_beyond(&by("terminal"), &root),
        ["setName", "setSummary", "askUserQuestion", "exitPlanMode"]
    );
    assert_eq!(
        refused_beyond(&root, &by("concierge")),
        [
            "focusWorkspace",
            "createWorkspace",
            "listProjects",
            "getAppSettings",
            "updateAppSettings"
        ]
    );
    assert_eq!(refused_beyond(&by("review"), &root), ["startReview"]);
    assert_eq!(refused_beyond(&by("peer"), &root), Vec::<&str>::new());
    let concierge_withheld: Vec<_> = refused_beyond(&by("concierge"), &by("terminal"));
    for op in &concierge_withheld {
        let op = Op::from_name(op).unwrap_or_else(|| panic!("{op}"));
        assert!(op.def().withheld.has(Withheld::CONCIERGE), "{op:?}");
    }
    for (who, origin) in audiences() {
        assert!(
            withheld(&audience(&origin), Op::RecallMemory, origin.spelling).is_err(),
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

/// The code `origin` is refused `op` with before its arguments, if it is.
fn withheld_code(origin: &Origin, op: Op) -> Option<Code> {
    withheld(&audience(origin), op, origin.spelling)
        .err()
        .map(|envelope| envelope.code)
}

#[test]
fn the_concierge_holds_its_38_tools_and_none_of_the_14() {
    let concierge = audience(&by("concierge"));
    let listed: Vec<_> = Op::ALL
        .into_iter()
        .filter(|op| listed(&concierge, *op))
        .filter_map(Op::tool)
        .collect();
    assert_eq!(listed, CONCIERGE_TOOLS);
    let refused: Vec<_> = ensemblr_control::table::withheld_by(Withheld::CONCIERGE).collect();
    assert_eq!(refused.len(), 14);
    for op in refused {
        assert_eq!(
            withheld_code(&by("concierge"), op),
            Some(Code::DeniedScope),
            "{op:?}"
        );
    }
    let concierge_only = [
        Op::FocusWorkspace,
        Op::CreateWorkspace,
        Op::ListProjects,
        Op::GetAppSettings,
        Op::UpdateAppSettings,
    ];
    for (who, origin) in audiences() {
        for op in concierge_only {
            let allowed = withheld_code(&origin, op).is_none();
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
    let args = sample(Op::UpdateAppSettings, 0);
    for (_, moment) in moments() {
        let Some(moment) = moment else { continue };
        let seen = seen(&concierge, &args, Relation::Own, moment);
        assert_eq!(
            decide(&concierge, &args, &seen),
            Ok(&[ConfirmKind::AppSettings][..]),
            "{moment:?}"
        );
    }
}

#[test]
fn the_concierge_may_not_start_a_peer_in_any_mode() {
    let concierge = by("concierge");
    let peer = call_with(
        Op::StartConversation,
        0,
        json!({"peer": true, "title": "Docs"}),
    );
    for (name, moment) in moments() {
        let Some(moment) = moment else { continue };
        let seen = seen(&concierge, &peer, Relation::Own, moment);
        let refused = decide(&concierge, &peer, &seen).map_err(|envelope| envelope.code);
        assert_eq!(refused, Err(Code::DeniedScope), "{name}");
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
        if bridge_ops.contains(&op) {
            assert_eq!(withheld_code(&bridge, op), None, "{op:?}");
        } else {
            assert_eq!(
                withheld_code(&bridge, op),
                Some(Code::DeniedScope),
                "{op:?}"
            );
            refused += 1;
        }
        assert!(!listed(&audience(&bridge), op), "the Bridge lists no tools");
    }
    assert_eq!(refused, 65);
    for (who, origin) in audiences().into_iter().filter(|(who, _)| *who != "bridge") {
        for op in bridge_ops {
            let code = if who == "automation" {
                Code::DeniedPermission
            } else {
                Code::DeniedScope
            };
            assert_eq!(withheld_code(&origin, op), Some(code), "{who} {op:?}");
        }
    }
    assert_eq!(
        ensemblr_control::describe::instructions(&audience(&bridge), Spelling::Bare),
        "",
        "the Bridge reads no playbook"
    );
}

#[test]
fn native_roots_can_read_model_preferences_without_ensemblr_spawn_tools() {
    let native = audience(&by("root-native"));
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
        let expected = (!AUTOMATION_OPS.contains(&op)).then_some(Code::DeniedPermission);
        assert_eq!(withheld_code(&automation, op), expected, "{op:?}");
    }
    let automation = audience(&automation);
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

const AFK: Moment = Moment {
    plan: false,
    afk: true,
    mode: PermissionMode::WorkspaceTrusted,
};

/// What `decide` answers `origin` for `args` at `moment`, what is named being
/// its own, with a frontier model named if `frontier`.
fn answered(
    origin: &Origin,
    args: &OpArgs,
    moment: Moment,
    frontier: bool,
) -> Result<&'static [ConfirmKind], Envelope> {
    let seen = Seen {
        frontier,
        ..seen(origin, args, Relation::Own, moment)
    };
    decide(origin, args, &seen)
}

/// The code and sentence `answer` refused with.
fn refusal(answer: Result<&[ConfirmKind], Envelope>) -> (Code, String) {
    let refused = answer.map(|asks| asks.to_vec());
    refused.map_or_else(
        |envelope| (envelope.code, envelope.error),
        |asks| panic!("allowed, asking {asks:?}"),
    )
}

#[test]
fn a_frontier_model_and_a_peer_are_refused_to_the_automation_origin_as_afk_refuses_them() {
    let automation = by("automation");
    let plain = sample(Op::StartConversation, 0);
    let peer = call_with(
        Op::StartConversation,
        0,
        json!({"peer": true, "title": "Docs"}),
    );
    for answer in [
        answered(&automation, &plain, AFK, true),
        answered(&automation, &peer, AFK, false),
    ] {
        assert_eq!(refusal(answer).0, Code::DeniedPermission);
    }
    assert_eq!(answered(&automation, &plain, AFK, false), Ok(&[][..]));
    let write = sample(Op::CreateWorkspace, 0);
    assert_eq!(answered(&automation, &write, AFK, false), Ok(&[][..]));
}

#[test]
fn a_peer_and_a_frontier_model_always_ask_and_afk_refuses_them() {
    let root = by("root");
    let trusted = Moment { afk: false, ..AFK };
    let plain = sample(Op::StartConversation, 0);
    let peer = call_with(
        Op::StartConversation,
        0,
        json!({"peer": true, "title": "Docs"}),
    );
    assert_eq!(
        answered(&root, &peer, trusted, false),
        Ok(&[ConfirmKind::Peer][..])
    );
    assert_eq!(
        answered(&root, &plain, trusted, true),
        Ok(&[ConfirmKind::Frontier][..])
    );
    assert_eq!(
        answered(&root, &peer, trusted, true),
        Ok(&[ConfirmKind::Peer, ConfirmKind::Frontier][..])
    );
    for answer in [
        answered(&root, &peer, AFK, false),
        answered(&root, &plain, AFK, true),
    ] {
        assert_eq!(refusal(answer).0, Code::DeniedPermission);
    }
}

#[test]
fn cutting_a_worktree_is_refused_while_planning_where_a_plain_spawn_is_not() {
    let root = by("root");
    let at = |plan, mode| Moment {
        plan,
        afk: false,
        mode,
    };
    let planning = at(true, PermissionMode::WorkspaceTrusted);
    let plain = sample(Op::StartConversation, 0);
    let cutting = call_with(
        Op::StartConversation,
        0,
        json!({"worktree": " new ", "worktreeName": "parser"}),
    );
    assert_eq!(answered(&root, &plain, planning, false), Ok(&[][..]));
    let refused = answered(&root, &cutting, planning, false);
    assert_eq!(refusal(refused).0, Code::DeniedScope);
    for (mode, expected) in [
        (PermissionMode::WorkspaceTrusted, Ok(&[][..])),
        (
            PermissionMode::ApprovalRequired,
            Ok(&[ConfirmKind::ControlWrite][..]),
        ),
        (PermissionMode::ReadOnly, Err(Code::DeniedPermission)),
    ] {
        let answer = answered(&root, &cutting, at(false, mode), false);
        assert_eq!(
            answer.map_err(|envelope| envelope.code),
            expected,
            "{mode:?}"
        );
    }
}

#[test]
fn a_planning_root_follows_up_only_a_planning_conversation() {
    let root = by("root");
    let planning = Moment {
        plan: true,
        afk: false,
        mode: PermissionMode::WorkspaceTrusted,
    };
    let args = sample(Op::SendFollowUp, target(&root, Relation::Own));
    let mut seen = seen(&root, &args, Relation::Own, planning);
    assert_eq!(refusal(decide(&root, &args, &seen)).0, Code::DeniedScope);
    seen.sessions[0].planning = true;
    assert_eq!(decide(&root, &args, &seen), Ok(&[][..]));
}

#[test]
fn a_refusal_names_the_tool_as_the_caller_holds_it() {
    let read_only = Moment {
        plan: false,
        afk: false,
        mode: PermissionMode::ReadOnly,
    };
    let args = sample(Op::FocusTab, 10);
    for (spelling, tool) in [
        (Spelling::Mcp, "`mcp__ensemblr__ensemblr_focus_tab`"),
        (Spelling::Bare, "`ensemblr_focus_tab`"),
    ] {
        let origin = Origin {
            spelling,
            ..by("root")
        };
        let (_, error) = refusal(answered(&origin, &args, read_only, false));
        assert!(error.contains(tool), "{error}");
    }
}

#[test]
fn a_lasting_refusal_comes_before_a_passing_one() {
    let at = |plan, afk, mode| Moment { plan, afk, mode };
    let trusted = PermissionMode::WorkspaceTrusted;
    let read_only = PermissionMode::ReadOnly;
    let merge = |relation| naming(Op::MergePullRequest, &by("root"), relation);
    let elsewhere = merge(Relation::OtherWorkspace);
    let own = merge(Relation::Own);
    let said =
        |who: &str, args: &OpArgs, moment| refusal(answered(&by(who), args, moment, false)).1;

    let withheld = said("leaf", &elsewhere, at(true, true, read_only));
    assert!(withheld.contains("isn't open to a sub-agent"), "{withheld}");
    for moment in [
        at(true, false, trusted),
        at(false, true, trusted),
        at(false, false, read_only),
    ] {
        let out_of_reach = said("root", &elsewhere, moment);
        assert!(
            out_of_reach.contains("changes only your own workspace"),
            "{out_of_reach}"
        );
    }
    let planning = said("root", &own, at(true, true, read_only));
    assert!(planning.contains("outside the plan"), "{planning}");
    let away = said("root", &own, at(false, true, read_only));
    assert!(away.contains("Merging is the user's"), "{away}");
    let forbidden = said("root", &own, at(false, false, read_only));
    assert!(forbidden.contains("changes the workspace"), "{forbidden}");
}

/// What `reach` says to `origin` of `args` about `seen`.
fn reached(origin: &Origin, args: &OpArgs, seen: &Seen) -> Option<String> {
    reach(origin, args, seen).err().map(|envelope| {
        assert_eq!(envelope.code, Code::DeniedScope, "{}", envelope.error);
        envelope.error
    })
}

#[test]
fn an_unlinked_project_is_named_to_a_concierge_and_never_to_an_automation_run() {
    let tabs = naming(Op::ListTabs, &by("concierge"), Relation::Unlinked);
    let said = |who: &str| {
        let origin = by(who);
        let seen = seen(&origin, &tabs, Relation::Unlinked, AFK);
        reached(&origin, &tabs, &seen).unwrap_or_else(|| panic!("{who} is refused"))
    };
    assert!(said("concierge").starts_with("Secret isn't linked"));
    let automation = said("automation");
    assert!(automation.contains("automation run"), "{automation}");
    assert!(!automation.contains("Secret"), "{automation}");
}

#[test]
fn an_unrecorded_id_passes() {
    let concierge = by("concierge");
    let create = naming(Op::CreateWorkspace, &concierge, Relation::Unlinked);
    let mut seen = seen(&concierge, &create, Relation::Unlinked, AFK);
    seen.projects[0].name = None;
    assert_eq!(reached(&concierge, &create, &seen), None);
    let automation = by("automation");
    assert!(reached(&automation, &create, &seen).is_some());

    let root = by("root");
    let close = sample(Op::CloseTab, 10);
    let unrecorded = Seen {
        sessions: Vec::new(),
        projects: Vec::new(),
        ..self::seen(&root, &close, Relation::Own, AFK)
    };
    assert_eq!(reached(&by("manager"), &close, &unrecorded), None);
}

#[test]
fn a_wait_that_cant_end_is_refused() {
    let child_of =
        |parent: u128, of: &Lineage| Lineage::spawned(id(parent), Some(of), true, SpawnKind::Child);
    let manager = by("manager").lineage;
    let cases = [
        ("root", CALLER, Lineage::ROOT, vec![], Some("it is you")),
        (
            "peer",
            1,
            Lineage::ROOT,
            vec![],
            Some("it is waiting on you"),
        ),
        (
            "leaf",
            12,
            child_of(2, &manager),
            vec![2, 1],
            Some("another branch of your tree"),
        ),
        ("root", 30, child_of(20, &manager), vec![20, CALLER], None),
        (
            "manager",
            10,
            child_of(CALLER, &manager),
            vec![CALLER, 1],
            None,
        ),
    ];
    for (who, target, lineage, above, why) in cases {
        let origin = by(who);
        let args = sample(Op::WaitForAgents, target);
        let mut seen = seen(&origin, &args, Relation::Own, AFK);
        seen.sessions = vec![SeenSession {
            id: id(target),
            workspace: id(OWN),
            lineage,
            planning: false,
            above: above.into_iter().map(id).collect(),
        }];
        let error = reached(&origin, &args, &seen);
        match why {
            Some(why) => assert!(
                error.as_deref().is_some_and(|error| error.contains(why)),
                "{who} {target}: {error:?}"
            ),
            None => assert_eq!(error, None, "{who} {target}"),
        }
    }
}

#[test]
fn a_spawns_options_are_refused_by_role() {
    let start = |extra: Value| call_with(Op::StartConversation, 10, extra);
    let cases = [
        (
            "concierge",
            json!({"peer": true, "title": "Docs"}),
            "can't start a peer",
        ),
        (
            "automation",
            json!({"chatTabId": id::<SessionId>(10).to_string()}),
            "leave out `chatTabId`",
        ),
        (
            "manager",
            json!({"peer": true, "title": "Docs"}),
            "only fresh sub-agents",
        ),
        (
            "manager",
            json!({"chatTabId": id::<SessionId>(10).to_string()}),
            "only fresh sub-agents",
        ),
        (
            "manager",
            json!({"planMode": false}),
            "only fresh sub-agents",
        ),
        (
            "manager",
            json!({"afkMode": false}),
            "only fresh sub-agents",
        ),
        ("root", json!({"planMode": true}), "are the Concierge's"),
        ("terminal", json!({"afkMode": true}), "are the Concierge's"),
        (
            "manager",
            json!({"worktree": "new"}),
            "cuts or picks a worktree",
        ),
    ];
    for (who, extra, sentence) in cases {
        let origin = by(who);
        let args = start(extra.clone());
        let seen = seen(&origin, &args, Relation::Own, AFK);
        let error = reached(&origin, &args, &seen);
        assert!(
            error
                .as_deref()
                .is_some_and(|error| error.contains(sentence)),
            "{who} {extra}: {error:?}"
        );
    }
    for (who, extra) in [
        ("concierge", json!({"planMode": true})),
        ("automation", json!({"afkMode": true})),
        ("root", json!({"planMode": false, "worktree": "new"})),
        ("manager", json!({})),
    ] {
        let origin = by(who);
        let args = start(extra.clone());
        let seen = seen(&origin, &args, Relation::Own, AFK);
        assert_eq!(reached(&origin, &args, &seen), None, "{who} {extra}");
    }
}
