//! The gate's own cases; `tests/gate_table.rs` holds the table.

use std::path::{Path, PathBuf};
use std::sync::LazyLock;

use ensemblr_core::HarnessId;
use ensemblr_core::permission::{PermissionMode, RefuseReason};
use ensemblr_core::queue::QueueSettings;
use serde_json::json;

use super::{
    Call, Gate, Moment, Role, Spelling, codex_tool_label, gate, gate_with_display_name, merge_named,
};

/// The compute queue as a Machine has it unless its user says otherwise.
static QUEUE: LazyLock<QueueSettings> = LazyLock::new(QueueSettings::default);

/// A moment to judge calls in.
fn moment(plan: bool, mode: PermissionMode) -> Moment<'static> {
    Moment {
        stopped: false,
        plan,
        afk: false,
        mode,
        role: Role::Root,
        harness: HarnessId::ClaudeCode,
        spelling: Spelling::Mcp,
        trusted: &[],
        queue: &QUEUE,
        linked: &[],
        worktree: Path::new("/work"),
        root: None,
        memory_folders: &[],
        connectors: &[],
        annotated: &[],
    }
}

#[test]
fn a_sub_agent_cant_submit_its_roots_plan_through_the_control_tool() {
    let planning = moment(true, PermissionMode::WorkspaceTrusted);
    let input = json!({"plan": "# Parser"});
    let judged = |tool: &str, sub_agent: bool| {
        let call = Call {
            tool,
            input: &input,
            sub_agent,
        };
        match gate(&planning, &call) {
            Gate::Pass => None,
            Gate::Refuse(refusal) => Some(refusal.code),
            other => panic!("{other:?}"),
        }
    };

    assert_eq!(
        judged("mcp__ensemblr__ensemblr_exit_plan_mode", true),
        Some(RefuseReason::Descendant)
    );
    assert_eq!(
        judged("mcp__ensemblr__ensemblr_exit_plan_mode", false),
        None
    );
    assert_eq!(judged("mcp__ensemblr__ensemblr_list_tabs", true), None);
}

#[test]
fn a_write_while_classifying_is_refused_with_the_modes_code() {
    let input = json!({"file_path": "a.rs", "content": ""});
    let call = Call {
        tool: "Write",
        input: &input,
        sub_agent: false,
    };

    for (classifying, code) in [
        (
            moment(true, PermissionMode::WorkspaceTrusted),
            RefuseReason::PlanMode,
        ),
        (
            moment(false, PermissionMode::ReadOnly),
            RefuseReason::ReadOnly,
        ),
        (
            moment(true, PermissionMode::ReadOnly),
            RefuseReason::PlanMode,
        ),
    ] {
        let Gate::Refuse(refusal) = gate(&classifying, &call) else {
            panic!("a write passed while classifying");
        };
        assert_eq!(refusal.code, code);
        assert!(refusal.message.starts_with("`Write` writes `a.rs`."));
    }
}

#[test]
fn codex_unvouched_refusal_does_not_offer_tool_trust() {
    let tool = "mcp__plugin__get_issue";
    let call = Call {
        tool,
        input: &json!({}),
        sub_agent: false,
    };
    for (plan, mode) in [
        (true, PermissionMode::WorkspaceTrusted),
        (false, PermissionMode::ReadOnly),
    ] {
        let moment = Moment {
            harness: HarnessId::Codex,
            ..moment(plan, mode)
        };
        let Gate::Refuse(refusal) = gate(&moment, &call) else {
            panic!("an unvouched Codex tool passed");
        };
        assert_eq!(refusal.code, RefuseReason::Unvouched);
        assert!(refusal.message.contains(tool));
        assert!(!refusal.message.contains("settings"), "{}", refusal.message);
    }
}

#[test]
fn codex_hook_display_names_do_not_change_the_policy_identity() {
    let display = "mcp__ensemblr__ensemblr_get_workspace";
    let untrusted = format!("{display}`\n{}", "a".repeat(300));
    let call = Call {
        tool: "Codex MCP tool",
        input: &json!({}),
        sub_agent: false,
    };
    let moment = Moment {
        harness: HarnessId::Codex,
        ..moment(true, PermissionMode::WorkspaceTrusted)
    };
    let Gate::Refuse(refusal) = gate_with_display_name(&moment, &call, Some(&untrusted), &[])
    else {
        panic!("a display name bypassed the gate");
    };
    assert_eq!(refusal.code, RefuseReason::Unvouched);
    assert!(
        refusal
            .message
            .starts_with(&format!("Ensemblr can't vouch for `{display}"))
    );
    let quoted = refusal.message.split('`').nth(1).unwrap();
    assert_eq!(quoted.len(), 254);
    assert!(!quoted.contains('\n'));
}

