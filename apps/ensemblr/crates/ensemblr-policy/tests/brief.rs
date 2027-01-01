//! The per-turn preamble (the plan's §1.3 tests): each variant names only
//! the control tools its audience holds (phase 12's §2.4 sets), the
//! one-line correction is named once, the sub-agent's body ships nothing,
//! the spelling is the caller's, and each block speaks only when it holds.

use std::collections::BTreeSet;
use std::path::PathBuf;

use ensemblr_core::forge::Forge;
use ensemblr_core::modes::SessionModes;
use ensemblr_core::plan::{PlanRecord, PlanState};
use ensemblr_core::review::prompts::Carried;
use ensemblr_policy::brief::{
    BranchMismatch, BriefFacts, ChildBrief, ContinuedBrief, ForkBrief, Mechanism, MergedBrief,
    Upstream, WorktreeBrief, afk_block, branch_block, compose_turn, continued_block,
    delivery_block, fork_block, on_request_block, preamble, switched_block,
};
use ensemblr_policy::{Role, Spelling};

/// Phase 12's 54 MCP tools less ADR 0141's three, `ensemblr_<op>` without
/// the prefix.
const TOOLS: [&str; 57] = [
    "spawn_chat_tab",
    "start_conversation",
    "send_follow_up",
    "wait_for_agents",
    "notify_orchestrator",
    "message_concierge",
    "list_models",
    "close_tab",
    "start_terminal",
    "list_run_scripts",
    "stop_terminal",
    "write_terminal",
    "read_terminal_output",
    "run_queued",
    "wait_for_job",
    "cancel_job",
    "open_tab",
    "focus_tab",
    "focus_dock_tab",
    "focus_panel",
    "focus_workspace",
    "create_workspace",
    "set_workspace_status",
    "merge_pull_request",
    "get_workspace_status",
    "list_projects",
    "list_workspaces",
    "list_tabs",
    "list_terminals",
    "set_name",
    "set_branch_name",
    "set_summary",
    "get_conversation_status",
    "get_last_message",
    "read_conversation",
    "get_workspace_diff",
    "get_diff_comments",
    "add_diff_comments",
    "resolve_diff_comments",
    "start_review",
    "linear_list_issues",
    "kaneo_list_issues",
    "linear_get_issue",
    "kaneo_get_issue",
    "linear_get_metadata",
    "kaneo_get_metadata",
    "linear_create_comment",
    "kaneo_create_comment",
    "linear_create_issue",
    "kaneo_create_issue",
    "linear_update_issue",
    "kaneo_update_issue",
    "recall_memory",
    "get_app_settings",
    "update_app_settings",
    "ask_user_question",
    "exit_plan_mode",
];

/// What a workspace agent never holds: the Concierge's own, and the
/// retired `recall_memory`.
const NOT_WORKSPACE: [&str; 6] = [
    "focus_workspace",
    "create_workspace",
    "list_projects",
    "get_app_settings",
    "update_app_settings",
    "recall_memory",
];

/// What a root delegating natively doesn't hold.
const NATIVE: [&str; 6] = [
    "spawn_chat_tab",
    "start_conversation",
    "send_follow_up",
    "wait_for_agents",
    "list_models",
    "start_review",
];

/// What a leaf doesn't hold (17).
const LEAF: [&str; 19] = [
    "spawn_chat_tab",
    "start_conversation",
    "start_review",
    "send_follow_up",
    "list_models",
    "wait_for_agents",
    "open_tab",
    "close_tab",
    "set_branch_name",
    "set_workspace_status",
    "merge_pull_request",
    "ask_user_question",
    "exit_plan_mode",
    "linear_create_comment",
    "linear_create_issue",
    "kaneo_create_issue",
    "linear_update_issue",
    "kaneo_update_issue",
    "message_concierge",
];

/// What a manager holds of the leaf's set: fresh, immediate leaves only.
const MANAGER_KEEPS: [&str; 5] = [
    "start_conversation",
    "list_models",
    "wait_for_agents",
    "send_follow_up",
    "close_tab",
];

