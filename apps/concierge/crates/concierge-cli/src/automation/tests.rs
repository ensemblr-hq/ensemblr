//! Parsing `concierge automation`'s arguments, the specs they make and the
//! tables it prints.

use std::path::PathBuf;

use concierge_client::{
    AutomationSpec, RunCause, RunInfo, RunOutcome, RunState, TaskStatus, TriggerSpec, WebhookInfo,
};
use concierge_core::{AccessLevel, ApprovalMode, Grant, ProjectId};

use super::{
    AutomationInfo, AutomationRef, Fields, Removals, TriggerArguments, automation_table,
    edited_spec, run_table, until, webhook_lines,
};
use crate::{CliError, Level};

fn info(id: &str, name: &str) -> AutomationInfo {
    AutomationInfo {
        id: id.parse().unwrap(),
        slug: concierge_core::Slug::of(name).to_string(),
        spec: AutomationSpec {
            name: name.to_owned(),
            prompt: "Say hello".to_owned(),
            project: None,
            folders: Vec::new(),
            read_only: Vec::new(),
            access: AccessLevel::FullAccess,
            grants: Vec::new(),
            approval_mode: ApprovalMode::Auto,
            trigger: TriggerSpec::Schedule {
                cron: "0 9 * * MON".to_owned(),
            },
            machines: None,
        },
        machine_names: Vec::new(),
        runs_here: true,
        enabled: true,
        armed: false,
        problem: None,
        next_run: Some(2 * 3_600_000),
        last_run: None,
        webhook: None,
        account: concierge_core::AccountChoice::ThisMachineOnly,
    }
}

#[test]
fn an_automation_is_named_by_its_name_before_the_start_of_an_id() {
    let automations = [
        info("0190f0e2-6c1e-7b1a-9f00-000000000001", "Receipts"),
        info("0290f0e2-6c1e-7b1a-9f00-000000000002", "0190"),
    ];
    let pick = |typed: &str| typed.parse::<AutomationRef>().unwrap().pick(&automations);

    assert_eq!(pick("receipts").unwrap(), automations[0].id);
    assert_eq!(pick("0190").unwrap(), automations[1].id);
    assert_eq!(pick("0290f0").unwrap(), automations[1].id);
    assert!(pick("Garden").is_err());
    assert!(pick("").is_err());
}

#[test]
fn an_automation_is_named_by_its_slug_before_another_ones_name() {
    let mut second = info("0290f0e2-6c1e-7b1a-9f00-000000000002", "Receipts");
    second.slug = "receipts-2".to_owned();
    let mut third = info("0390f0e2-6c1e-7b1a-9f00-000000000003", "receipts-2");
    third.slug = "receipts-2-2".to_owned();
    let automations = [
        info("0190f0e2-6c1e-7b1a-9f00-000000000001", "How's it going"),
        second,
        third,
    ];
    let pick = |typed: &str| typed.parse::<AutomationRef>().unwrap().pick(&automations);

    assert_eq!(pick("hows-it-going").unwrap(), automations[0].id);
    assert_eq!(pick("receipts-2").unwrap(), automations[1].id);
    assert_eq!(pick("receipts-2-2").unwrap(), automations[2].id);
    assert!(pick("hows").is_err());
}

#[test]
fn two_automations_with_one_name_are_told_apart_by_their_slugs() {
    let mut second = info("0290f0e2-6c1e-7b1a-9f00-000000000002", "receipts");
    second.slug = "receipts-2".to_owned();
    let automations = [
        info("0190f0e2-6c1e-7b1a-9f00-000000000001", "Receipts"),
        second,
    ];
    let pick = |typed: &str| typed.parse::<AutomationRef>().unwrap().pick(&automations);

    assert_eq!(pick("receipts").unwrap(), automations[0].id);
    assert_eq!(pick("receipts-2").unwrap(), automations[1].id);
    match pick("Receipts") {
        Err(CliError::Usage(message)) => {
            assert!(message.contains("receipts, receipts-2"), "{message}");
        }
        other => panic!("{other:?}"),
    }
}

