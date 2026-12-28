use concierge_client::{RunInfo, RunOutcome, TaskInfo, TaskStatus, WebhookInfo};

use super::*;
use crate::model::automations::machines::run_machines_note;
use crate::model::timeline::tests::state;
use crate::words::tr;

fn automation_id(n: u8) -> AutomationId {
    format!("0190f0e2-6c1e-7b1a-9f00-0000000002{n:02}")
        .parse()
        .unwrap()
}

fn task_id(n: u8) -> TaskId {
    format!("0190f0e2-6c1e-7b1a-9f00-0000000000{n:02}")
        .parse()
        .unwrap()
}

fn info(n: u8, name: &str, trigger: TriggerSpec) -> AutomationInfo {
    AutomationInfo {
        id: automation_id(n),
        slug: Slug::of(name).to_string(),
        spec: AutomationSpec {
            name: name.to_owned(),
            prompt: "Sort the new receipts".to_owned(),
            project: None,
            folders: vec!["/home/me/Receipts".into()],
            read_only: Vec::new(),
            access: AccessLevel::FolderAccess,
            grants: Vec::new(),
            approval_mode: ApprovalMode::Auto,
            trigger,
            machines: None,
        },
        machine_names: Vec::new(),
        runs_here: true,
        enabled: true,
        armed: true,
        problem: None,
        next_run: None,
        last_run: None,
        webhook: None,
        account: concierge_core::AccountChoice::ThisMachineOnly,
    }
}

fn schedule(cron: &str) -> TriggerSpec {
    TriggerSpec::Schedule {
        cron: cron.to_owned(),
    }
}

fn run(n: u8, task: u8, started: u64, outcome: Option<RunOutcome>) -> RunInfo {
    RunInfo {
        id: format!("0190f0e2-6c1e-7b1a-9f00-0000000003{n:02}")
            .parse()
            .unwrap(),
        automation: automation_id(1),
        task: task_id(task),
        cause: RunCause::Schedule,
        started,
        title: Some(format!("Run {n}")),
        task_deleted: false,
        status: TaskStatus::Idle,
        outcome,
        state: RunState::resolve(outcome, &TaskStatus::Idle, false),
    }
}

fn filled() -> AutomationDraft {
    AutomationDraft {
        name: "Receipts".to_owned(),
        prompt: "Sort the new receipts".to_owned(),
        schedule: "0 9 * * MON".to_owned(),
        ..AutomationDraft::default()
    }
}

#[test]
fn a_new_draft_starts_with_the_safest_settings_that_reach_folders() {
    let draft = AutomationDraft::default();

    assert_eq!(NEW_AUTOMATION_ACCESS_LEVEL, AccessLevel::FolderAccess);
    assert_eq!(
        (
            draft.access,
            draft.approval_mode,
            draft.trigger,
            draft.grants
        ),
        (
            AccessLevel::FolderAccess,
            ApprovalMode::Ask,
            TriggerKind::Schedule,
            Vec::<Grant>::new(),
        )
    );
}

#[test]
fn a_draft_needs_a_name_and_a_prompt() {
    let blank_name = AutomationDraft {
        name: "  ".to_owned(),
        ..filled()
    };
    let blank_prompt = AutomationDraft {
        prompt: "\n ".to_owned(),
        ..filled()
    };

    assert_eq!(blank_name.to_spec(), Err(DraftError::BlankName));
    assert_eq!(blank_prompt.to_spec(), Err(DraftError::BlankPrompt));
}

#[test]
fn a_schedule_needs_an_expression_and_is_trimmed() {
    let blank = AutomationDraft {
        schedule: "   ".to_owned(),
        ..filled()
    };
    let padded = AutomationDraft {
        name: " Receipts ".to_owned(),
        schedule: " 0 9 * * MON ".to_owned(),
        ..filled()
    };

    assert_eq!(blank.to_spec(), Err(DraftError::BlankSchedule));
    let spec = padded.to_spec().unwrap();
    assert_eq!(spec.name, "Receipts");
    assert_eq!(spec.trigger, schedule("0 9 * * MON"));
}

