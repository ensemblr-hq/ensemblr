//! [`gate`] over moment × call: every tool kind in the five moments that
//! matter (none, Plan Mode, Read only, AFK, Plan Mode in a Read only
//! Workspace), then the trust lists, a descendant, the Harnesses' own
//! spellings, linked directories and the queue.

use std::path::{Path, PathBuf};

use ensemblr_core::HarnessId;
use ensemblr_core::permission::{PermissionMode, RefuseReason};
use ensemblr_core::queue::QueueSettings;
use ensemblr_policy::reason;
use ensemblr_policy::{Call, Gate, Moment, Refusal, Role, Spelling, gate};
use serde_json::{Value, json};

/// What a row expects.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Expect {
    Pass,
    Refuse(RefuseReason),
    Submit,
}

use Expect::{Pass, Refuse, Submit};

/// A root Claude Code Session with no mode on.
fn base() -> Moment<'static> {
    Moment {
        stopped: false,
        plan: false,
        afk: false,
        mode: PermissionMode::WorkspaceTrusted,
        role: Role::Root,
        harness: HarnessId::ClaudeCode,
        spelling: Spelling::Mcp,
        trusted: &[],
        queue: None,
        linked: &[],
        worktree: Path::new("/home/u/proj"),
        root: None,
        connectors: &[],
        annotated: &[],
    }
}

/// The five moments, in the order of a row's expectations.
fn moments() -> [(&'static str, Moment<'static>); 5] {
    [
        ("none", base()),
        (
            "plan",
            Moment {
                plan: true,
                ..base()
            },
        ),
        (
            "read only",
            Moment {
                mode: PermissionMode::ReadOnly,
                ..base()
            },
        ),
        (
            "afk",
            Moment {
                afk: true,
                ..base()
            },
        ),
        (
            "plan + read only",
            Moment {
                plan: true,
                mode: PermissionMode::ReadOnly,
                ..base()
            },
        ),
    ]
}

/// The row expectation `answer` matches.
fn outcome(answer: &Gate) -> Expect {
    match answer {
        Gate::Pass => Pass,
        Gate::Refuse(refusal) => Refuse(refusal.code),
        Gate::SubmitPlan { .. } => Submit,
        Gate::Stopped => panic!("no Stop holds"),
        Gate::AskFirst { server } => panic!("no Connector is set, yet `{server}` asked first"),
    }
}

fn judge(moment: &Moment<'_>, tool: &str, input: &Value, sub_agent: bool) -> Gate {
    gate(
        moment,
        &Call {
            tool,
            input,
            sub_agent,
        },
    )
}

const PLAN: RefuseReason = RefuseReason::PlanMode;
const READ: RefuseReason = RefuseReason::ReadOnly;
const UNVOUCHED: RefuseReason = RefuseReason::Unvouched;