fn holds(role: Role, mechanism: Mechanism) -> BTreeSet<&'static str> {
    TOOLS
        .iter()
        .copied()
        .filter(|tool| !NOT_WORKSPACE.contains(tool))
        .filter(|tool| match (role, mechanism) {
            (Role::Root, Mechanism::Ensemblr) => true,
            (Role::Root, Mechanism::Native) => !NATIVE.contains(tool),
            (Role::Manager, _) => !LEAF.contains(tool) || MANAGER_KEEPS.contains(tool),
            (Role::Leaf, _) => !LEAF.contains(tool),
        })
        .collect()
}

fn facts(modes: SessionModes, role: Role, mechanism: Mechanism) -> BriefFacts<'static> {
    BriefFacts {
        modes,
        role,
        spelling: Spelling::Bare,
        mechanism,
        plan: None,
        approved: None,
        linked: &[],
        restored: None,
        worktree: WorktreeBrief::default(),
        forge: None,
        fork: ForkBrief::default(),
        continued: None,
        mismatch: None,
    }
}

const PLAN: SessionModes = SessionModes {
    plan: true,
    afk: false,
};
const AFK: SessionModes = SessionModes {
    plan: false,
    afk: true,
};

/// Every `ensemblr_<tool>` `text` names.
fn named(text: &str) -> BTreeSet<String> {
    text.match_indices("ensemblr_")
        .map(|(at, _)| {
            text[at + "ensemblr_".len()..]
                .chars()
                .take_while(|letter| letter.is_ascii_lowercase() || *letter == '_')
                .collect()
        })
        .collect()
}

const AUDIENCES: [(Role, Mechanism); 5] = [
    (Role::Root, Mechanism::Ensemblr),
    (Role::Root, Mechanism::Native),
    (Role::Manager, Mechanism::Ensemblr),
    (Role::Manager, Mechanism::Native),
    (Role::Leaf, Mechanism::Native),
];