#[test]
fn a_codex_tool_name_cannot_reverse_how_its_label_reads() {
    let name = "mcp__x__\u{202e}daer\u{2066}_`to\u{200b}ol";

    assert_eq!(codex_tool_label(name), "mcp__x__daer_tool");
}

#[test]
fn control_tools_are_spelled_as_the_caller_holds_them() {
    assert_eq!(
        Spelling::of(HarnessId::Pi).tool("exit_plan_mode"),
        "ensemblr_exit_plan_mode"
    );
    assert_eq!(
        Spelling::of(HarnessId::Codex).tool("run_queued"),
        "mcp__ensemblr__ensemblr_run_queued"
    );
}

#[test]
fn a_tool_named_for_merging_a_pull_or_merge_request_is_spotted() {
    for name in [
        "mcp__github__merge_pull_request",
        "mcp__gh__mergePullRequest",
        "mcp__forge__pr_merge",
        "mcp__forge__automerge_pr",
        "mcp__gitlab__merge_merge_request",
        "mcp__gitlab__accept_merge_request",
        "mcp__gitlab__mergeMergeRequest",
        "mcp__forge__merge_mr",
    ] {
        assert!(merge_named(name), "{name}");
    }
    for name in [
        "mcp__github__merge_branch",
        "mcp__github__get_pull_request",
        "mcp__gitlab__list_merge_requests",
        "mcp__gitlab__get_merge_request",
        "mcp__gitlab__create_merge_request",
        "mcp__gitlab__mergerequest_get",
    ] {
        assert!(!merge_named(name), "{name}");
    }
}

#[test]
fn entering_a_worktree_is_refused_with_the_way_to_get_one() {
    let input = json!({});
    let call = Call {
        tool: "EnterWorktree",
        input: &input,
        sub_agent: false,
    };

    let Gate::Refuse(refusal) = gate(&moment(true, PermissionMode::WorkspaceTrusted), &call) else {
        panic!("EnterWorktree passed while planning");
    };

    assert!(
        refusal
            .message
            .starts_with("`EnterWorktree` moves the session")
    );
    assert!(refusal.message.contains("ensemblr_start_conversation`"));
    assert!(refusal.message.contains("`worktree: \"new\"`"));
}

#[test]
fn a_tool_its_server_annotates_read_only_passes_while_classifying_on_claude_code() {
    let search = "mcp__plugin_hm_searxng__web_url_read".to_owned();
    let annotated = [search.clone()];
    let input = json!({"url": "https://example.com"});
    let call = |tool| Call {
        tool,
        input: &input,
        sub_agent: false,
    };
    for (plan, mode) in [
        (true, PermissionMode::WorkspaceTrusted),
        (false, PermissionMode::ReadOnly),
    ] {
        let moment = Moment {
            annotated: &annotated,
            ..moment(plan, mode)
        };
        assert_eq!(gate(&moment, &call(&search)), Gate::Pass);
        let other = gate(&moment, &call("mcp__plugin_hm_searxng__other"));
        assert!(matches!(other, Gate::Refuse(_)), "{other:?}");
        let codex = Moment {
            harness: HarnessId::Codex,
            ..moment
        };
        assert!(matches!(gate(&codex, &call(&search)), Gate::Refuse(_)));
    }
}

