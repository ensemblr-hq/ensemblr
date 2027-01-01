//! One of every event Concierge writes, each spelling of a value that
//! changes the bytes included, built the same way on every run: ids from
//! `Uuid::from_u128`, fixed text and no clock. The fixtures under
//! `tests/fixtures/events/` are these events as the log stores them.
//!
//! The order also folds: Projects, Tasks, their activity, Automations and
//! Runs, Skills and files, then the deletes. `concierge-store`'s
//! `main_database` test appends the list to a store as it stands.

use concierge_core::{
    Access, AccessLevel, AccountChoice, AccountId, ApprovalMode, AskReason, Automation,
    AutomationId, ConnectorChange, ConnectorChoices, ConnectorName, ConnectorSetting, EmailAddress,
    EnsemblrProject, FailureCause, Folder, FolderMode, Grant, Harness, Limit, MachineId, Model,
    Name, Output, OutputChange, Project, ProjectId, Run, RunCause, RunId, RunMachines, RunOutcome,
    Schedule, SessionId, Skill, SkillName, Slug, Task, TaskDefinition, TaskId, ThinkingLevel,
    Trigger, TriggerKind, TurnFailure, WebhookSecret,
};
use concierge_event::{
    AnsweredQuestion, Author, AutomationEvent, BlobHash, BlobRef, BlobSeal, Event, FileContent,
    FilesEvent, NoticeRemedy, PermissionOutcome, ProjectEvent, ProjectFile, ProjectFileRoot,
    ScratchFile, SkillEvent, TaskActivity, TaskEvent,
};
use uuid::Uuid;

/// Every event, by the name of its fixture.
pub(crate) fn every_variant() -> Vec<(&'static str, Event)> {
    [
        projects(),
        created_tasks(),
        task_changes(),
        task_settings(),
        links(),
        task_sharing(),
        messages_and_tools(),
        outputs(),
        agents(),
        notices_and_prompts(),
        failures(),
        automations(),
        runs(),
        skills(),
        files(),
        deletes(),
    ]
    .concat()
}

/// The Ensemblr Projects a Project and a Task link.
fn links() -> Vec<(&'static str, Event)> {
    let project = project_id(1);
    let task = task_id(1);
    vec![
        (
            "project-ensemblr-projects-set",
            ProjectEvent::EnsemblrProjectsSet {
                project,
                projects: ensemblr_projects(),
            }
            .into(),
        ),
        (
            "project-ensemblr-projects-set-empty",
            ProjectEvent::EnsemblrProjectsSet {
                project,
                projects: Vec::new(),
            }
            .into(),
        ),
        (
            "task-ensemblr-projects-set",
            TaskEvent::EnsemblrProjectsSet {
                task,
                projects: ensemblr_projects(),
            }
            .into(),
        ),
    ]
}

fn ensemblr_projects() -> Vec<EnsemblrProject> {
    vec![
        EnsemblrProject::new("4f1c2b7e-website", "Website").unwrap(),
        EnsemblrProject::new("9a0d3e5f-api", "API").unwrap(),
    ]
}

fn task_id(n: u128) -> TaskId {
    TaskId::from_uuid(Uuid::from_u128(n))
}

fn project_id(n: u128) -> ProjectId {
    ProjectId::from_uuid(Uuid::from_u128(0x100 + n))
}

fn session(n: u128) -> SessionId {
    SessionId::from_uuid(Uuid::from_u128(0x200 + n))
}

fn automation_id(n: u128) -> AutomationId {
    AutomationId::from_uuid(Uuid::from_u128(0x300 + n))
}

fn run_id(n: u128) -> RunId {
    RunId::from_uuid(Uuid::from_u128(0x400 + n))
}

fn account() -> AccountId {
    AccountId::from_uuid(Uuid::from_u128(0x501))
}

fn machine(n: u128) -> MachineId {
    MachineId::from_uuid(Uuid::from_u128(0x600 + n))
}

fn name(text: &str) -> Name {
    Name::new(text).unwrap()
}

fn folder(path: &str) -> Folder {
    Folder::new(path).unwrap()
}

fn connector(text: &str) -> ConnectorName {
    ConnectorName::new(text).unwrap()
}

fn email() -> EmailAddress {
    EmailAddress::parse("bo@example.com").unwrap()
}

fn text(value: &str) -> String {
    value.to_owned()
}