/// One call: its tool, input, whether a sub-agent made it, and what each
/// of [`moments`] answers.
type Row = (&'static str, Value, bool, [Expect; 5]);

/// All rows of the gate table.
///
/// # Returns
///
/// The first half followed by the second.
fn rows() -> Vec<Row> {
    let mut rows = rows_first_half();
    rows.extend(rows_second_half());
    rows
}

/// The first half of the gate table.
///
/// # Returns
///
/// The rows from the reads up to the split.
fn rows_first_half() -> Vec<Row> {
    let mut rows = rows_first_half_head();
    rows.extend(rows_first_half_tail());
    rows
}

/// The first part of `rows_first_half`.
///
/// # Returns
///
/// Its leading rows.
fn rows_first_half_head() -> Vec<Row> {
    vec![
        ("Read", json!({"file_path": "a.rs"}), false, [Pass; 5]),
        ("Grep", json!({"pattern": "x"}), false, [Pass; 5]),
        ("LSP", json!({}), false, [Pass; 5]),
        // A skill's `!` lines run commands as it loads, so it isn't a read.
        (
            "Skill",
            json!({"skill": "release"}),
            false,
            [
                Pass,
                Refuse(UNVOUCHED),
                Refuse(UNVOUCHED),
                Pass,
                Refuse(UNVOUCHED),
            ],
        ),
        ("WebFetch", json!({"url": "https://x"}), false, [Pass; 5]),
        ("TodoWrite", json!({"todos": []}), false, [Pass; 5]),
        (
            "Edit",
            json!({"file_path": "src/a.rs"}),
            false,
            [Pass, Refuse(PLAN), Refuse(READ), Pass, Refuse(PLAN)],
        ),
        (
            "NotebookEdit",
            json!({"notebook_path": "a.ipynb"}),
            false,
            [Pass, Refuse(PLAN), Refuse(READ), Pass, Refuse(PLAN)],
        ),
        (
            "Write",
            json!([]),
            false,
            [Pass, Refuse(PLAN), Refuse(READ), Pass, Refuse(PLAN)],
        ),
        ("Bash", json!({"command": "git status"}), false, [Pass; 5]),
        (
            "Bash",
            json!({"command": "rm -rf target"}),
            false,
            [Pass, Refuse(PLAN), Refuse(READ), Pass, Refuse(PLAN)],
        ),
    ]
}

/// The last part of `rows_first_half`.
///
/// # Returns
///
/// Its trailing rows.
fn rows_first_half_tail() -> Vec<Row> {
    vec![
        (
            "Bash",
            json!({"command": "git push --force"}),
            false,
            [
                Pass,
                Refuse(PLAN),
                Refuse(READ),
                Refuse(RefuseReason::AfkHistory),
                Refuse(PLAN),
            ],
        ),
        (
            "Bash",
            json!({"command": "glab mr view 12 --comments"}),
            false,
            [Pass; 5],
        ),
        (
            "Bash",
            json!({"command": "glab variable list"}),
            false,
            [
                Pass,
                Refuse(PLAN),
                Refuse(READ),
                Refuse(RefuseReason::AfkHistory),
                Refuse(PLAN),
            ],
        ),
        (
            "Bash",
            json!({"command": "glab mr merge 12 --squash"}),
            false,
            [
                Pass,
                Refuse(PLAN),
                Refuse(READ),
                Refuse(RefuseReason::AfkHistory),
                Refuse(PLAN),
            ],
        ),
        (
            "Bash",
            Value::Null,
            false,
            [Pass, Refuse(PLAN), Refuse(READ), Pass, Refuse(PLAN)],
        ),
        (
            "Monitor",
            json!({"url": "ws://localhost:1"}),
            false,
            [Pass, Refuse(PLAN), Refuse(READ), Pass, Refuse(PLAN)],
        ),
        (
            "Monitor",
            json!({"command": "tail -f log"}),
            false,
            [Pass; 5],
        ),
        ("KillShell", json!({"shell_id": "1"}), false, [Pass; 5]),
        (
            "EnterWorktree",
            json!({}),
            false,
            [Pass, Refuse(PLAN), Refuse(READ), Pass, Refuse(PLAN)],
        ),
        ("Task", json!({"prompt": "look"}), false, [Pass; 5]),
        (
            "AskUserQuestion",
            json!({"questions": []}),
            false,
            [Pass, Pass, Pass, Refuse(RefuseReason::Afk), Pass],
        ),
        (
            "AskUserQuestion",
            json!({"questions": []}),
            true,
            [
                Pass,
                Refuse(RefuseReason::Descendant),
                Pass,
                Refuse(RefuseReason::Afk),
                Refuse(RefuseReason::Descendant),
            ],
        ),
    ]
}

/// The second half of the gate table.
///
/// # Returns
///
/// The rows after the split.
fn rows_second_half() -> Vec<Row> {
    let mut rows = rows_second_half_head();
    rows.extend(rows_second_half_tail());
    rows
}

/// The first part of `rows_second_half`.
///
/// # Returns
///
/// Its leading rows.
fn rows_second_half_head() -> Vec<Row> {
    vec![
        (
            "ExitPlanMode",
            json!({"plan": "# Parser\n\n1. Lex."}),
            false,
            [
                Refuse(RefuseReason::NotPlanning),
                Submit,
                Refuse(RefuseReason::NotPlanning),
                Refuse(RefuseReason::NotPlanning),
                Submit,
            ],
        ),
        (
            "ExitPlanMode",
            json!({"plan": "# Parser"}),
            true,
            [
                Refuse(RefuseReason::NotPlanning),
                Refuse(RefuseReason::Descendant),
                Refuse(RefuseReason::NotPlanning),
                Refuse(RefuseReason::NotPlanning),
                Refuse(RefuseReason::Descendant),
            ],
        ),
        (
            "ExitPlanMode",
            json!({"plan": "  "}),
            false,
            [
                Refuse(RefuseReason::NotPlanning),
                Refuse(PLAN),
                Refuse(RefuseReason::NotPlanning),
                Refuse(RefuseReason::NotPlanning),
                Refuse(PLAN),
            ],
        ),
        (
            "EnterPlanMode",
            json!({}),
            false,
            [Refuse(RefuseReason::PlanEnter); 5],
        ),
        (
            "mcp__ensemblr__ensemblr_run_queued",
            json!({"command": "cargo test"}),
            false,
            [Pass; 5],
        ),
        (
            "ensemblr_run_queued",
            json!({}),
            false,
            [
                Pass,
                Refuse(UNVOUCHED),
                Refuse(UNVOUCHED),
                Pass,
                Refuse(UNVOUCHED),
            ],
        ),
    ]
}

/// The last part of `rows_second_half`.
///
/// # Returns
///
/// Its trailing rows.
fn rows_second_half_tail() -> Vec<Row> {
    vec![
        (
            "mcp__docs__search",
            json!({}),
            false,
            [
                Pass,
                Refuse(UNVOUCHED),
                Refuse(UNVOUCHED),
                Pass,
                Refuse(UNVOUCHED),
            ],
        ),
        (
            "mcp__github__merge_pull_request",
            json!({}),
            false,
            [
                Pass,
                Refuse(UNVOUCHED),
                Refuse(UNVOUCHED),
                Refuse(RefuseReason::AfkHistory),
                Refuse(UNVOUCHED),
            ],
        ),
        (
            "mcp__gitlab__accept_merge_request",
            json!({}),
            false,
            [
                Pass,
                Refuse(UNVOUCHED),
                Refuse(UNVOUCHED),
                Refuse(RefuseReason::AfkHistory),
                Refuse(UNVOUCHED),
            ],
        ),
        (
            "mcp__gitlab__list_merge_requests",
            json!({}),
            false,
            [
                Pass,
                Refuse(UNVOUCHED),
                Refuse(UNVOUCHED),
                Pass,
                Refuse(UNVOUCHED),
            ],
        ),
        (
            "Workflow",
            json!({}),
            false,
            [
                Pass,
                Refuse(UNVOUCHED),
                Refuse(UNVOUCHED),
                Pass,
                Refuse(UNVOUCHED),
            ],
        ),
        (
            "PowerShell",
            json!({"command": "ls"}),
            false,
            [
                Pass,
                Refuse(UNVOUCHED),
                Refuse(UNVOUCHED),
                Pass,
                Refuse(UNVOUCHED),
            ],
        ),
    ]
}

#[test]
fn gate_table() {
    let mut wrong = Vec::new();
    for (tool, input, sub_agent, expected) in &rows() {
        for ((name, moment), expected) in moments().iter().zip(expected) {
            let answer = judge(moment, tool, input, *sub_agent);
            if outcome(&answer) != *expected {
                wrong.push(format!(
                    "{tool} {input} (sub-agent {sub_agent}) in {name}: expected {expected:?}, got \
                     {answer:?}"
                ));
            }
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

#[test]
fn a_planning_root_submits_its_plan_with_its_title() {
    let moment = Moment {
        plan: true,
        ..base()
    };
    let input = json!({"plan": "# Parser\n\n1. Lex.", "title": "Parser"});
    assert_eq!(
        judge(&moment, "ExitPlanMode", &input, false),
        Gate::SubmitPlan {
            title: Some("Parser".to_owned()),
            plan: "# Parser\n\n1. Lex.".to_owned(),
        }
    );
}

/// Checks the plan submission guidance and the fallback for each caller.
#[test]
fn refusals_end_with_what_this_caller_can_do() {
    let input = json!({"file_path": "a.rs"});
    let message =
        |moment: Moment<'_>, sub_agent: bool| match judge(&moment, "Write", &input, sub_agent) {
            Gate::Refuse(refusal) => refusal.message,
            other => panic!("{other:?}"),
        };
    let plan = Moment {
        plan: true,
        ..base()
    };

    let claude = message(plan, false);
    assert!(claude.contains("`mcp__ensemblr__ensemblr_exit_plan_mode`"));
    assert!(claude.contains("final message"));
    assert!(!claude.contains("`ExitPlanMode`"));
    let codex = message(
        Moment {
            harness: HarnessId::Codex,
            ..plan
        },
        false,
    );
    assert!(
        codex.contains("`mcp__ensemblr__ensemblr_exit_plan_mode`"),
        "{codex}"
    );
    assert!(codex.contains("final message"), "{codex}");
    let pi = message(
        Moment {
            harness: HarnessId::Pi,
            spelling: Spelling::Bare,
            ..plan
        },
        false,
    );
    assert!(pi.contains("`ensemblr_exit_plan_mode`"), "{pi}");
    assert!(message(plan, true).ends_with(reason::DESCENDANT));
    assert!(
        message(
            Moment {
                role: Role::Manager,
                ..plan
            },
            false
        )
        .ends_with(reason::DESCENDANT)
    );
    assert!(
        message(
            Moment {
                mode: PermissionMode::ReadOnly,
                ..base()
            },
            false
        )
        .ends_with(reason::READ_ONLY)
    );
}

#[test]
fn a_planning_descendant_neither_submits_nor_asks() {
    let manager = Moment {
        plan: true,
        role: Role::Manager,
        ..base()
    };
    for (tool, input) in [
        ("ExitPlanMode", json!({"plan": "# P"})),
        ("AskUserQuestion", json!({"questions": []})),
    ] {
        assert_eq!(
            outcome(&judge(&manager, tool, &input, false)),
            Refuse(RefuseReason::Descendant),
            "{tool}"
        );
    }
}

#[test]
fn the_trust_list_clears_only_what_nothing_else_knows_on_its_own_harness() {
    let trusted = [
        "mcp__docs__search".to_owned(),
        "Workflow".to_owned(),
        "web_search".to_owned(),
        "bash".to_owned(),
        "mcp".to_owned(),
        "Write".to_owned(),
        "Skill".to_owned(),
    ];
    let claude = Moment {
        plan: true,
        trusted: &trusted,
        ..base()
    };
    let pi = Moment {
        harness: HarnessId::Pi,
        spelling: Spelling::Bare,
        ..claude
    };
    let codex = Moment {
        harness: HarnessId::Codex,
        ..claude
    };
    let none = json!({});
    let cases: [(&Moment<'_>, &str, Expect); 15] = [
        (&claude, "mcp__docs__search", Pass),
        (&claude, "Workflow", Refuse(UNVOUCHED)),
        (&claude, "Skill", Pass),
        (&codex, "Skill", Refuse(UNVOUCHED)),
        // A Pi extension's tool that only looks like a control tool.
        (&pi, "ensemblr_sync", Refuse(UNVOUCHED)),
        (&claude, "Write", Refuse(PLAN)),
        (&pi, "web_search", Pass),
        (&pi, "mcp__docs__search", Pass),
        (&pi, "bash", Refuse(UNVOUCHED)),
        (&pi, "mcp", Refuse(UNVOUCHED)),
        (&pi, "Write", Refuse(PLAN)),
        (&pi, "ensemblr_exit_plan_mode", Pass),
        (&pi, "mcp__ensemblr__ensemblr_list_tabs", Pass),
        (&codex, "mcp__docs__search", Refuse(UNVOUCHED)),
        (&codex, "mcp__ensemblr__ensemblr_list_tabs", Pass),
    ];
    for (moment, tool, expected) in cases {
        assert_eq!(
            outcome(&judge(moment, tool, &none, false)),
            expected,
            "{tool} on {:?}",
            moment.harness
        );
    }
}

#[test]
fn a_bare_name_is_a_control_tool_only_for_an_op_the_control_layer_serves() {
    assert!(Spelling::Bare.controls("ensemblr_list_tabs"));
    assert!(Spelling::Bare.controls("ensemblr_send_follow_up"));
    assert!(!Spelling::Bare.controls("ensemblr_sync"));
    assert!(!Spelling::Bare.controls("ensemblr_"));
    assert!(!Spelling::Bare.controls("ensemblr_listTabs"));
    assert!(Spelling::Mcp.controls("mcp__ensemblr__ensemblr_list_tabs"));
    assert!(!Spelling::Mcp.controls("ensemblr_list_tabs"));
    let pi = Moment {
        harness: HarnessId::Pi,
        spelling: Spelling::Bare,
        ..base()
    };
    assert_eq!(
        outcome(&judge(&pi, "ensemblr_sync", &json!({}), false)),
        Pass,
        "outside a classifying mode it is an ordinary unknown tool"
    );
}

#[test]
fn a_write_under_a_linked_directory_is_refused_in_every_mode() {
    let linked = [PathBuf::from("/home/u/sibling")];
    let moment = Moment {
        linked: &linked,
        ..base()
    };
    let afk = Moment {
        afk: true,
        ..moment
    };
    let cases = [
        (
            &moment,
            "Write",
            json!({"file_path": "/home/u/sibling/a.rs"}),
            Refuse(RefuseReason::LinkedDirectory),
        ),
        (
            &moment,
            "Edit",
            json!({"file_path": "../sibling/b.rs"}),
            Refuse(RefuseReason::LinkedDirectory),
        ),
        (
            &moment,
            "Edit",
            json!({"file_path": "x.rs", "moved_from": "/home/u/sibling/old.rs"}),
            Refuse(RefuseReason::LinkedDirectory),
        ),
        (
            &afk,
            "MultiEdit",
            json!({"file_path": "/home/u/sibling/./c.rs"}),
            Refuse(RefuseReason::LinkedDirectory),
        ),
        (&moment, "Write", json!({"file_path": "src/a.rs"}), Pass),
        (
            &moment,
            "Write",
            json!({"file_path": "/home/u/siblings/a.rs"}),
            Pass,
        ),
        (
            &moment,
            "Read",
            json!({"file_path": "/home/u/sibling/a.rs"}),
            Pass,
        ),
    ];
    for (moment, tool, input, expected) in cases {
        assert_eq!(
            outcome(&judge(moment, tool, &input, false)),
            expected,
            "{tool} {input}"
        );
    }
}

#[test]
fn a_session_in_a_child_writes_only_its_worktree_and_the_roots_context() {
    let child = Moment {
        worktree: Path::new("/ens/worktrees/repo/ws/parser"),
        root: Some(Path::new("/ens/workspaces/repo/ws")),
        ..base()
    };
    let afk = Moment { afk: true, ..child };
    let other = Refuse(RefuseReason::OtherWorktree);
    let cases = [
        (&child, "Write", json!({"file_path": "src/a.rs"}), Pass),
        (
            &child,
            "Write",
            json!({"file_path": "/ens/workspaces/repo/ws/.context/notes.md"}),
            Pass,
        ),
        (
            &child,
            "Edit",
            json!({"file_path": "/ens/workspaces/repo/ws/src/a.rs"}),
            other,
        ),
        (
            &child,
            "Write",
            json!({"file_path": "../../../../workspaces/repo/ws/a.rs"}),
            other,
        ),
        (
            &child,
            "Write",
            json!({"file_path": "/ens/workspaces/repo/ws/.contextual/a.md"}),
            other,
        ),
        (
            &child,
            "Edit",
            json!({"file_path": "x.rs", "moved_from": "/ens/workspaces/repo/ws/old.rs"}),
            other,
        ),
        (
            &afk,
            "MultiEdit",
            json!({"file_path": "/ens/worktrees/repo/ws/lexer/a.rs"}),
            other,
        ),
        (
            &child,
            "Write",
            json!({"file_path": "/ens/workspaces/repo/ws-two/a.rs"}),
            Pass,
        ),
        (
            &child,
            "Read",
            json!({"file_path": "/ens/workspaces/repo/ws/src/a.rs"}),
            Pass,
        ),
    ];
    for (moment, tool, input, expected) in cases {
        assert_eq!(
            outcome(&judge(moment, tool, &input, false)),
            expected,
            "{tool} {input}"
        );
    }
}

#[test]
fn a_child_refused_a_write_in_the_root_is_told_to_report_it() {
    let child = Moment {
        worktree: Path::new("/ens/worktrees/repo/ws/parser"),
        root: Some(Path::new("/ens/workspaces/repo/ws")),
        ..base()
    };

    let Gate::Refuse(refusal) = judge(
        &child,
        "Edit",
        &json!({"file_path": "/ens/workspaces/repo/ws/src/a.rs"}),
        false,
    ) else {
        panic!("a child wrote in the root");
    };

    assert!(
        refusal
            .message
            .starts_with("`Edit` writes `/ens/workspaces/repo/ws/src/a.rs`, outside your child"),
        "{}",
        refusal.message
    );
    assert!(
        refusal
            .message
            .contains("`/ens/workspaces/repo/ws/.context/`"),
        "{}",
        refusal.message
    );
    assert!(
        refusal.message.contains("orchestrator"),
        "{}",
        refusal.message
    );
}

#[test]
fn a_heavy_command_goes_through_the_queue_only_while_it_is_served() {
    let settings = QueueSettings::default();
    let off = QueueSettings {
        enabled: false,
        ..QueueSettings::default()
    };
    let served = Moment {
        queue: Some(&settings),
        ..base()
    };
    let test = json!({"command": "cargo test -p x"});
    let Gate::Refuse(refusal) = judge(&served, "Bash", &test, false) else {
        panic!("a heavy command passed the queue");
    };
    assert_eq!(refusal.code, RefuseReason::ComputeQueue);
    assert!(
        refusal
            .message
            .contains("`mcp__ensemblr__ensemblr_run_queued`")
    );
    assert!(refusal.message.ends_with("cargo test -p x"));
    assert_eq!(
        judge(&served, "Bash", &json!({"command": "ls"}), false),
        Gate::Pass
    );
    assert_eq!(judge(&base(), "Bash", &test, false), Gate::Pass);
    let disabled = Moment {
        queue: Some(&off),
        ..base()
    };
    assert_eq!(judge(&disabled, "Bash", &test, false), Gate::Pass);
    let planning = Moment {
        plan: true,
        ..served
    };
    assert_eq!(
        outcome(&judge(&planning, "Bash", &test, false)),
        Refuse(PLAN),
        "Plan Mode answers before the queue"
    );
}

#[test]
fn a_stop_refuses_the_sessions_own_calls_and_no_sub_agents() {
    let stopped = Moment {
        stopped: true,
        ..base()
    };
    let input = json!({"file_path": "a.txt"});

    assert_eq!(judge(&stopped, "Read", &input, false), Gate::Stopped);
    assert_eq!(judge(&stopped, "Read", &input, true), Gate::Pass);
}

#[test]
fn a_moment_that_cant_be_read_is_unreachable() {
    let refusal = Refusal::unreachable();
    assert_eq!(refusal.code, RefuseReason::Unreachable);
    assert_eq!(refusal.message, reason::UNREACHABLE);
    // A call the gate can't read while classifying is refused, not passed.
    let plan = Moment {
        plan: true,
        ..base()
    };
    for (tool, input) in [
        ("Bash", json!("not an object")),
        ("Write", json!(null)),
        ("", json!({})),
        ("mcp__", json!({})),
    ] {
        assert!(
            matches!(judge(&plan, tool, &input, false), Gate::Refuse(_)),
            "{tool:?} {input}"
        );
    }
}