#[test]
fn the_table_says_what_starts_each_automation_and_when_it_runs_next() {
    let table = automation_table(
        &[info("0190f0e2-6c1e-7b1a-9f00-000000000001", "Receipts")],
        0,
    );

    assert_eq!(
        table,
        "0190f0e2-6c1e-7b1a-9f00-000000000001  receipts  Receipts  \
         schedule \"0 9 * * MON\"  not armed  next in 2h  last never\n"
    );
    assert!(automation_table(&[], 0).starts_with("No Automations yet."));
}

#[test]
fn the_table_says_whether_the_trigger_is_armed_and_what_is_wrong_when_it_is_not() {
    let mut watching = info("0190f0e2-6c1e-7b1a-9f00-000000000001", "Receipts");
    watching.armed = true;
    let mut stuck = info("0190f0e2-6c1e-7b1a-9f00-000000000002", "Backup");
    stuck.problem = Some("The schedule has no next run.".to_owned());

    let table = automation_table(&[watching, stuck], 0);

    let lines: Vec<&str> = table.lines().collect();
    assert!(lines[0].contains("  armed  next"), "{table}");
    assert!(lines[1].contains("  not armed  next"), "{table}");
    assert_eq!(lines[2], "    ! The schedule has no next run.");
}

#[test]
fn the_table_says_off_for_an_automation_turned_off() {
    let mut off = info("0190f0e2-6c1e-7b1a-9f00-000000000001", "Receipts");
    off.enabled = false;
    off.next_run = None;

    let table = automation_table(&[off], 0);

    assert!(table.contains("  off  next -"), "{table}");
}

fn project() -> ProjectId {
    "0190f0e2-6c1e-7b1a-9f00-000000000101".parse().unwrap()
}

fn edit(fields: Fields, trigger: TriggerArguments, removals: &Removals) -> AutomationSpec {
    let mut current = info("0190f0e2-6c1e-7b1a-9f00-000000000001", "Receipts").spec;
    current.project = Some(project());
    current.folders = vec!["/home/me/Receipts".into()];
    current.grants = vec![Grant::BrowserControl];
    edited_spec(current, fields, None, trigger, removals)
}

#[test]
fn an_edit_that_names_nothing_changes_nothing() {
    let spec = edit(
        Fields::default(),
        TriggerArguments::default(),
        &Removals::default(),
    );

    let mut expected = info("0190f0e2-6c1e-7b1a-9f00-000000000001", "Receipts").spec;
    expected.project = Some(project());
    expected.folders = vec!["/home/me/Receipts".into()];
    expected.grants = vec![Grant::BrowserControl];
    assert_eq!(spec, expected);
}

#[test]
fn folders_named_on_an_edit_replace_the_automations_folders() {
    let spec = edit(
        Fields {
            folders: vec!["/home/me/Taxes".into()],
            ..Fields::default()
        },
        TriggerArguments::default(),
        &Removals::default(),
    );

    assert_eq!(spec.folders, [PathBuf::from("/home/me/Taxes")]);
}

#[test]
fn an_edit_can_take_away_the_project_the_folders_and_the_grants() {
    let spec = edit(
        Fields::default(),
        TriggerArguments::default(),
        &Removals {
            no_project: true,
            no_folders: true,
            no_grants: true,
            all_connectors: false,
        },
    );

    assert_eq!(spec.project, None);
    assert_eq!(spec.folders, Vec::<PathBuf>::new());
    assert_eq!(spec.grants, Vec::<Grant>::new());
}

#[test]
fn an_edit_changes_the_access_level_the_approval_mode_and_the_trigger_it_names() {
    let spec = edit(
        Fields {
            name: Some("Digest".to_owned()),
            access: Some(Level::Home),
            ask: true,
            ..Fields::default()
        },
        TriggerArguments {
            login: true,
            ..TriggerArguments::default()
        },
        &Removals::default(),
    );

    assert_eq!(spec.name, "Digest");
    assert_eq!(spec.access, AccessLevel::HomeAccess);
    assert_eq!(spec.approval_mode, ApprovalMode::Ask);
    assert_eq!(spec.trigger, TriggerSpec::LoginOrWake);
    assert_eq!(spec.prompt, "Say hello");
}