/// Choices that name a Connector of each setting and set the rest.
fn choices() -> ConnectorChoices {
    [
        (Some(connector("linear")), ConnectorSetting::Allowed),
        (
            Some(connector("plugin:hm:mailspring")),
            ConnectorSetting::AskFirst,
        ),
        (Some(connector("claude.ai Slack")), ConnectorSetting::Off),
        (None, ConnectorSetting::AskFirst),
    ]
    .into_iter()
    .fold(ConnectorChoices::new(), |choices, (connector, setting)| {
        choices.changed(&ConnectorChange {
            connector,
            setting: Some(setting),
        })
    })
}

fn projects() -> Vec<(&'static str, Event)> {
    let project = project_id(1);
    let notes = folder("/home/ada/notes");
    let archive = folder("/home/ada/archive");
    vec![
        (
            "project-created-with-folders",
            ProjectEvent::Created(
                Project::new(project, name("Journal"))
                    .with_folder(notes.clone())
                    .with_folder_mode(archive.clone(), FolderMode::ReadOnly),
            )
            .into(),
        ),
        (
            "project-created-bare",
            ProjectEvent::Created(Project::new(project_id(2), name("Receipts"))).into(),
        ),
        (
            "project-renamed",
            ProjectEvent::Renamed {
                project,
                name: name("Diary"),
            }
            .into(),
        ),
        (
            "project-folder-attached-read-and-write",
            ProjectEvent::FolderAttached {
                project,
                folder: folder("/home/ada/drafts"),
                mode: FolderMode::ReadAndWrite,
            }
            .into(),
        ),
        (
            "project-folder-attached-read-only",
            ProjectEvent::FolderAttached {
                project,
                folder: folder("/home/ada/photos"),
                mode: FolderMode::ReadOnly,
            }
            .into(),
        ),
        (
            "project-folder-mode-changed",
            ProjectEvent::FolderModeChanged {
                project,
                folder: notes.clone(),
                mode: FolderMode::ReadOnly,
            }
            .into(),
        ),
        (
            "project-folder-detached",
            ProjectEvent::FolderDetached {
                project,
                folder: archive,
            }
            .into(),
        ),
        (
            "project-placed",
            ProjectEvent::Placed { project, rank: -2 }.into(),
        ),
        (
            "project-connectors-changed-empty",
            ProjectEvent::ConnectorsChanged {
                project,
                choices: ConnectorChoices::new(),
            }
            .into(),
        ),
        (
            "project-connectors-changed",
            ProjectEvent::ConnectorsChanged {
                project,
                choices: choices(),
            }
            .into(),
        ),
        (
            "project-folder-mapped",
            ProjectEvent::FolderMapped {
                project,
                folder: notes.clone(),
                path: Some(folder("/Users/ada/notes")),
            }
            .into(),
        ),
        (
            "project-folder-mapped-forgotten",
            ProjectEvent::FolderMapped {
                project,
                folder: notes,
                path: None,
            }
            .into(),
        ),
    ]
}

fn task(n: u128) -> Task {
    Task::new(
        task_id(n),
        session(n),
        Access::new(AccessLevel::FolderAccess),
        ApprovalMode::Ask,
    )
}

fn created_tasks() -> Vec<(&'static str, Event)> {
    let full = Access::new(AccessLevel::FullAccess)
        .with_grant(Grant::BrowserControl)
        .unwrap()
        .with_grant(Grant::ComputerUse)
        .unwrap();
    let in_project = Task::new(task_id(5), session(5), full, ApprovalMode::NeverAsk)
        .in_project(project_id(1))
        .with_folder(folder("/home/ada/notes"))
        .with_folder_mode(folder("/home/ada/reference"), FolderMode::ReadOnly);
    vec![
        ("task-created", TaskEvent::Created(task(1)).into()),
        (
            "task-created-with-model-and-thinking-level",
            TaskEvent::Created(
                task(2)
                    .with_model(Some(Model::new("opus").unwrap()))
                    .with_thinking_level(Some(ThinkingLevel::High)),
            )
            .into(),
        ),
        (
            "task-created-codex",
            TaskEvent::Created(task(3).with_harness(Harness::Codex)).into(),
        ),
        (
            "task-created-pi",
            TaskEvent::Created(task(4).with_harness(Harness::Pi)).into(),
        ),
        (
            "task-created-in-a-project",
            TaskEvent::Created(in_project).into(),
        ),
    ]
}