#[test]
fn a_watched_folder_needs_an_absolute_path() {
    let none = AutomationDraft {
        trigger: TriggerKind::WatchedFolder,
        ..filled()
    };
    let relative = AutomationDraft {
        watched: Some("Inbox".into()),
        ..none.clone()
    };
    let absolute = AutomationDraft {
        watched: Some("/home/me/Inbox".into()),
        ..none.clone()
    };

    assert_eq!(none.to_spec(), Err(DraftError::NoWatchedFolder));
    assert_eq!(relative.to_spec(), Err(DraftError::RelativeWatchedFolder));
    assert_eq!(
        absolute.to_spec().unwrap().trigger,
        TriggerSpec::WatchedFolder {
            path: "/home/me/Inbox".into()
        }
    );
}

#[test]
fn triggers_without_settings_ignore_what_the_other_kinds_hold() {
    for (kind, spec) in [
        (TriggerKind::LocalWebhook, TriggerSpec::LocalWebhook),
        (TriggerKind::LoginOrWake, TriggerSpec::LoginOrWake),
        (TriggerKind::TerminalCommand, TriggerSpec::TerminalCommand),
    ] {
        let draft = AutomationDraft {
            trigger: kind,
            watched: Some("Inbox".into()),
            schedule: String::new(),
            ..filled()
        };

        assert_eq!(draft.to_spec().unwrap().trigger, spec);
    }
}

#[test]
fn a_grant_above_the_access_level_is_left_for_the_daemon_to_refuse() {
    let draft = AutomationDraft {
        access: AccessLevel::Sandboxed,
        grants: vec![Grant::BrowserControl],
        ..filled()
    };

    let spec = draft.to_spec().unwrap();

    assert_eq!(spec.access, AccessLevel::Sandboxed);
    assert_eq!(spec.grants, [Grant::BrowserControl]);
}

#[test]
fn a_lower_access_level_drops_the_grants_it_doesnt_permit() {
    let mut draft = AutomationDraft {
        access: AccessLevel::FullAccess,
        grants: vec![Grant::BrowserControl, Grant::ComputerUse],
        ..filled()
    };

    draft.set_access(AccessLevel::HomeAccess);
    assert_eq!(draft.grants, [Grant::BrowserControl]);

    draft.set_access(AccessLevel::Sandboxed);
    assert_eq!(draft.access, AccessLevel::Sandboxed);
    assert_eq!(draft.grants, Vec::<Grant>::new());
}

#[test]
fn switching_grants_in_the_editor_keeps_their_order_and_each_once() {
    let mut draft = filled();

    draft.set_grant(Grant::ComputerUse, true);
    draft.set_grant(Grant::BrowserControl, true);
    draft.set_grant(Grant::BrowserControl, true);
    assert_eq!(draft.grants, [Grant::BrowserControl, Grant::ComputerUse]);

    draft.set_grant(Grant::ComputerUse, false);
    assert_eq!(draft.to_spec().unwrap().grants, [Grant::BrowserControl]);
}

#[test]
fn every_kind_of_automation_round_trips_through_a_draft() {
    let triggers = [
        schedule("*/5 * * * *"),
        TriggerSpec::WatchedFolder {
            path: "/home/me/Inbox".into(),
        },
        TriggerSpec::LocalWebhook,
        TriggerSpec::LoginOrWake,
        TriggerSpec::TerminalCommand,
    ];
    for trigger in triggers {
        let mut automation = info(1, "Receipts", trigger);
        automation.spec.project = Some(
            "0190f0e2-6c1e-7b1a-9f00-000000000101"
                .parse::<ProjectId>()
                .unwrap(),
        );
        automation.spec.grants = vec![Grant::BrowserControl];

        let draft = AutomationDraft::from_info(&automation);

        assert_eq!(draft.to_spec(), Ok(automation.spec));
    }
}

