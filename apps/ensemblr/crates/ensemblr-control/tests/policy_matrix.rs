//! The policy matrix (phase 12's §8 test 2): every op × the plan's ten
//! audiences × seven moments, as `decide` answers it, held in the golden
//! `fixtures/policy-matrix.tsv`. `GOLDEN_UPDATE=1` rewrites it for review.
//! The sets the plan counts (§2.4) are asserted from the same answers, and
//! `tools/list` per audience is the matrix's listed cells.

use std::fmt::Write as _;
use std::path::PathBuf;

use ensemblr_control::audience::OpFacts;
use ensemblr_control::policy::{audience, decide, listed};
use ensemblr_control::table::Withheld;
use ensemblr_control::{
    Audience, AudienceKind, ConfirmKind, Features, Moment, Op, Origin, OriginKind, Verdict,
};
use ensemblr_core::control::{Delegation, Lineage, SpawnKind};
use ensemblr_core::{HarnessId, PermissionMode, SessionId};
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

/// The plan's ten audiences, with `features`.
fn audiences_with(features: Features) -> Vec<(&'static str, Audience)> {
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
        kind: OriginKind::Concierge,
        has_chat_tab: false,
        ..session(root)
    };
    let retired = Audience {
        retired: true,
        ..audience(&concierge, features)
    };
    vec![
        ("root", audience(&session(root), features)),
        ("root-native", audience(&session(native), features)),
        ("peer", audience(&session(peer), features)),
        ("review", audience(&session(review), features)),
        ("manager", audience(&session(manager), features)),
        ("leaf", audience(&session(leaf), features)),
        ("unproven-leaf", audience(&session(unproven), features)),
        ("terminal", audience(&terminal, features)),
        ("concierge", audience(&concierge, features)),
        ("retired-concierge", retired),
    ]
}

/// The ten audiences with the flags off, as the matrix holds them.
fn audiences() -> Vec<(&'static str, Audience)> {
    audiences_with(Features::default())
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
    // With the flags on, so the flagged rows count in their role's set.
    let all = audiences_with(Features {
        tui_harnesses: true,
        architecture_diagram: true,
    });
    let by = |name: &str| {
        all.iter()
            .find(|(who, _)| *who == name)
            .map_or_else(|| panic!("{name}"), |(_, audience)| *audience)
    };
    let root = by("root");
    assert_eq!(refused_beyond(by("leaf"), root).len(), 23);
    assert_eq!(refused_beyond(by("unproven-leaf"), root).len(), 23);
    assert_eq!(refused_beyond(by("manager"), root).len(), 18);
    assert_eq!(refused_beyond(by("root-native"), root).len(), 6);
    assert_eq!(
        refused_beyond(by("terminal"), root),
        ["setName", "setSummary", "askUserQuestion", "exitPlanMode"]
    );
    assert_eq!(refused_beyond(root, by("concierge")).len(), 5);
    assert_eq!(refused_beyond(by("review"), root), ["startReview"]);
    assert_eq!(refused_beyond(by("peer"), root), Vec::<&str>::new());
    let concierge_withheld: Vec<_> = refused_beyond(by("concierge"), by("terminal"));
    for op in &concierge_withheld {
        let op = Op::from_name(op).unwrap_or_else(|| panic!("{op}"));
        assert!(op.def().withheld.has(Withheld::CONCIERGE), "{op:?}");
    }
    let retired = by("retired-concierge");
    let answered: Vec<_> = Op::ALL
        .into_iter()
        .filter(|op| decide(&retired, None, *op, &OpFacts::default()) == Verdict::Allow)
        .map(Op::name)
        .collect();
    assert_eq!(answered, ["getSessionBrief", "checkPlanModeTool"]);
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

#[test]
fn the_tool_list_is_the_listed_cells() {
    for (who, audience) in audiences() {
        let descendant = matches!(audience.kind, AudienceKind::Manager | AudienceKind::Leaf);
        for op in Op::ALL {
            let allowed = decide(&audience, None, op, &OpFacts::default()) == Verdict::Allow;
            let expected =
                allowed && op.tool().is_some() && !(descendant && op == Op::ListRunScripts);
            assert_eq!(listed(&audience, op), expected, "{who} {op:?}");
        }
    }
    let root = audiences()[0].1;
    assert!(!listed(&root, Op::LaunchHarness));
    let flagged = Audience {
        features: Features {
            tui_harnesses: true,
            architecture_diagram: true,
        },
        ..root
    };
    assert!(listed(&flagged, Op::LaunchHarness));
    assert!(listed(&flagged, Op::GetArchitectureDiagram));
}