fn task_changes() -> Vec<(&'static str, Event)> {
    let task = task_id(1);
    let notes = folder("/home/ada/notes");
    vec![
        (
            "task-renamed",
            TaskEvent::Renamed {
                task,
                title: name("Plan the trip"),
            }
            .into(),
        ),
        ("task-pinned", TaskEvent::Pinned { task, rank: 3 }.into()),
        ("task-unpinned", TaskEvent::Unpinned { task }.into()),
        (
            "task-placed",
            TaskEvent::Placed {
                task,
                place: 7_303_329_331_200_000,
            }
            .into(),
        ),
        (
            "task-moved",
            TaskEvent::Moved {
                task,
                project: Some(project_id(2)),
            }
            .into(),
        ),
        (
            "task-moved-out",
            TaskEvent::Moved {
                task,
                project: None,
            }
            .into(),
        ),
        (
            "task-folder-attached-read-and-write",
            TaskEvent::FolderAttached {
                task,
                folder: notes.clone(),
                mode: FolderMode::ReadAndWrite,
            }
            .into(),
        ),
        (
            "task-folder-attached-read-only",
            TaskEvent::FolderAttached {
                task,
                folder: folder("/home/ada/photos"),
                mode: FolderMode::ReadOnly,
            }
            .into(),
        ),
        (
            "task-folder-mode-changed",
            TaskEvent::FolderModeChanged {
                task,
                folder: notes.clone(),
                mode: FolderMode::ReadOnly,
            }
            .into(),
        ),
        (
            "task-folder-mapped",
            TaskEvent::FolderMapped {
                task,
                folder: notes.clone(),
                path: Some(folder("/Users/ada/notes")),
            }
            .into(),
        ),
        (
            "task-folder-mapped-forgotten",
            TaskEvent::FolderMapped {
                task,
                folder: notes.clone(),
                path: None,
            }
            .into(),
        ),
        (
            "task-folder-detached",
            TaskEvent::FolderDetached {
                task,
                folder: notes,
            }
            .into(),
        ),
    ]
}

fn task_settings() -> Vec<(&'static str, Event)> {
    let task = task_id(1);
    let access = |access_level| -> Event {
        TaskEvent::AccessChanged {
            task,
            access: Access::new(access_level),
        }
        .into()
    };
    let approval = |approval_mode| -> Event {
        TaskEvent::ApprovalModeChanged {
            task,
            approval_mode,
        }
        .into()
    };
    vec![
        ("task-access-sandboxed", access(AccessLevel::Sandboxed)),
        ("task-access-folder", access(AccessLevel::FolderAccess)),
        ("task-access-home", access(AccessLevel::HomeAccess)),
        ("task-access-full", access(AccessLevel::FullAccess)),
        ("task-approval-ask", approval(ApprovalMode::Ask)),
        ("task-approval-auto", approval(ApprovalMode::Auto)),
        ("task-approval-never-ask", approval(ApprovalMode::NeverAsk)),
        (
            "task-model-changed",
            TaskEvent::ModelChanged {
                task,
                model: Some(Model::new("sonnet").unwrap()),
            }
            .into(),
        ),
        (
            "task-model-default",
            TaskEvent::ModelChanged { task, model: None }.into(),
        ),
        (
            "task-thinking-level-changed",
            TaskEvent::ThinkingLevelChanged {
                task,
                level: Some(ThinkingLevel::Xhigh),
            }
            .into(),
        ),
        (
            "task-thinking-level-default",
            TaskEvent::ThinkingLevelChanged { task, level: None }.into(),
        ),
        (
            "task-harness-changed",
            TaskEvent::HarnessChanged {
                task: task_id(2),
                harness: Harness::Codex,
                model: Some(Model::new("gpt-5.5").unwrap()),
                level: Some(ThinkingLevel::Max),
            }
            .into(),
        ),
        (
            "task-harness-changed-to-defaults",
            TaskEvent::HarnessChanged {
                task: task_id(2),
                harness: Harness::ClaudeCode,
                model: None,
                level: None,
            }
            .into(),
        ),
    ]
}