#[test]
fn an_edit_that_names_a_project_moves_the_automation_into_it() {
    let other: ProjectId = "0190f0e2-6c1e-7b1a-9f00-000000000102".parse().unwrap();
    let mut current = info("0190f0e2-6c1e-7b1a-9f00-000000000001", "Receipts").spec;
    current.project = Some(project());

    let spec = edited_spec(
        current,
        Fields::default(),
        Some(other),
        TriggerArguments::default(),
        &Removals::default(),
    );

    assert_eq!(spec.project, Some(other));
}

#[test]
fn a_webhook_automation_shows_its_url_and_secret() {
    let mut hook = info("0190f0e2-6c1e-7b1a-9f00-000000000001", "Hook");
    hook.spec.trigger = TriggerSpec::LocalWebhook;
    hook.webhook = Some(WebhookInfo {
        url: "http://127.0.0.1:7/hooks/x".to_owned(),
        secret: "s3cret".to_owned(),
    });

    assert_eq!(
        webhook_lines(&hook).unwrap(),
        "url     http://127.0.0.1:7/hooks/x\nsecret  s3cret\n"
    );
}

#[test]
fn an_automation_without_a_webhook_says_what_starts_it_instead() {
    let Err(CliError::Usage(message)) =
        webhook_lines(&info("0190f0e2-6c1e-7b1a-9f00-000000000001", "Receipts"))
    else {
        panic!("expected a usage error");
    };

    assert!(message.contains("has no webhook"), "{message}");
    assert!(message.contains("a schedule"), "{message}");
}

fn run(task: &str, state: RunState, outcome: Option<RunOutcome>) -> RunInfo {
    RunInfo {
        id: "0190f0e2-6c1e-7b1a-9f00-000000000301".parse().unwrap(),
        automation: "0190f0e2-6c1e-7b1a-9f00-000000000201".parse().unwrap(),
        task: task.parse().unwrap(),
        cause: RunCause::Schedule,
        started: 0,
        title: Some("Sort receipts".to_owned()),
        task_deleted: false,
        status: TaskStatus::Idle,
        outcome,
        state,
    }
}

#[test]
fn the_run_table_shows_the_state_the_daemon_resolved() {
    let table = run_table(
        &[
            run(
                "0190f0e2-6c1e-7b1a-9f00-000000000001",
                RunState::AwaitingApproval,
                None,
            ),
            run(
                "0190f0e2-6c1e-7b1a-9f00-000000000002",
                RunState::Completed,
                Some(RunOutcome::Completed),
            ),
        ],
        2 * 3_600_000,
    );

    let lines: Vec<&str> = table.lines().collect();
    assert!(
        lines[0].contains("  Awaiting approval  Sort receipts"),
        "{table}"
    );
    assert!(
        lines[1].contains("  Completed          Sort receipts"),
        "{table}"
    );
    assert!(run_table(&[], 0).starts_with("No Runs yet."));
}

#[test]
fn the_run_table_names_a_run_whose_task_was_deleted() {
    let deleted = RunInfo {
        task_deleted: true,
        title: None,
        ..run(
            "0190f0e2-6c1e-7b1a-9f00-000000000001",
            RunState::Interrupted,
            None,
        )
    };

    let table = run_table(&[deleted], 0);

    assert!(
        table.contains("  Interrupted        (task deleted)"),
        "{table}"
    );
}

#[test]
fn a_name_cant_repaint_the_terminal() {
    let table = automation_table(
        &[info(
            "0190f0e2-6c1e-7b1a-9f00-000000000001",
            "Receipts\u{1b}[2J",
        )],
        0,
    );

    assert!(!table.contains('\u{1b}'), "{table:?}");
}

