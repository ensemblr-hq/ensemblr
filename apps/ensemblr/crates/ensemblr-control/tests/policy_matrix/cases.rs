//! The focused cases beside the two golden tables: the sets the plan counts,
//! the confirmations, the refusals and whose thing a call names.

use super::*;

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
/// phase 12's 54, phase 21 added three), less the 15 withheld from it, `askUserQuestion` (no chat tab) and the shared
/// memory's, which it has no part in. The linked Projects opened six of phase 13's first 17: the run and setup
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
fn the_concierge_holds_its_38_tools_and_none_of_the_15() {
    let concierge = audience(&by("concierge"));
    let listed: Vec<_> = Op::ALL
        .into_iter()
        .filter(|op| listed(&concierge, *op))
        .filter_map(Op::tool)
        .collect();
    assert_eq!(listed, CONCIERGE_TOOLS);
    let refused: Vec<_> = ensemblr_control::table::withheld_by(Withheld::CONCIERGE).collect();
    assert_eq!(refused.len(), 15);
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
        Op::ListSharedMemories,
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
    assert_eq!(refused, 67);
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
    answer.map_or_else(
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