#[test]
fn each_delivery_variant_names_only_tools_its_audience_holds() {
    for (role, mechanism) in AUDIENCES {
        let held = holds(role, mechanism);
        for modes in [PLAN, AFK] {
            let text = preamble(&facts(modes, role, mechanism)).unwrap();
            for tool in named(&text) {
                assert!(
                    held.contains(tool.as_str()),
                    "{role:?} on {mechanism:?} is told of ensemblr_{tool}, which it doesn't hold"
                );
            }
            assert!(
                !text.contains("{tool:") && !text.contains("{delegation}"),
                "{text}"
            );
        }
    }
    let ensemblr = delivery_block(&facts(AFK, Role::Root, Mechanism::Ensemblr)).unwrap();
    assert!(ensemblr.contains("ensemblr_start_conversation"));
    assert!(ensemblr.contains("ensemblr_wait_for_agents"));
    assert!(ensemblr.contains(r#"reports: "brief""#));
    let native = delivery_block(&facts(AFK, Role::Root, Mechanism::Native)).unwrap();
    assert!(named(&native).is_empty(), "{native}");
    assert!(native.contains("sub-agent you start yourself"));
}

#[test]
fn the_one_line_correction_is_named_once_and_only_to_a_root() {
    let phrase = "one-line correction the user named";
    for mechanism in [Mechanism::Ensemblr, Mechanism::Native] {
        let root = delivery_block(&facts(AFK, Role::Root, mechanism)).unwrap();
        assert_eq!(root.matches(phrase).count(), 1, "{mechanism:?}");
    }
    let leaf = delivery_block(&facts(AFK, Role::Leaf, Mechanism::Native)).unwrap();
    assert!(!leaf.contains(phrase));
}

#[test]
fn the_sub_agent_body_ships_nothing() {
    for role in [Role::Manager, Role::Leaf] {
        let body = delivery_block(&facts(AFK, role, Mechanism::Ensemblr)).unwrap();
        for step in ["gh pr", "Ship", "pull request", "sizing", "short path"] {
            assert!(!body.contains(step), "{role:?}: {step}");
        }
        assert!(body.contains("before your first edit"));
        assert!(body.contains("working tree"));
    }
}

#[test]
fn the_spelling_renders_per_caller() {
    let bare = facts(AFK, Role::Root, Mechanism::Ensemblr);
    let mcp = BriefFacts {
        spelling: Spelling::Mcp,
        ..bare
    };
    let bare = preamble(&bare).unwrap();
    let mcp = preamble(&mcp).unwrap();
    assert!(mcp.contains("`mcp__ensemblr__ensemblr_start_conversation`"));
    assert!(bare.contains("`ensemblr_start_conversation`"));
    assert!(!bare.contains("mcp__ensemblr__"));
    let plan = preamble(&facts(PLAN, Role::Root, Mechanism::Native)).unwrap();
    assert!(plan.contains("`ensemblr_exit_plan_mode`"), "{plan}");
    let mcp_plan = preamble(&BriefFacts {
        spelling: Spelling::Mcp,
        ..facts(PLAN, Role::Root, Mechanism::Native)
    })
    .unwrap();
    assert!(mcp_plan.contains("`mcp__ensemblr__ensemblr_exit_plan_mode`"));
}

/// Checks both tool spellings and the fallback for an unwired Session.
#[test]
fn every_harness_submits_its_plan_through_exit_plan_mode() {
    for spelling in [Spelling::Mcp, Spelling::Bare] {
        let plan = preamble(&BriefFacts {
            spelling,
            ..facts(PLAN, Role::Root, Mechanism::Ensemblr)
        })
        .unwrap();
        assert!(plan.contains(&spelling.tool("exit_plan_mode")), "{plan}");
        assert!(plan.contains("final message"), "{plan}");
        assert!(!plan.contains("`ExitPlanMode`"), "{plan}");
    }
}

#[test]
fn each_block_speaks_only_when_it_holds_in_order() {
    let off = facts(SessionModes::OFF, Role::Root, Mechanism::Native);
    assert_eq!(preamble(&off), None);
    assert_eq!(compose_turn(preamble(&off).as_deref(), "fix it"), "fix it");

    let plan = PlanRecord {
        path: ".context/plans/20261025-1400-parser.md".to_owned(),
        title: "Parser".to_owned(),
        revision: 2,
        state: PlanState::Refining,
    };
    let linked = [PathBuf::from("/home/u/sibling")];
    let refining = BriefFacts {
        plan: Some(&plan),
        linked: &linked,
        restored: Some(3),
        ..facts(PLAN, Role::Root, Mechanism::Native)
    };
    let text = preamble(&refining).unwrap();
    let at = |needle: &str| {
        text.find(needle)
            .unwrap_or_else(|| panic!("{needle}: {text}"))
    };
    assert!(at("Plan Mode is on") < at("(revision 2) back for changes"));
    assert!(at("(revision 2)") < at("`/home/u/sibling`"));
    assert!(at("`/home/u/sibling`") < at("before turn 3"));
    assert!(!text.contains("AFK"));

    let pending = PlanRecord {
        state: PlanState::Pending,
        ..plan.clone()
    };
    let waiting = BriefFacts {
        plan: Some(&pending),
        ..facts(PLAN, Role::Root, Mechanism::Native)
    };
    assert!(!preamble(&waiting).unwrap().contains("back for changes"));

    let approved = BriefFacts {
        approved: Some(plan.path.as_str()),
        ..off
    };
    let text = preamble(&approved).unwrap();
    assert!(text.contains("approved the plan in `.context/plans/20261025-1400-parser.md`"));
    assert!(!text.contains("Plan Mode is on"));

    let both = facts(
        SessionModes {
            plan: true,
            afk: true,
        },
        Role::Root,
        Mechanism::Native,
    );
    assert!(
        !preamble(&both).unwrap().contains("AFK is on"),
        "both on is Plan Mode"
    );
}

#[test]
fn a_mode_switched_on_mid_turn_brings_its_blocks_and_says_they_hold_now() {
    assert_eq!(
        switched_block(&facts(SessionModes::OFF, Role::Root, Mechanism::Native)),
        None
    );

    let away = switched_block(&facts(AFK, Role::Root, Mechanism::Ensemblr)).unwrap();
    assert!(away.starts_with("The user switched this mode on while you were working."));
    assert!(away.contains("AFK is on"), "{away}");
    assert!(
        away.contains("open pull request"),
        "the delivery loop: {away}"
    );
    assert!(!away.contains("Plan Mode is on"));

    let planning = switched_block(&facts(PLAN, Role::Root, Mechanism::Native)).unwrap();
    assert!(planning.contains("Plan Mode is on"), "{planning}");
    assert!(!planning.contains("AFK"));

    let child = switched_block(&facts(AFK, Role::Leaf, Mechanism::Native)).unwrap();
    assert!(
        child.contains("the delivery loop is theirs"),
        "a sub-agent gets its own body: {child}"
    );
}

#[test]
fn only_a_root_that_isnt_afk_is_told_to_delegate_only_when_asked() {
    let root = on_request_block(&facts(SessionModes::OFF, Role::Root, Mechanism::Ensemblr));
    let root = root.unwrap_or_default();
    assert!(root.contains("When asked"), "{root}");
    assert!(root.contains("`ensemblr_start_conversation`"), "{root}");
    assert!(
        !root.contains("{how}") && !root.contains("{tool:"),
        "{root}"
    );

    let native = on_request_block(&facts(SessionModes::OFF, Role::Root, Mechanism::Native));
    let native = native.unwrap_or_default();
    assert!(native.contains("own sub-agent tool"), "{native}");
    assert!(!native.contains("ensemblr_"), "{native}");

    for (modes, role) in [
        (AFK, Role::Root),
        (SessionModes::OFF, Role::Manager),
        (SessionModes::OFF, Role::Leaf),
    ] {
        assert_eq!(
            on_request_block(&facts(modes, role, Mechanism::Ensemblr)),
            None,
            "{role:?}"
        );
    }
}

fn in_worktree(role: Role, worktree: WorktreeBrief<'_>) -> String {
    let facts = BriefFacts {
        worktree,
        ..facts(SessionModes::OFF, role, Mechanism::Ensemblr)
    };
    preamble(&facts).unwrap_or_default()
}

#[test]
fn a_session_in_a_child_is_told_where_it_works_and_what_not_to_do() {
    let child = ChildBrief {
        name: "parser",
        folder: std::path::Path::new("/ensemblr/worktrees/repo/ws/parser"),
        branch: "me/ws--parser",
        root_branch: "me/ws",
    };
    for role in [Role::Root, Role::Manager, Role::Leaf] {
        let said = in_worktree(
            role,
            WorktreeBrief {
                child: Some(child),
                ..WorktreeBrief::default()
            },
        );

        assert!(
            said.contains("`parser` at `/ensemblr/worktrees/repo/ws/parser`"),
            "{said}"
        );
        assert!(said.contains("on branch `me/ws--parser`"), "{said}");
        assert!(
            said.contains("merges into `me/ws` when your orchestrator merges it"),
            "{said}"
        );
        assert!(
            said.contains("Never push, open a pull request or touch the Base branch"),
            "{said}"
        );
        assert!(
            said.contains("Commit your work before you report"),
            "{said}"
        );
        assert!(
            said.contains(
                "You write only here and in `.context/`, which is a link to the Workspace's \
                 `.context/`, shared with the root and every other child: name your files so \
                 they can't collide with theirs. A write anywhere else in the root or in \
                 another child is refused"
            ),
            "{said}"
        );
        assert!(!said.contains("moves to the root's"), "{said}");
        assert!(
            said.contains("only when you are asked to resolve a conflict"),
            "{said}"
        );
    }
}

#[test]
fn a_root_hears_of_its_children_only_when_they_changed() {
    let names = ["parser".to_owned(), "docs".to_owned()];

    let said = in_worktree(
        Role::Root,
        WorktreeBrief {
            live_children: Some(&names),
            ..WorktreeBrief::default()
        },
    );
    let none = in_worktree(
        Role::Root,
        WorktreeBrief {
            live_children: Some(&[]),
            ..WorktreeBrief::default()
        },
    );

    assert_eq!(said, "Your live child worktrees now: `parser`, `docs`.");
    assert_eq!(none, "You have no live child worktrees now.");
    assert_eq!(in_worktree(Role::Root, WorktreeBrief::default()), "");
}

#[test]
fn a_root_is_told_which_files_a_merged_child_changed() {
    let files = ["src/a.rs".to_owned(), "src/b.rs".to_owned()];
    let many: Vec<String> = (0..23).map(|n| format!("f{n}.rs")).collect();

    let said = in_worktree(
        Role::Root,
        WorktreeBrief {
            merged: &[
                MergedBrief {
                    name: "parser",
                    files: &files,
                },
                MergedBrief {
                    name: "wide",
                    files: &many,
                },
                MergedBrief {
                    name: "bare",
                    files: &[],
                },
            ],
            ..WorktreeBrief::default()
        },
    );

    assert!(
        said.contains(
            "`parser` was merged back into your branch. Files that changed: `src/a.rs`, `src/b.rs`."
        ),
        "{said}"
    );
    assert!(said.contains("`f19.rs` and 3 more."), "{said}");
    assert!(!said.contains("`f20.rs`"), "{said}");
    assert!(
        said.contains("`bare` was merged back into your branch. Re-run"),
        "{said}"
    );
}

#[test]
fn a_sub_agent_outside_a_child_hears_nothing_about_children() {
    let names = ["parser".to_owned()];

    for role in [Role::Manager, Role::Leaf] {
        let said = in_worktree(
            role,
            WorktreeBrief {
                live_children: Some(&names),
                ..WorktreeBrief::default()
            },
        );

        assert_eq!(said, "");
    }
}

/// A root's facts with `forge` and the branch notes given.
fn on_forge<'a>(
    forge: Option<Forge>,
    continued: Option<ContinuedBrief<'a>>,
    mismatch: Option<BranchMismatch<'a>>,
) -> BriefFacts<'a> {
    BriefFacts {
        forge,
        continued,
        mismatch,
        ..facts(SessionModes::OFF, Role::Root, Mechanism::Ensemblr)
    }
}