#[test]
fn a_folder_is_added_once_and_removed_by_path() {
    let mut draft = filled();

    draft.add_folder("/home/me/Receipts".into(), FolderMode::ReadAndWrite);
    draft.add_folder("/home/me/Taxes".into(), FolderMode::ReadAndWrite);
    draft.add_folder("/home/me/Taxes".into(), FolderMode::ReadAndWrite);
    draft.remove_folder(Path::new("/home/me/Receipts"));

    assert_eq!(draft.folders, [PathBuf::from("/home/me/Taxes")]);
}

#[test]
fn a_read_only_folder_goes_into_the_spec_and_leaves_it_when_removed() {
    let mut draft = filled();

    draft.add_folder("/home/me/Photos".into(), FolderMode::ReadOnly);
    draft.set_folder_mode(Path::new("/home/me/Shared"), FolderMode::ReadOnly);

    assert_eq!(
        draft.to_spec().map(|spec| spec.read_only),
        Ok(vec![
            PathBuf::from("/home/me/Photos"),
            PathBuf::from("/home/me/Shared")
        ])
    );

    draft.remove_folder(Path::new("/home/me/Photos"));
    draft.set_folder_mode(Path::new("/home/me/Shared"), FolderMode::ReadAndWrite);

    assert_eq!(draft.folders, Vec::<PathBuf>::new());
    assert_eq!(draft.read_only, Vec::<PathBuf>::new());
}

#[test]
fn moving_a_draft_to_another_project_drops_marks_on_the_old_projects_folders() {
    let mut draft = filled();
    draft.add_folder("/home/me/Photos".into(), FolderMode::ReadOnly);
    draft.set_folder_mode(Path::new("/home/me/Shared"), FolderMode::ReadOnly);

    draft.set_project(None);
    assert_eq!(draft.read_only.len(), 2, "staying put changes nothing");

    let other: ProjectId = "0190f0e2-6c1e-7b1a-9f00-0000000000a2".parse().unwrap();
    draft.set_project(Some(other));

    assert_eq!(draft.read_only, [PathBuf::from("/home/me/Photos")]);
}

#[test]
fn the_list_keeps_the_daemons_order_and_drops_the_runs_of_a_deleted_one() {
    let mut list = AutomationList::default();
    list.reset(vec![
        info(2, "weekly report", TriggerSpec::LoginOrWake),
        info(1, "Receipts", schedule("0 9 * * *")),
    ]);
    list.set_runs(automation_id(1), vec![run(1, 1, 5, None)]);
    list.set_runs(automation_id(9), vec![run(2, 2, 5, None)]);

    let names = |list: &AutomationList| -> Vec<String> {
        list.iter().map(|a| a.spec.name.clone()).collect()
    };
    assert_eq!(names(&list), ["weekly report", "Receipts"]);
    assert!(!list.has_runs(automation_id(9)));

    // Renamed, it keeps its place; a new one goes last.
    list.changed(info(2, "Archive", TriggerSpec::LoginOrWake));
    list.changed(info(3, "Alpha", TriggerSpec::TerminalCommand));
    assert_eq!(names(&list), ["Archive", "Receipts", "Alpha"]);

    list.removed(automation_id(1));
    assert_eq!(list.runs(automation_id(1)), &[]);
    assert!(list.get(automation_id(1)).is_none());
}

#[test]
fn a_reset_keeps_the_runs_of_an_automation_that_is_still_there() {
    let mut list = AutomationList::default();
    list.reset(vec![info(1, "Receipts", schedule("0 9 * * *"))]);
    list.set_runs(automation_id(1), vec![run(1, 1, 5, None)]);

    list.reset(vec![info(1, "Receipts", schedule("0 9 * * *"))]);

    assert_eq!(list.runs(automation_id(1)).len(), 1);
}

