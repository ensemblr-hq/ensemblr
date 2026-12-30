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

#[path = "policy_matrix/cases.rs"]
mod cases;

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
        memory: ensemblr_control::audience::MemoryUse::Off,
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
        Op::SaveMemory => json!({
            "name": "x", "type": "user", "description": "x", "text": "x", "place": "repository",
        }),
        Op::DeleteMemory => json!({"id": "x", "place": "repository"}),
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