const CONTINUED: ContinuedBrief<'static> = ContinuedBrief {
    branch: "me/bach-v1",
    base: Some("main"),
    previous: Some(112),
};

#[test]
fn a_continued_workspace_is_told_its_branch_in_the_words_of_its_forge() {
    let github = continued_block(&on_forge(Some(Forge::Github), Some(CONTINUED), None)).unwrap();
    assert!(github.contains("its pull request #112 merged"), "{github}");
    assert!(github.contains("works on branch `me/bach-v1`"), "{github}");
    assert!(
        github.contains("cut from the base branch `main`"),
        "{github}"
    );
    assert!(
        github.contains("open the next pull request from it"),
        "{github}"
    );
    assert!(github.contains("Don't cut another branch unless the user asks"));
    assert!(
        github.contains("Ensemblr follows only `me/bach-v1`"),
        "{github}"
    );

    let gitlab = continued_block(&on_forge(Some(Forge::Gitlab), Some(CONTINUED), None)).unwrap();
    assert!(gitlab.contains("its merge request !112 merged"), "{gitlab}");
    assert!(
        gitlab.contains("open the next merge request from it"),
        "{gitlab}"
    );
    assert!(
        !gitlab.contains("pull request") && !gitlab.contains('#'),
        "{gitlab}"
    );
}