#[test]
fn a_time_ahead_reads_in_the_largest_whole_unit() {
    assert_eq!(until(10, 20), "now");
    assert_eq!(until(5 * 60_000, 0), "in 5m");
    assert_eq!(until(3 * 3_600_000, 0), "in 3h");
    assert_eq!(until(2 * 86_400_000, 0), "in 2d");
}
#[derive(Debug, clap::Parser)]
struct Wrapper {
    #[command(subcommand)]
    command: super::AutomationCommand,
}

fn parsed(arguments: &[&str]) -> Result<Wrapper, clap::Error> {
    use clap::Parser as _;
    Wrapper::try_parse_from(std::iter::once("automation").chain(arguments.iter().copied()))
}

#[test]
fn connector_repeats_and_all_connectors_conflicts_with_it_on_edit() {
    let made = parsed(&[
        "create",
        "--name",
        "Triage",
        "--prompt",
        "Go",
        "--terminal",
        "--connector",
        "mailspring",
        "--connector",
        "Slack",
    ])
    .unwrap();
    let super::AutomationCommand::Create { fields, .. } = made.command else {
        panic!("not a create");
    };

    assert_eq!(fields.connectors, ["mailspring", "Slack"]);
    assert!(parsed(&["edit", "triage", "--all-connectors"]).is_ok());
    assert!(
        parsed(&[
            "edit",
            "triage",
            "--connector",
            "mailspring",
            "--all-connectors"
        ])
        .is_err()
    );
    assert!(parsed(&["create", "--all-connectors"]).is_err());
}

#[test]
fn machine_repeats_and_every_machine_conflicts_with_it() {
    let made = parsed(&[
        "create",
        "--name",
        "Tidy",
        "--prompt",
        "Go",
        "--login",
        "--machine",
        "desktop",
        "--machine",
        "laptop",
    ])
    .unwrap();
    let super::AutomationCommand::Create { fields, .. } = made.command else {
        panic!("not a create");
    };

    assert_eq!(fields.machines, ["desktop", "laptop"]);
    assert!(parsed(&["edit", "tidy", "--every-machine"]).is_ok());
    assert!(parsed(&["edit", "tidy", "--every-machine", "--machine", "desktop"]).is_err());
}

#[test]
fn an_automation_that_runs_elsewhere_names_its_machines_under_its_line() {
    let mut elsewhere = info("0190f0e2-6c1e-7b1a-9f00-000000000001", "Receipts");
    elsewhere.machine_names = vec!["desktop".to_owned(), "studio".to_owned()];
    elsewhere.runs_here = false;

    let table = automation_table(&[elsewhere], 0);

    assert!(
        table.contains("\n    Runs on desktop and studio\n"),
        "{table}"
    );
}

#[test]
fn read_only_folders_on_an_edit_replace_the_marks_and_survive_an_edit_that_names_none() {
    let marked = |current_marks: Vec<PathBuf>, fields: Fields, removals: &Removals| {
        let mut current = info("0190f0e2-6c1e-7b1a-9f00-000000000001", "Receipts").spec;
        current.folders = vec!["/home/me/Receipts".into()];
        current.read_only = current_marks;
        edited_spec(current, fields, None, TriggerArguments::default(), removals)
    };
    let receipts = vec![PathBuf::from("/home/me/Receipts")];

    let kept = marked(receipts.clone(), Fields::default(), &Removals::default());
    let replaced = marked(
        receipts.clone(),
        Fields {
            read_only: vec!["/home/me/Project".into()],
            ..Fields::default()
        },
        &Removals::default(),
    );
    let new_folders = marked(
        receipts.clone(),
        Fields {
            folders: vec!["/home/me/Taxes".into()],
            ..Fields::default()
        },
        &Removals::default(),
    );
    let none = marked(
        receipts.clone(),
        Fields::default(),
        &Removals {
            no_folders: true,
            ..Removals::default()
        },
    );

    assert_eq!(kept.read_only, receipts);
    assert_eq!(replaced.read_only, [PathBuf::from("/home/me/Project")]);
    assert_eq!(new_folders.read_only, Vec::<PathBuf>::new());
    assert_eq!(none.read_only, Vec::<PathBuf>::new());
}