#[test]
fn runs_that_couldnt_be_read_are_remembered_until_a_read_works_or_they_are_shown() {
    let mut list = AutomationList::default();
    list.reset(vec![info(1, "Receipts", schedule("0 9 * * *"))]);

    list.set_runs_failed(automation_id(1), true);
    assert!(list.runs_failed(automation_id(1)));

    list.set_runs_failed(automation_id(1), false);
    assert!(!list.runs_failed(automation_id(1)));

    list.set_runs_failed(automation_id(1), true);
    list.set_runs(automation_id(1), vec![run(1, 1, 5, None)]);
    assert!(!list.runs_failed(automation_id(1)));

    // Runs on screen are kept when a later read fails.
    list.set_runs_failed(automation_id(1), true);
    assert!(!list.runs_failed(automation_id(1)));
    assert_eq!(list.runs(automation_id(1)).len(), 1);
}

#[test]
fn time_reads_as_a_person_says_it() {
    let now = 10 * DAY_MS;
    assert_eq!(relative(now + 20_000, now), "in under a minute");
    assert_eq!(relative(now - 20_000, now), "just now");
    assert_eq!(relative(now + 5 * MINUTE_MS, now), "in 5 min");
    assert_eq!(relative(now - 90 * MINUTE_MS, now), "2 h ago");
    assert_eq!(relative(now + 30 * HOUR_MS, now), "in 1 d");
    assert_eq!(relative(now - 3 * DAY_MS, now), "3 d ago");
}

#[test]
fn time_rounds_to_the_nearest_unit_and_never_shows_60_min_or_24_h() {
    let now = 10 * DAY_MS;
    let later = |distance| relative(now + distance, now);
    assert_eq!(later(MINUTE_MS), "in 1 min");
    assert_eq!(later(HOUR_MS - MINUTE_MS), "in 59 min");
    assert_eq!(later(HOUR_MS - MINUTE_MS / 2), "in 1 h");
    assert_eq!(later(HOUR_MS + 29 * MINUTE_MS), "in 1 h");
    assert_eq!(later(HOUR_MS + 30 * MINUTE_MS), "in 2 h");
    assert_eq!(later(DAY_MS - HOUR_MS / 2), "in 1 d");
    assert_eq!(later(DAY_MS - HOUR_MS), "in 23 h");
    assert_eq!(later(DAY_MS + 11 * HOUR_MS), "in 1 d");
    assert_eq!(later(DAY_MS + 12 * HOUR_MS), "in 2 d");
    assert_eq!(later(45 * HOUR_MS), "in 2 d");
}

#[test]
fn a_row_says_the_problem_before_anything_else() {
    let now = 1_000_000;
    let mut receipts = info(1, "Receipts", schedule("0 9 * * *"));
    receipts.next_run = Some(now + 5 * MINUTE_MS);
    assert_eq!(summary(&receipts, None, now).text, "Next Run in 5 min");

    receipts.problem = Some("The schedule has no next run.".to_owned());
    assert_eq!(
        summary(&receipts, None, now),
        Summary {
            text: WONT_START.to_string(),
            problem: Some("The schedule has no next run.".to_owned())
        }
    );

    let inbox = info(
        2,
        "Inbox",
        TriggerSpec::WatchedFolder {
            path: "/home/me/Inbox".into(),
        },
    );
    assert_eq!(summary(&inbox, None, now).text, "Watching Inbox");
    let hook = info(3, "Hook", TriggerSpec::LocalWebhook);
    assert_eq!(summary(&hook, None, now).text, "Local webhook");
}

#[test]
fn a_row_leads_with_its_projects_name() {
    let now = 1_000_000;
    let mut receipts = info(1, "Receipts", schedule("0 9 * * *"));
    receipts.next_run = Some(now + 2 * HOUR_MS);

    assert_eq!(
        summary(&receipts, Some("Taxes 2026"), now),
        Summary {
            text: "Taxes 2026 · Next Run in 2 h".to_owned(),
            problem: None
        }
    );
    assert_eq!(summary(&receipts, None, now).text, "Next Run in 2 h");

    receipts.problem = Some("The schedule has no next run.".to_owned());
    assert_eq!(
        summary(&receipts, Some("Taxes 2026"), now),
        Summary {
            text: format!("Taxes 2026 · {WONT_START}"),
            problem: Some("The schedule has no next run.".to_owned())
        }
    );
}