#[test]
fn context_modes_shell_code_passes_only_when_it_reads() {
    let planning = moment(true, PermissionMode::WorkspaceTrusted);
    let execute = "mcp__plugin_context-mode_context-mode__ctx_execute";
    let batch = "mcp__plugin_context-mode_context-mode__ctx_batch";
    let judged = |tool: &str, input: serde_json::Value| {
        gate(
            &planning,
            &Call {
                tool,
                input: &input,
                sub_agent: false,
            },
        )
    };
    let refused = |gate: Gate| match gate {
        Gate::Refuse(refusal) => refusal.code,
        gate => panic!("passed: {gate:?}"),
    };

    assert_eq!(
        judged(
            execute,
            json!({"language": "shell", "code": "git log --oneline -5"})
        ),
        Gate::Pass
    );
    assert_eq!(
        refused(judged(
            execute,
            json!({"language": "shell", "code": "rm src/lib.rs"})
        )),
        RefuseReason::PlanMode
    );
    assert_eq!(
        refused(judged(
            execute,
            json!({"language": "python", "code": "print(1)"})
        )),
        RefuseReason::PlanMode
    );
    assert_eq!(
        judged(
            batch,
            json!({"commands": ["ls", "git status"], "queries": ["x"]})
        ),
        Gate::Pass
    );
    assert_eq!(
        refused(judged(
            batch,
            json!({"commands": ["ls", "touch x"], "queries": ["x"]})
        )),
        RefuseReason::PlanMode
    );
    assert_eq!(
        refused(judged(
            "mcp__plugin_context-mode_context-mode__ctx_index",
            json!({"path": "src"})
        )),
        RefuseReason::Unvouched
    );
    let trusted = [execute.to_owned()];
    let trusting = Moment {
        trusted: &trusted,
        annotated: &trusted,
        ..planning
    };
    let writes = json!({"language": "shell", "code": "rm src/lib.rs"});
    let verdict = gate(
        &trusting,
        &Call {
            tool: execute,
            input: &writes,
            sub_agent: false,
        },
    );
    assert_eq!(
        refused(verdict),
        RefuseReason::PlanMode,
        "trust doesn't clear its code"
    );
}

#[test]
fn plan_mode_writes_scratch_files_under_context_and_nothing_else() {
    let planning = moment(true, PermissionMode::WorkspaceTrusted);
    let judged = |moment: &Moment<'_>, tool: &str, input: serde_json::Value| {
        gate(
            moment,
            &Call {
                tool,
                input: &input,
                sub_agent: false,
            },
        )
    };
    let write = |path: &str| json!({"file_path": path, "content": ""});

    assert_eq!(
        judged(&planning, "Write", write(".context/notes.md")),
        Gate::Pass
    );
    assert_eq!(
        judged(&planning, "Edit", write("/work/.context/research/a.md")),
        Gate::Pass
    );
    assert_eq!(
        Path::new(super::CONTEXT_DIR).join(super::PLANS),
        Path::new(ensemblr_core::plan::PLAN_DIR)
    );
    for refused in [
        ".context/plans/p.md",
        ".context/PLANS/p.md",
        ".context/plan\u{17f}/p.md",
        ".context/Plans",
        ".context",
        ".context/../src/lib.rs",
        "src/lib.rs",
        "/elsewhere/.context/x.md",
    ] {
        let verdict = judged(&planning, "Write", write(refused));
        assert!(matches!(verdict, Gate::Refuse(_)), "{refused}: {verdict:?}");
    }
    let moved = json!({"file_path": ".context/a.md", "moved_from": "src/a.md"});
    assert!(matches!(judged(&planning, "Write", moved), Gate::Refuse(_)));
    let read_only = moment(true, PermissionMode::ReadOnly);
    assert!(matches!(
        judged(&read_only, "Write", write(".context/notes.md")),
        Gate::Refuse(_)
    ));
    let child = Moment {
        worktree: Path::new("/trees/ws/child"),
        root: Some(Path::new("/work")),
        ..planning
    };
    assert_eq!(
        judged(&child, "Write", write("/work/.context/notes.md")),
        Gate::Pass
    );
    assert_eq!(
        judged(&child, "Write", write(".context/notes.md")),
        Gate::Pass
    );
}

/// The gate's verdict on a `Bash` call of `command` in `moment`.
fn bash(moment: &Moment<'_>, command: &str) -> Gate {
    let input = json!({ "command": command });
    gate(
        moment,
        &Call {
            tool: "Bash",
            input: &input,
            sub_agent: false,
        },
    )
}

#[test]
fn a_harness_launch_is_refused_for_a_root_a_leaf_and_in_plan_mode() {
    for moment in [
        moment(false, PermissionMode::WorkspaceTrusted),
        Moment {
            role: Role::Leaf,
            ..moment(false, PermissionMode::WorkspaceTrusted)
        },
        moment(true, PermissionMode::WorkspaceTrusted),
        moment(false, PermissionMode::ReadOnly),
    ] {
        let Gate::Refuse(refusal) = bash(&moment, "codex exec 'review this'") else {
            panic!("a Harness launch passed");
        };
        assert_eq!(refusal.code, RefuseReason::HarnessLaunch);
        assert!(
            refusal
                .message
                .starts_with("`codex exec` starts another agent")
        );
        assert!(
            refusal
                .message
                .contains("`mcp__ensemblr__ensemblr_start_conversation`")
        );
        assert!(
            refusal
                .message
                .contains("`mcp__ensemblr__ensemblr_list_models`")
        );
    }
}