#[test]
fn read_only_is_parsed_as_a_list_of_absolute_folders() {
    let Ok(Wrapper {
        command: super::AutomationCommand::Create { fields, .. },
    }) = parsed(&["create", "--read-only", "/a", "--read-only", "/b"])
    else {
        panic!("--read-only must parse on create");
    };

    assert_eq!(fields.read_only, [PathBuf::from("/a"), PathBuf::from("/b")]);
}

#[test]
fn the_table_lists_an_automations_read_only_folders() {
    let mut automation = info("0190f0e2-6c1e-7b1a-9f00-000000000001", "Receipts");
    automation.spec.read_only = vec!["/home/me/Receipts".into()];

    let table = automation_table(&[automation], 0);

    assert!(
        table.contains("\n    Read only: /home/me/Receipts\n"),
        "{table}"
    );
}

#[test]
fn adding_a_folder_on_an_edit_keeps_the_read_only_mark_of_a_folder_it_keeps() {
    let mut current = info("0190f0e2-6c1e-7b1a-9f00-000000000001", "Receipts").spec;
    current.folders = vec!["/home/me/Receipts".into()];
    current.read_only = vec!["/home/me/Receipts".into()];
    let fields = Fields {
        folders: vec!["/home/me/Receipts".into(), "/home/me/Taxes".into()],
        ..Fields::default()
    };

    let edited = edited_spec(
        current,
        fields,
        None,
        TriggerArguments::default(),
        &Removals::default(),
    );

    assert_eq!(edited.read_only, [PathBuf::from("/home/me/Receipts")]);
}

#[test]
fn changing_the_project_on_an_edit_drops_the_old_projects_read_only_marks() {
    let edited_with = |named: Option<ProjectId>, removals: &Removals| {
        let mut current = info("0190f0e2-6c1e-7b1a-9f00-000000000001", "Receipts").spec;
        current.project = Some(project());
        current.folders = vec!["/home/me/Receipts".into()];
        current.read_only = vec!["/home/me/Receipts".into(), "/home/me/Project".into()];
        edited_spec(
            current,
            Fields::default(),
            named,
            TriggerArguments::default(),
            removals,
        )
    };
    let other: ProjectId = "0190f0e2-6c1e-7b1a-9f00-000000000102".parse().unwrap();

    let same = edited_with(Some(project()), &Removals::default());
    let moved = edited_with(Some(other), &Removals::default());
    let none = edited_with(
        None,
        &Removals {
            no_project: true,
            ..Removals::default()
        },
    );

    assert_eq!(
        same.read_only,
        [
            PathBuf::from("/home/me/Receipts"),
            PathBuf::from("/home/me/Project")
        ]
    );
    assert_eq!(moved.read_only, [PathBuf::from("/home/me/Receipts")]);
    assert_eq!(none.read_only, [PathBuf::from("/home/me/Receipts")]);
}

#[test]
fn an_automations_name_matches_in_any_case_outside_ascii() {
    let automations = [
        info("0190f0e2-6c1e-7b1a-9f00-000000000001", "Ärger"),
        info("0190f0e2-6c1e-7b1a-9f00-000000000002", "ΟΣ"),
        info("0190f0e2-6c1e-7b1a-9f00-000000000003", "Straße"),
    ];
    let sharp = "STRAẞE"
        .parse::<AutomationRef>()
        .unwrap()
        .pick(&automations);
    assert_eq!(sharp.unwrap(), automations[2].id);
    let greek = "οσ".parse::<AutomationRef>().unwrap().pick(&automations);
    assert_eq!(greek.unwrap(), automations[1].id);

    let picked = "ärger".parse::<AutomationRef>().unwrap().pick(&automations);

    assert_eq!(picked.unwrap(), automations[0].id);
}