#[test]
fn a_disabled_row_says_so_after_its_project_and_nothing_else() {
    let now = 1_000_000;
    let mut receipts = info(1, "Receipts", schedule("0 9 * * *"));
    receipts.enabled = false;
    receipts.armed = false;
    // A problem left over from before it was turned off doesn't show.
    receipts.problem = Some("The schedule has no next run.".to_owned());

    assert_eq!(
        summary(&receipts, None, now),
        Summary {
            text: "Disabled".to_owned(),
            problem: None
        }
    );
    assert_eq!(
        summary(&receipts, Some("Taxes 2026"), now).text,
        "Taxes 2026 · Disabled"
    );
}

#[test]
fn a_run_shows_the_state_the_daemon_resolved_and_the_title_its_task_has_now() {
    let mut tasks = TaskList::default();
    tasks.reset(vec![TaskInfo {
        title: Some("Live title".to_owned()),
        status: TaskStatus::Working,
        ..task_info(2)
    }]);
    let mut waiting = run(4, 4, 400, None);
    waiting.state = RunState::AwaitingApproval;
    let runs = [
        run(1, 1, 100, Some(RunOutcome::Completed)),
        run(2, 2, 200, None),
        run(3, 3, 300, Some(RunOutcome::Failed)),
        waiting,
        run(5, 5, 500, Some(RunOutcome::Interrupted)),
    ];

    let rows = run_rows(&runs, &tasks, 100 + 3 * HOUR_MS);

    assert_eq!(
        rows.iter().map(|r| (r.state, r.tone)).collect::<Vec<_>>(),
        [
            ("Completed", Tone::Good),
            ("Running", Tone::Working),
            ("Failed", Tone::Bad),
            ("Awaiting approval", Tone::Attention),
            ("Interrupted", Tone::Neutral),
        ]
    );
    assert_eq!(rows[0].task, Some(task_id(1)));
    assert_eq!(rows[0].started, "3 h ago");
    assert_eq!(rows[0].cause, "Schedule");
    assert_eq!(rows[1].title, "Live title");
    assert_eq!(rows[2].title, "Run 3");
}

#[test]
fn every_run_state_is_worded_from_the_catalogue() {
    let _language = ensemblr_lang::serial();
    let worded = || RUN_STATES.map(state_label);

    assert_eq!(
        worded(),
        [
            "Running",
            "Awaiting approval",
            "Awaiting answer",
            "Completed",
            "Failed",
            "Interrupted",
        ]
    );
    ensemblr_lang::set(ensemblr_lang::Language::German);
    assert_eq!(
        worded(),
        [
            "Läuft",
            "Wartet auf Freigabe",
            "Wartet auf Antwort",
            "Abgeschlossen",
            "Fehlgeschlagen",
            "Unterbrochen",
        ]
    );
}

#[test]
fn a_run_whose_task_was_deleted_stays_in_history_and_opens_nothing() {
    let mut tasks = TaskList::default();
    tasks.reset(vec![TaskInfo {
        title: Some("Stale title".to_owned()),
        ..task_info(1)
    }]);
    let mut gone = run(1, 1, 100, None);
    gone.task_deleted = true;
    gone.title = None;
    gone.state = RunState::Interrupted;

    let rows = run_rows(&[gone], &tasks, 100 + 3 * HOUR_MS);

    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].task, None);
    assert_eq!(rows[0].title, "Task deleted");
    assert_eq!(rows[0].state, "Interrupted");
    assert_eq!(rows[0].cause, "Schedule");
    assert_eq!(rows[0].started, "3 h ago");
}

#[test]
fn the_terminal_command_names_the_automation_by_its_slug() {
    let list = AutomationList::default();

    assert_eq!(
        terminal_command("receipts", None, &list),
        "concierge run receipts"
    );
    assert_eq!(
        terminal_command("How's it going", None, &list),
        "concierge run hows-it-going"
    );
    assert_eq!(terminal_command("-x", None, &list), "concierge run x");
    assert_eq!(
        terminal_command("?!", None, &list),
        "concierge run automation"
    );
    // A new Automation with no name yet.
    assert_eq!(terminal_command("", None, &list), "concierge run");
}