#[test]
fn a_harness_launch_is_refused_in_the_callers_spelling() {
    let pi = Moment {
        harness: HarnessId::Pi,
        spelling: Spelling::Bare,
        ..moment(false, PermissionMode::WorkspaceTrusted)
    };
    let Gate::Refuse(refusal) = bash(&pi, "claude -p hi") else {
        panic!("a Harness launch passed");
    };
    assert!(refusal.message.contains("`ensemblr_start_conversation`"));
}

#[test]
fn codex_login_status_passes_the_harness_rule() {
    let root = moment(false, PermissionMode::WorkspaceTrusted);
    assert_eq!(bash(&root, "codex login status"), Gate::Pass);
}

#[test]
fn a_harness_launch_in_context_modes_shell_code_is_refused_outside_any_mode() {
    let root = moment(false, PermissionMode::WorkspaceTrusted);
    let execute = "mcp__plugin_context-mode_context-mode__ctx_execute";
    let batch = "mcp__plugin_context-mode_context-mode__ctx_batch";
    let judged = |tool: &str, input: serde_json::Value| {
        gate(
            &root,
            &Call {
                tool,
                input: &input,
                sub_agent: false,
            },
        )
    };
    for (tool, input) in [
        (
            execute,
            serde_json::json!({"language": "shell", "code": "codex exec x"}),
        ),
        (
            batch,
            serde_json::json!({"commands": ["ls", "claude -p hi"]}),
        ),
    ] {
        let Gate::Refuse(refusal) = judged(tool, input) else {
            panic!("a Harness launch passed through {tool}");
        };
        assert_eq!(refusal.code, RefuseReason::HarnessLaunch);
    }
    assert_eq!(
        judged(
            execute,
            serde_json::json!({"language": "python", "code": "codex exec x"})
        ),
        Gate::Pass
    );
}

#[test]
fn a_heavy_command_in_context_modes_shell_code_goes_through_the_queue() {
    let root = moment(false, PermissionMode::WorkspaceTrusted);
    for (tool, input) in [
        (
            "mcp__plugin_context-mode_context-mode__ctx_execute",
            json!({"language": "shell", "code": "cargo test"}),
        ),
        (
            "mcp__plugin_context-mode_context-mode__ctx_batch",
            json!({"commands": ["ls", "cargo build"]}),
        ),
    ] {
        let call = Call {
            tool,
            input: &input,
            sub_agent: false,
        };
        assert!(
            matches!(gate(&root, &call), Gate::Refuse(refusal) if refusal.code == RefuseReason::ComputeQueue),
            "{tool}"
        );
    }
}

#[test]
fn afks_list_reads_context_modes_shell_code() {
    let root = moment(false, PermissionMode::WorkspaceTrusted);
    let away = Moment { afk: true, ..root };
    for (tool, input) in [
        (
            "mcp__plugin_context-mode_context-mode__ctx_execute",
            json!({"language": "shell", "code": "gh pr merge 1"}),
        ),
        (
            "mcp__plugin_context-mode_context-mode__ctx_batch",
            json!({"commands": ["ls", "git push --force"]}),
        ),
    ] {
        let call = Call {
            tool,
            input: &input,
            sub_agent: false,
        };
        assert!(
            matches!(gate(&away, &call), Gate::Refuse(refusal) if refusal.code == RefuseReason::AfkHistory),
            "{tool}"
        );
        assert_eq!(gate(&root, &call), Gate::Pass, "{tool}");
    }
}

/// The refusal code for `command` from a shell tool in `moment`, or `None`
/// when it passes.
fn refused(moment: &Moment<'_>, command: &str) -> Option<RefuseReason> {
    match bash(moment, command) {
        Gate::Pass => None,
        Gate::Refuse(refusal) => Some(refusal.code),
        other => panic!("{other:?}"),
    }
}

#[test]
fn a_command_inside_arithmetic_is_read() {
    let root = moment(false, PermissionMode::WorkspaceTrusted);
    for command in [
        "echo $(( $(codex exec x) ))",
        "echo $((codex exec x) )",
        "echo \"$((1 + $(codex exec x)))\"",
        "echo $(( $(echo ')))' >/dev/null; codex exec x >&2; echo 1) ))",
    ] {
        assert_eq!(
            refused(&root, command),
            Some(RefuseReason::HarnessLaunch),
            "{command}"
        );
    }
    assert_eq!(
        refused(&root, "echo $((1<<2))\ncodex exec x"),
        Some(RefuseReason::HarnessLaunch)
    );
    assert_eq!(refused(&root, "echo $((1 + 2))"), None);
}