#[test]
fn a_continue_that_forked_from_head_or_lost_its_number_says_less() {
    let brief = ContinuedBrief {
        base: None,
        previous: None,
        ..CONTINUED
    };
    let said = continued_block(&on_forge(Some(Forge::Github), Some(brief), None)).unwrap();
    assert!(said.contains("after its pull request merged"), "{said}");
    assert!(
        said.contains("cut from where the old branch ended"),
        "{said}"
    );
    assert!(!said.contains("base branch"), "{said}");
}

#[test]
fn only_a_root_hears_about_a_continue_and_only_when_there_is_one() {
    assert_eq!(continued_block(&on_forge(None, None, None)), None);
    for role in [Role::Manager, Role::Leaf] {
        let facts = BriefFacts {
            role,
            ..on_forge(Some(Forge::Github), Some(CONTINUED), None)
        };
        assert_eq!(continued_block(&facts), None, "{role:?}");
    }
}

const MISMATCH: BranchMismatch<'static> = BranchMismatch {
    owned: "me/bach-v1",
    checked_out: "me/fresh",
};

#[test]
fn a_worktree_on_another_branch_is_told_what_ensemblr_follows() {
    let github = branch_block(&on_forge(Some(Forge::Github), None, Some(MISMATCH))).unwrap();
    assert!(github.contains("on `me/fresh`"), "{github}");
    assert!(
        github.contains("this Workspace's branch is `me/bach-v1`"),
        "{github}"
    );
    assert!(github.contains("follows the pull request and the Checks of `me/bach-v1` only"));
    assert!(github.contains("`git switch me/bach-v1`"), "{github}");
    assert!(
        github.contains("ask the user to adopt `me/fresh`"),
        "{github}"
    );

    let gitlab = branch_block(&on_forge(Some(Forge::Gitlab), None, Some(MISMATCH))).unwrap();
    assert!(
        gitlab.contains("follows the merge request and the Checks"),
        "{gitlab}"
    );
    assert!(!gitlab.contains("pull request"), "{gitlab}");
    assert_eq!(branch_block(&on_forge(None, None, None)), None);
}