#[test]
fn the_terminal_command_numbers_a_slug_another_automation_has() {
    let mut list = AutomationList::default();
    list.reset(vec![
        info(1, "Receipts", TriggerSpec::TerminalCommand),
        info(3, "Digest", TriggerSpec::TerminalCommand),
    ]);

    // A new Automation with a name another one has.
    assert_eq!(
        terminal_command("Receipts", None, &list),
        "concierge run receipts-2"
    );
    // The one that has it keeps it.
    assert_eq!(
        terminal_command("Receipts", Some(automation_id(1)), &list),
        "concierge run receipts"
    );
    // Another renamed to it.
    assert_eq!(
        terminal_command("receipts", Some(automation_id(3)), &list),
        "concierge run receipts-2"
    );
}

#[test]
fn the_terminal_command_keeps_a_numbered_slug_while_the_name_makes_it() {
    let mut second = info(2, "Receipts", TriggerSpec::TerminalCommand);
    second.slug = "receipts-2".to_owned();
    let mut list = AutomationList::default();
    list.reset(vec![
        info(1, "Receipts", TriggerSpec::TerminalCommand),
        second,
    ]);

    assert_eq!(
        terminal_command("RECEIPTS!", Some(automation_id(2)), &list),
        "concierge run receipts-2"
    );
    assert_eq!(
        terminal_command("Taxes", Some(automation_id(2)), &list),
        "concierge run taxes"
    );
}

#[test]
fn a_webhook_secret_stays_out_of_the_debug_form_of_a_listed_automation() {
    let mut hook = info(1, "Hook", TriggerSpec::LocalWebhook);
    hook.webhook = Some(WebhookInfo {
        url: "http://127.0.0.1:1/hooks/x".to_owned(),
        secret: "very-secret-value".to_owned(),
    });
    let mut list = AutomationList::default();

    list.reset(vec![hook]);

    assert!(!format!("{list:?}").contains("very-secret-value"));
}

/// Returns an idle Task with id [`task_id`] of `n`.
fn task_info(n: u8) -> TaskInfo {
    TaskInfo {
        id: task_id(n),
        ..state(None, Vec::new()).task
    }
}

#[test]
fn a_schedule_with_too_few_parts_says_why_in_the_apps_language() {
    let _serial = ensemblr_lang::serial();
    ensemblr_lang::set(ensemblr_lang::Language::German);

    let said = DraftError::BadSchedule(InvalidSchedule::FieldCount(4)).to_string();

    assert!(said.contains("Teile"), "{said}");
    assert!(!said.contains("parts"), "{said}");
}

#[test]
fn a_refused_expression_is_said_in_the_apps_language() {
    let _serial = ensemblr_lang::serial();
    ensemblr_lang::set(ensemblr_lang::Language::German);
    let draft = AutomationDraft {
        trigger: TriggerKind::Schedule,
        schedule: "99 9 * * *".to_owned(),
        ..filled()
    };

    let said: Vec<String> = draft.problems().iter().map(ToString::to_string).collect();

    assert_eq!(said, [tr("automations-header-bad-schedule")]);
}

#[test]
fn the_run_machines_line_is_said_in_the_apps_language() {
    let _serial = ensemblr_lang::serial();
    ensemblr_lang::set(ensemblr_lang::Language::German);
    let mut automation = info(1, "Receipts", schedule("0 9 * * *"));
    automation.spec.machines = Some(RunMachinesSpec::Every);

    assert_eq!(
        run_machines_note(&automation).as_deref(),
        Some("Läuft auf jedem Rechner")
    );

    automation.spec.machines = None;
    automation.runs_here = false;
    automation.machine_names = vec!["desktop".to_owned(), "laptop".to_owned()];

    assert_eq!(
        run_machines_note(&automation).as_deref(),
        Some("Läuft auf desktop und laptop")
    );
}