fn task_sharing() -> Vec<(&'static str, Event)> {
    let task = task_id(1);
    vec![
        (
            "task-account-picked",
            TaskEvent::AccountPicked {
                task,
                account: AccountChoice::Account(account()),
            }
            .into(),
        ),
        (
            "task-account-picked-this-machine-only",
            TaskEvent::AccountPicked {
                task,
                account: AccountChoice::ThisMachineOnly,
            }
            .into(),
        ),
        (
            "task-session-started",
            TaskEvent::SessionStarted {
                task: task_id(3),
                session: session(0x30),
            }
            .into(),
        ),
        (
            "task-connectors-changed",
            TaskEvent::ConnectorsChanged {
                task,
                choices: choices(),
            }
            .into(),
        ),
        ("task-archived", TaskEvent::Archived { task }.into()),
        ("task-unarchived", TaskEvent::Unarchived { task }.into()),
        (
            "task-collaborator-invited",
            TaskEvent::CollaboratorInvited {
                task,
                account: account(),
                email: email(),
                public_key: Some(text("cHVibGljIGtleQ==")),
            }
            .into(),
        ),
        (
            "task-collaborator-invited-without-key",
            TaskEvent::CollaboratorInvited {
                task,
                account: account(),
                email: email(),
                public_key: None,
            }
            .into(),
        ),
        (
            "task-collaborator-removed",
            TaskEvent::CollaboratorRemoved {
                task,
                account: account(),
                email: email(),
                epoch: Some(2),
            }
            .into(),
        ),
        (
            "task-collaborator-removed-without-epoch",
            TaskEvent::CollaboratorRemoved {
                task,
                account: account(),
                email: email(),
                epoch: None,
            }
            .into(),
        ),
    ]
}