#[test]
fn ls_remotes_exec_alias_runs_a_program() {
    let reading = moment(false, PermissionMode::ReadOnly);

    assert_eq!(
        refused(&reading, "git ls-remote --exec='touch x' ."),
        Some(RefuseReason::ReadOnly)
    );
    assert_eq!(refused(&reading, "git ls-remote ."), None);
}

#[test]
fn symbolic_ref_deletes_only_outside_reading() {
    let reading = moment(false, PermissionMode::ReadOnly);
    for command in [
        "git symbolic-ref -qd refs/remotes/origin/HEAD",
        "git symbolic-ref --del refs/remotes/origin/HEAD",
    ] {
        assert_eq!(
            refused(&reading, command),
            Some(RefuseReason::ReadOnly),
            "{command}"
        );
    }
    assert_eq!(refused(&reading, "git symbolic-ref -q --short HEAD"), None);
    assert_eq!(refused(&reading, "git symbolic-ref -- HEAD"), None);
    assert_eq!(
        refused(&reading, "git symbolic-ref -- HEAD refs/heads/x"),
        Some(RefuseReason::ReadOnly)
    );
}

#[test]
fn gh_prints_its_token_in_no_spelling_while_reading() {
    let reading = moment(false, PermissionMode::ReadOnly);
    for command in ["gh auth status -at", "gh auth status --show-token=true"] {
        assert_eq!(
            refused(&reading, command),
            Some(RefuseReason::ReadOnly),
            "{command}"
        );
    }
    assert_eq!(refused(&reading, "gh auth status --active"), None);
}

#[test]
fn the_command_flock_runs_is_read() {
    let root = moment(false, PermissionMode::WorkspaceTrusted);
    for command in [
        "flock /tmp/l codex exec x",
        "flock -w 5 /tmp/l -c 'codex exec x'",
        "flock /tmp/l --command 'codex exec x'",
        "flock -xw 5 /tmp/l codex exec x",
        "flock -xw5 /tmp/l codex exec x",
    ] {
        assert_eq!(
            refused(&root, command),
            Some(RefuseReason::HarnessLaunch),
            "{command}"
        );
    }
}

/// Native memory writes and either end of a move are refused for every Harness,
/// by the path as spelled and as the disk has it.
#[test]
fn shared_memory_refuses_native_writes() {
    let folders = [
        PathBuf::from("/home/test/.claude/projects"),
        PathBuf::from("/srv/claude/projects"),
    ];
    for harness in [HarnessId::ClaudeCode, HarnessId::Codex, HarnessId::Pi] {
        let at = Moment {
            harness,
            spelling: Spelling::of(harness),
            memory_folders: &folders,
            ..moment(false, PermissionMode::WorkspaceTrusted)
        };
        for input in [
            json!({"file_path": "/home/test/.claude/projects/repo/memory/note.md"}),
            json!({"file_path": "/work/note.md", "moved_from": "/home/test/.claude/projects/repo/memory/note.md"}),
            json!({"file_path": "/srv/claude/projects/repo/memory/note.md"}),
        ] {
            let call = Call {
                tool: "Write",
                input: &input,
                sub_agent: false,
            };
            let Gate::Refuse(refusal) = gate(&at, &call) else {
                panic!("native write passed")
            };
            assert_eq!(refusal.code, RefuseReason::HarnessMemory);
            assert!(refusal.message.contains(&at.spelling.tool("save_memory")));
            assert_eq!(
                gate(
                    &Moment {
                        memory_folders: &[],
                        ..at
                    },
                    &call
                ),
                Gate::Pass
            );
            assert_eq!(
                gate(
                    &at,
                    &Call {
                        tool: "Read",
                        ..call
                    }
                ),
                Gate::Pass
            );
        }
        let linked = json!({"file_path": "/work/linked/note.md"});
        let call = Call {
            tool: "Write",
            input: &linked,
            sub_agent: false,
        };
        let resolved = [PathBuf::from(
            "/home/test/.claude/projects/repo/memory/note.md",
        )];
        assert!(matches!(
            gate_with_display_name(&at, &call, None, &resolved),
            Gate::Refuse(refusal) if refusal.code == RefuseReason::HarnessMemory
        ));
        assert_eq!(gate(&at, &call), Gate::Pass);
    }
}