#[test]
fn a_branch_name_cannot_break_out_of_its_quotes() {
    let mismatch = BranchMismatch {
        owned: "a`b",
        checked_out: "c\nd",
    };
    let said = branch_block(&on_forge(None, None, Some(mismatch))).unwrap();
    assert!(said.contains("`ab`") && said.contains("`cd`"), "{said}");
}

#[test]
fn both_branch_notes_ride_in_the_preamble_after_the_worktree_and_before_a_restore() {
    let facts = BriefFacts {
        restored: Some(3),
        ..on_forge(Some(Forge::Gitlab), Some(CONTINUED), Some(MISMATCH))
    };
    let said = preamble(&facts).unwrap();
    let continued = said.find("Ensemblr continued this Workspace").unwrap();
    let branch = said.find("This worktree is on").unwrap();
    let restored = said.find("restored the workspace's files").unwrap();
    assert!(continued < branch && branch < restored, "{said}");
}

#[test]
fn the_delivery_loop_and_afk_speak_gitlab_when_the_workspace_is_on_it() {
    let on = |forge| BriefFacts {
        forge,
        ..facts(AFK, Role::Root, Mechanism::Ensemblr)
    };
    let gitlab = delivery_block(&on(Some(Forge::Gitlab))).unwrap();
    for command in [
        "glab ci status --live",
        "glab ci status --wait",
        "glab ci get --with-job-details",
        "glab ci trace <job-id>",
        "glab mr view --comments",
        "glab ci retry <job-id>",
    ] {
        assert!(gitlab.contains(command), "{command}");
    }
    assert!(
        !gitlab.contains("`gh ") && !gitlab.contains("pull request"),
        "{gitlab}"
    );
    assert!(gitlab.contains("open a merge request"), "{gitlab}");
    assert!(!gitlab.contains("{change}") && !gitlab.contains("{checks}"));

    let github = delivery_block(&on(Some(Forge::Github))).unwrap();
    assert_eq!(delivery_block(&on(None)).unwrap(), github);
    assert!(github.contains("gh pr checks --watch") && !github.contains("glab"));

    let afk = |forge| afk_block(&on(forge)).unwrap();
    assert!(afk(Some(Forge::Github)).contains("never merges a pull request or"));
    assert!(afk(Some(Forge::Gitlab)).contains("never merges a merge request or"));
    assert!(afk(None).contains("never merges a pull request or merge request or"));
}