fn messages_and_tools() -> Vec<(&'static str, Event)> {
    let task = task_id(1);
    let subagent = Some(text("toolu_agent"));
    let finished = |output: &str, failed, refused, subagent| -> Event {
        TaskActivity::ToolFinished {
            task,
            call: text("toolu_read"),
            output: text(output),
            failed,
            refused,
            subagent,
            cause: None,
        }
        .into()
    };
    vec![
        (
            "activity-message-user",
            TaskActivity::Message {
                task,
                author: Author::User,
                text: text("Read @notes.md and the attached \"plan\"\nthen sum up"),
                attachments: vec!["/scratch/attachments/plan.pdf".into()],
                mentions: vec!["/home/ada/notes/notes.md".into()],
                subagent: None,
            }
            .into(),
        ),
        (
            "activity-message-claude",
            TaskActivity::Message {
                task,
                author: Author::Claude,
                text: text("Here is the summary: ✓ café"),
                attachments: Vec::new(),
                mentions: Vec::new(),
                subagent: None,
            }
            .into(),
        ),
        (
            "activity-message-subagent",
            TaskActivity::Message {
                task,
                author: Author::Claude,
                text: text("a.txt says alpha"),
                attachments: Vec::new(),
                mentions: Vec::new(),
                subagent: subagent.clone(),
            }
            .into(),
        ),
        (
            "activity-tool-called",
            TaskActivity::ToolCalled {
                task,
                call: text("toolu_agent"),
                tool: text("Agent"),
                input: text(r#"{"description":"Read alpha"}"#),
                subagent: None,
            }
            .into(),
        ),
        (
            "activity-tool-called-subagent",
            TaskActivity::ToolCalled {
                task,
                call: text("toolu_read"),
                tool: text("Read"),
                input: text(r#"{"file_path":"/home/ada/a.txt"}"#),
                subagent: subagent.clone(),
            }
            .into(),
        ),
        (
            "activity-tool-finished",
            finished("alpha", false, false, None),
        ),
        (
            "activity-tool-finished-failed",
            finished("No such file", true, false, None),
        ),
        (
            "activity-tool-finished-refused",
            finished("The user refused", true, true, None),
        ),
        (
            "activity-tool-finished-subagent",
            finished("alpha", false, false, subagent),
        ),
    ]
}

fn outputs() -> Vec<(&'static str, Event)> {
    let task = task_id(1);
    vec![
        (
            "activity-output-created",
            TaskActivity::OutputRecorded {
                task,
                output: Output::new("/home/ada/notes/summary.md", OutputChange::Created).unwrap(),
            }
            .into(),
        ),
        (
            "activity-output-changed",
            TaskActivity::OutputRecorded {
                task,
                output: Output::new("/home/ada/notes/notes.md", OutputChange::Changed).unwrap(),
            }
            .into(),
        ),
    ]
}

/// An agent started on another Harness with a model, and one on its
/// Harness's default.
fn agents() -> Vec<(&'static str, Event)> {
    let started = |harness, model: Option<&str>| -> Event {
        TaskActivity::AgentStarted {
            task: task_id(1),
            call: text("toolu_start"),
            harness,
            model: model.map(text),
            description: text("Check the totals"),
        }
        .into()
    };
    vec![
        (
            "activity-agent-started",
            started(Harness::Codex, Some("gpt-6.3-astra")),
        ),
        (
            "activity-agent-started-default-model",
            started(Harness::ClaudeCode, None),
        ),
    ]
}

fn notices_and_prompts() -> Vec<(&'static str, Event)> {
    let task = task_id(1);
    let notice = |remedy| -> Event {
        TaskActivity::Notice {
            task,
            text: text("MCP server ledger did not start"),
            remedy,
            cause: None,
        }
        .into()
    };
    let [first, second, third, fourth] = permissions();
    vec![
        ("activity-notice", notice(None)),
        (
            "activity-notice-network-settings",
            notice(Some(NoticeRemedy::NetworkSettings {
                refused: vec![text("mcp.linear.app"), text("api.example.com")],
            })),
        ),
        (
            "activity-notice-connectors",
            notice(Some(NoticeRemedy::Connectors {
                connectors: vec![text("ledger")],
            })),
        ),
        (
            "activity-notice-continue",
            notice(Some(NoticeRemedy::Continue)),
        ),
        (
            "activity-command-output",
            TaskActivity::CommandOutput {
                task,
                command: Some(text("mcp")),
                text: text("| Server | Status |\n| --- | --- |\n| ledger | connected |"),
            }
            .into(),
        ),
        (
            "activity-command-output-unnamed",
            TaskActivity::CommandOutput {
                task,
                command: None,
                text: text("Context: 12%"),
            }
            .into(),
        ),
        (
            "activity-questions-answered",
            TaskActivity::QuestionsAnswered {
                task,
                call: Some(text("toolu_ask")),
                questions: vec![
                    AnsweredQuestion {
                        header: text("Format"),
                        question: text("Which format should the summary use?"),
                        answer: Some(text("Bullet points")),
                        notes: Some(text("Keep it short")),
                    },
                    AnsweredQuestion {
                        header: text("Length"),
                        question: text("How long?"),
                        answer: None,
                        notes: None,
                    },
                ],
                declined: false,
            }
            .into(),
        ),
        (
            "activity-questions-declined",
            TaskActivity::QuestionsAnswered {
                task,
                call: None,
                questions: vec![AnsweredQuestion {
                    header: text("Format"),
                    question: text("Which format?"),
                    answer: None,
                    notes: None,
                }],
                declined: true,
            }
            .into(),
        ),
        ("activity-permission-approval-mode-allowed", first),
        (
            "activity-permission-permanent-delete-allowed-for-task",
            second,
        ),
        ("activity-permission-outside-access-level-denied", third),
        ("activity-permission-connector-asks-first-withdrawn", fourth),
    ]
}

/// Turns and an agent that failed, with why.
fn failures() -> Vec<(&'static str, Event)> {
    let task = task_id(1);
    let failed = |failure, said: &str, status| -> Event {
        TaskActivity::Notice {
            task,
            text: text("The turn failed: Claude is not signed in."),
            remedy: None,
            cause: Some(FailureCause::said(failure, said).with_status(status)),
        }
        .into()
    };
    let crashed = TaskActivity::ToolFinished {
        task,
        call: text("toolu_agent"),
        output: text("Codex stopped: its process exited with status 101."),
        failed: true,
        refused: false,
        subagent: None,
        cause: Some(FailureCause::said(
            TurnFailure::Crash { exit: Some(101) },
            "thread 'main' panicked",
        )),
    };
    vec![
        (
            "activity-notice-failed-turn",
            failed(
                TurnFailure::NotSignedIn,
                "OAuth token refresh failed (400): invalid_grant",
                Some(400),
            ),
        ),
        (
            "activity-notice-failed-turn-rate-limit",
            failed(
                TurnFailure::RateLimit {
                    resets_at: Some(1_800_000_000_000),
                },
                "429 Too Many Requests",
                None,
            ),
        ),
        (
            "activity-notice-failed-turn-limit",
            failed(
                TurnFailure::LimitReached {
                    limit: Limit::Turns,
                },
                "max turns",
                None,
            ),
        ),
        ("activity-tool-finished-failed-agent", crashed.into()),
    ]
}

/// A prompt for each reason a Task asks, each ending its own way.
fn permissions() -> [Event; 4] {
    let task = task_id(1);
    let asked = |reason,
                 outcome,
                 call: Option<&str>,
                 trigger: Option<&str>,
                 deleter: Option<&str>,
                 subagent: Option<&str>|
     -> Event {
        TaskActivity::PermissionAsked {
            task,
            call: call.map(text),
            tool: text("Bash"),
            reason,
            trigger: trigger.map(text),
            deleter: deleter.map(text),
            outcome,
            subagent: subagent.map(text),
        }
        .into()
    };
    [
        asked(
            AskReason::ApprovalMode,
            PermissionOutcome::Allowed,
            Some("toolu_1"),
            None,
            None,
            None,
        ),
        asked(
            AskReason::PermanentDelete,
            PermissionOutcome::AllowedForTask,
            Some("toolu_2"),
            Some("rm -rf build"),
            Some("rm"),
            None,
        ),
        asked(
            AskReason::OutsideAccessLevel,
            PermissionOutcome::Denied,
            Some("toolu_3"),
            Some("/etc/hosts"),
            None,
            Some("toolu_agent"),
        ),
        asked(
            AskReason::ConnectorAsksFirst,
            PermissionOutcome::Withdrawn,
            None,
            Some("plugin:hm:mailspring"),
            None,
            None,
        ),
    ]
}

fn automation(n: u128, title: &str, trigger: Trigger) -> Automation {
    let definition = TaskDefinition::new(
        "Sort the receipts",
        Access::new(AccessLevel::FolderAccess),
        ApprovalMode::Auto,
    )
    .unwrap();
    Automation::new(
        automation_id(n),
        name(title),
        definition,
        trigger,
        RunMachines::one(machine(1)),
    )
}

fn automations() -> Vec<(&'static str, Event)> {
    let secret = WebhookSecret::new("s".repeat(WebhookSecret::MIN_LEN)).unwrap();
    let definition = TaskDefinition::new(
        "File what arrives",
        Access::new(AccessLevel::HomeAccess),
        ApprovalMode::Ask,
    )
    .unwrap()
    .in_project(project_id(1))
    .with_folder(folder("/home/ada/inbox"))
    .with_folder_mode(folder("/home/ada/reference"), FolderMode::ReadOnly);
    let in_project = Automation::new(
        automation_id(6),
        name("Inbox"),
        definition,
        Trigger::WatchedFolder(folder("/home/ada/inbox")),
        RunMachines::only([machine(2), machine(1)]).unwrap(),
    )
    .with_slug(Slug::new("inbox-2").unwrap())
    .with_enabled(false);
    let saved = |automation| -> Event { AutomationEvent::Saved(automation).into() };
    vec![
        (
            "automation-saved-schedule",
            saved(automation(
                1,
                "Receipts",
                Trigger::Schedule(Schedule::new("0 9 * * 1")),
            )),
        ),
        (
            "automation-saved-local-webhook",
            saved(automation(2, "Webhook", Trigger::LocalWebhook(secret))),
        ),
        (
            "automation-saved-login-or-wake",
            saved(automation(3, "Morning", Trigger::LoginOrWake).with_machines(RunMachines::EVERY)),
        ),
        (
            "automation-saved-terminal-command",
            saved(automation(4, "Command", Trigger::TerminalCommand)),
        ),
        ("automation-saved-in-a-project", saved(in_project)),
        (
            "automation-placed",
            AutomationEvent::Placed {
                automation: automation_id(1),
                rank: 4,
            }
            .into(),
        ),
        (
            "automation-connectors-changed",
            AutomationEvent::ConnectorsChanged {
                automation: automation_id(1),
                choices: ConnectorChoices::only([connector("linear")]),
            }
            .into(),
        ),
    ]
}

fn runs() -> Vec<(&'static str, Event)> {
    let ended = |n, outcome| -> Event {
        AutomationEvent::RunEnded {
            run: run_id(n),
            outcome,
        }
        .into()
    };
    vec![
        (
            "automation-run-started-by-trigger",
            AutomationEvent::RunStarted(Run::new(
                run_id(1),
                automation_id(1),
                task_id(0x41),
                RunCause::Trigger(TriggerKind::Schedule),
            ))
            .into(),
        ),
        (
            "automation-run-started-now",
            AutomationEvent::RunStarted(Run::new(
                run_id(2),
                automation_id(4),
                task_id(0x42),
                RunCause::RunNow,
            ))
            .into(),
        ),
        ("automation-run-completed", ended(1, RunOutcome::Completed)),
        ("automation-run-failed", ended(2, RunOutcome::Failed)),
        (
            "automation-run-interrupted",
            ended(3, RunOutcome::Interrupted),
        ),
    ]
}

fn skill_name() -> SkillName {
    SkillName::new("pdf-forms").unwrap()
}

/// Every Skill event, each with its fixture's name. Returns them.
fn skills() -> Vec<(&'static str, Event)> {
    let skill =
        Skill::parse("---\nname: pdf-forms\ndescription: Fill in PDF forms\n---\nUse it.\n")
            .unwrap();
    vec![
        ("skill-saved", Event::Skill(SkillEvent::Saved(skill))),
        (
            "skill-disabled",
            Event::Skill(SkillEvent::Enabled {
                skill: skill_name(),
                enabled: false,
            }),
        ),
        (
            "skill-enabled",
            Event::Skill(SkillEvent::Enabled {
                skill: skill_name(),
                enabled: true,
            }),
        ),
    ]
}

fn blob(bytes: &[u8]) -> BlobRef {
    BlobRef {
        hash: BlobHash::of(bytes),
        size: u64::try_from(bytes.len()).unwrap(),
        seal: None,
    }
}

fn sealed(bytes: &[u8]) -> BlobRef {
    BlobRef {
        seal: Some(BlobSeal {
            name: BlobHash::from_bytes([0xab; 32]),
            key: [7; 32],
        }),
        ..blob(bytes)
    }
}

/// Every Files event, each with its fixture's name. Returns them.
fn files() -> Vec<(&'static str, Event)> {
    let task = task_id(1);
    let scratch = |path: &str, content| ScratchFile {
        path: path.into(),
        content,
    };
    vec![
        (
            "files-scratch-stored",
            Event::Files(FilesEvent::ScratchStored {
                task,
                files: vec![
                    scratch("sealed.txt", FileContent::Stored(sealed(b"sealed"))),
                    scratch("notes/plain.txt", FileContent::Stored(blob(b"plain"))),
                    scratch("video.mp4", FileContent::TooLarge { size: 734_003_200 }),
                    scratch("gone.txt", FileContent::Removed),
                ],
            }),
        ),
        (
            "files-session-stored-sealed",
            Event::Files(FilesEvent::SessionStored {
                task,
                session: session(1),
                part: 0,
                blob: sealed(b"transcript"),
            }),
        ),
        (
            "files-session-stored",
            Event::Files(FilesEvent::SessionStored {
                task,
                session: session(1),
                part: 1,
                blob: blob(b"more transcript"),
            }),
        ),
        (
            "files-project-instructions-stored",
            Event::Files(FilesEvent::ProjectFileStored {
                project: project_id(1),
                file: ProjectFile {
                    root: ProjectFileRoot::Directory,
                    path: "CLAUDE.md".into(),
                },
                content: FileContent::Stored(blob(b"# Journal\n")),
                base: Some(BlobHash::of(b"# Diary\n")),
            }),
        ),
        (
            "files-project-memory-removed",
            Event::Files(FilesEvent::ProjectFileStored {
                project: project_id(1),
                file: ProjectFile {
                    root: ProjectFileRoot::Memory,
                    path: "MEMORY.md".into(),
                },
                content: FileContent::Removed,
                base: None,
            }),
        ),
    ]
}

/// Every event that deletes something, each with its fixture's name. Returns
/// them.
fn deletes() -> Vec<(&'static str, Event)> {
    vec![
        (
            "automation-deleted",
            AutomationEvent::Deleted {
                automation: automation_id(4),
            }
            .into(),
        ),
        (
            "skill-deleted",
            Event::Skill(SkillEvent::Deleted {
                skill: skill_name(),
            }),
        ),
        (
            "task-deleted",
            TaskEvent::Deleted { task: task_id(4) }.into(),
        ),
        (
            "project-deleted",
            ProjectEvent::Deleted {
                project: project_id(2),
            }
            .into(),
        ),
    ]
}