#[test]
fn afk_brings_in_the_base_before_it_ships_and_again_once_the_checks_settle() {
    for (forge, change) in [
        (Forge::Github, "pull request"),
        (Forge::Gitlab, "merge request"),
    ] {
        let facts = BriefFacts {
            forge: Some(forge),
            ..facts(AFK, Role::Root, Mechanism::Ensemblr)
        };
        let afk = afk_block(&facts).unwrap();
        assert!(
            afk.contains(&format!(
                "may rebase the Workspace's own branch onto its base whenever it is behind, with \
                 or without a conflict or an open {change}"
            )),
            "{afk}"
        );
        assert!(afk.contains("AFK forces no other push."), "{afk}");

        let said = delivery_block(&facts).unwrap();
        let at = |text: &str| {
            said.find(text)
                .unwrap_or_else(|| panic!("{text:?} is missing: {said}"))
        };
        let steps = [
            at("5. Ship: commit, bring in the base, push, and open a"),
            at("`git push --force-with-lease --force-if-includes <remote> <branch>`"),
            at("because the remote branch has commits yours lacks, take them in, run the checks"),
            at("To bring in the base, fetch."),
            at("first take in any commit someone else pushed to the branch"),
            at("rebase onto it, resolve each conflict so that what both sides meant still happens"),
            at("run the checks on the result"),
            at("carry over what `git show --remerge-diff <merge>` says each one changed by hand"),
            at("\n6. "),
            at("Once the checks settle, and before you report, bring in the base again"),
            at("force-push it with the same command and watch the checks again"),
            at(&format!(
                "When the {change} conflicts with its base, do that at once"
            )),
            at(&format!(
                "After two of these rounds on an open {change}, leave a base that only moved"
            )),
            at("Still resolve a conflict."),
            at("\n7. Report"),
            at("each time you brought in the base, and how you resolved each conflict"),
        ];
        assert!(steps.is_sorted(), "{steps:?} in {said}");
        assert_eq!(
            said.matches("--force-with-lease").count(),
            said.matches("--force-with-lease --force-if-includes")
                .count(),
            "every push the loop forces is checked for commits it lacks: {said}"
        );
    }
}

#[test]
fn a_fork_is_told_which_repository_to_act_on_and_to_keep_the_commits_it_carries() {
    let carried = Carried {
        original: Some((4, "https://github.com/psoldunov/kaneo/pull/4".to_owned())),
        repository: Some("usekaneo/kaneo".to_owned()),
    };
    let fork = ForkBrief {
        upstream: Some(Upstream {
            own: "psoldunov/kaneo",
            parent: "usekaneo/kaneo",
        }),
        carried: Some(&carried),
        unverified: false,
    };
    let on = |forge, fork| BriefFacts {
        forge,
        fork,
        ..facts(AFK, Role::Root, Mechanism::Ensemblr)
    };

    let github = fork_block(&on(Some(Forge::Github), fork)).unwrap();
    assert!(
        github.contains("pass `--repo psoldunov/kaneo`")
            && github.contains("may act on `usekaneo/kaneo`")
            && github.contains("#4 from `usekaneo/kaneo`")
            && github.contains("merge the base branch into it, never rebase or squash it")
            && github.contains("even where an instruction above says to"),
        "{github}"
    );
    let gitlab = fork_block(&on(Some(Forge::Gitlab), fork)).unwrap();
    assert!(
        gitlab.contains("`-R psoldunov/kaneo`") && gitlab.contains("!4"),
        "{gitlab}"
    );
    assert_eq!(
        fork_block(&on(Some(Forge::Github), ForkBrief::default())),
        None
    );
    let said = preamble(&on(Some(Forge::Github), fork)).unwrap();
    let rule = said.find(&github).unwrap();
    assert!(
        said[..rule].contains("bring in the base again")
            && !said[rule + github.len()..].contains("rebase"),
        "the fork's rule comes after every rebase the delivery loop asks for: {said}"
    );
}

#[test]
fn a_fork_warning_does_not_announce_a_disabled_mode() {
    let brief = BriefFacts {
        fork: ForkBrief {
            unverified: true,
            ..ForkBrief::default()
        },
        ..facts(SessionModes::OFF, Role::Root, Mechanism::Ensemblr)
    };
    assert!(switched_block(&brief).is_none());
    assert!(
        preamble(&brief)
            .unwrap()
            .contains("Stop before any forge action")
    );
}
