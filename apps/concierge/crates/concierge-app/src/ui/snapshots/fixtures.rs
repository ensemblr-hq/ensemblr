//! The Projects, Tasks and history the Main window's scenes are drawn with.

use super::*;

/// The id of fixture Task `n`.
pub(super) fn task_id(n: u8) -> TaskId {
    format!("0190f0e2-6c1e-7b1a-9f00-0000000000{n:02}")
        .parse()
        .unwrap()
}

/// The id of fixture Project `n`.
pub(super) fn project_id(n: u8) -> ProjectId {
    format!("0190f0e2-6c1e-7b1a-9f00-0000000001{n:02}")
        .parse()
        .unwrap()
}

/// The Projects the sidebar is drawn with.
pub(super) fn projects() -> Vec<ProjectInfo> {
    vec![
        ProjectInfo {
            id: project_id(1),
            name: "Taxes 2026".to_owned(),
            folders: vec!["/home/me/Documents/Invoices".into()],
            read_only: Vec::new(),
            conflicts: Vec::new(),
            places: Vec::new(),
            account: concierge_core::AccountChoice::ThisMachineOnly,
            ensemblr_projects: Vec::new(),
        },
        ProjectInfo {
            id: project_id(2),
            name: "Home".to_owned(),
            folders: vec!["/home/me/Documents/Home".into()],
            read_only: Vec::new(),
            conflicts: Vec::new(),
            places: Vec::new(),
            account: concierge_core::AccountChoice::ThisMachineOnly,
            ensemblr_projects: Vec::new(),
        },
    ]
}

/// Fixture Task `n` named `title`, in `status`, last active at `last_activity`.
pub(super) fn task(n: u8, title: &str, status: TaskStatus, last_activity: u64) -> TaskInfo {
    TaskInfo {
        id: task_id(n),
        title: Some(title.to_owned()),
        archived: false,
        pinned: None,
        project: None,
        folders: Vec::new(),
        read_only: Vec::new(),
        access: AccessLevel::FullAccess,
        grants: Vec::new(),
        approval_mode: ApprovalMode::Ask,
        model: None,
        thinking_level: None,
        harness: concierge_core::Harness::ClaudeCode,
        harness_missing: false,
        can_change_harness: false,
        status,
        created: 0,
        last_activity,
        place: i64::try_from(last_activity).unwrap_or(i64::MAX),
        places: Vec::new(),
        account: concierge_core::AccountChoice::ThisMachineOnly,
        can_change_account: false,
        ensemblr_projects: Vec::new(),
    }
}

/// The Tasks the sidebar is drawn with.
pub(super) fn tasks() -> Vec<TaskInfo> {
    vec![
        TaskInfo {
            project: Some(project_id(1)),
            folders: vec!["/home/me/Downloads/Bank statements".into()],
            read_only: Vec::new(),
            ..task(
                1,
                "Sort the March invoices",
                TaskStatus::AwaitingApproval,
                50,
            )
        },
        task(2, "Plan the Lisbon trip", TaskStatus::Working, 40),
        TaskInfo {
            pinned: Some(0),
            ..task(3, "Summarise the board deck", TaskStatus::Idle, 30)
        },
        TaskInfo {
            project: Some(project_id(1)),
            pinned: Some(10),
            ..task(6, "Compare the Q1 receipts", TaskStatus::Idle, 25)
        },
        task(4, "Draft the newsletter", TaskStatus::Idle, 20),
        TaskInfo {
            project: Some(project_id(2)),
            ..task(
                5,
                "Rename the photo archive",
                TaskStatus::Failed {
                    message: "claude exited".to_owned(),
                },
                10,
            )
        },
    ]
}

/// Returns the history entry numbered `sequence` that holds `kind`.
pub(super) fn entry(sequence: u64, kind: EntryKind) -> Entry {
    Entry {
        id: EntryId {
            machine: MACHINE.parse::<MachineId>().unwrap(),
            sequence,
        },
        // A minute ago and on, so the working row's clock reads sensibly.
        at: now_ms() - 60_000 + sequence * 1_000,
        kind,
        subagent: None,
    }
}

/// Returns the message `author` wrote as `text`, the history entry numbered
/// `sequence`.
pub(super) fn message(sequence: u64, author: Author, text: &str) -> Entry {
    entry(sequence, says(author, text))
}

/// Returns `text` as a message `author` wrote, with nothing attached.
pub(super) fn says(author: Author, text: &str) -> EntryKind {
    EntryKind::Message {
        author,
        text: text.to_owned(),
        attachments: Vec::new(),
        mentions: Vec::new(),
        sender: None,
    }
}

/// Returns the call `call` of `tool` with `input`.
pub(super) fn calls(call: &str, tool: &str, input: &str) -> EntryKind {
    EntryKind::ToolCall {
        call: call.to_owned(),
        tool: tool.to_owned(),
        input: input.to_owned(),
    }
}

/// Returns what the call `call` gave back as `output`, and whether it
/// `failed`.
pub(super) fn returns(call: &str, output: &str, failed: bool) -> EntryKind {
    EntryKind::ToolResult {
        call: call.to_owned(),
        output: output.to_owned(),
        failed,
        refused: false,
        cause: None,
    }
}

/// The Task's history. Its Output is written under the temporary
/// directory, so the Task view finds it there and lists it.
pub(super) fn history() -> Vec<Entry> {
    let invoices = fixture_dir("Invoices/2026-03");
    let totals = invoices.join("totals.csv");
    write_fixture(&totals, "vendor,amount\nACME GmbH,1240.00\n");
    let tool = |sequence, call: &str, tool: &str, input: &str| {
        entry(
            sequence,
            EntryKind::ToolCall {
                call: call.to_owned(),
                tool: tool.to_owned(),
                input: input.to_owned(),
            },
        )
    };
    let result = |sequence, call: &str, output: &str| {
        entry(
            sequence,
            EntryKind::ToolResult {
                call: call.to_owned(),
                output: output.to_owned(),
                failed: false,
                refused: false,
                cause: None,
            },
        )
    };
    vec![
        entry(
            1,
            EntryKind::Message {
                author: Author::User,
                text: "Sort the March invoices into one summary I can send to my accountant."
                    .to_owned(),
                attachments: Vec::new(),
                mentions: Vec::new(),
                sender: None,
            },
        ),
        tool(2, "c1", "Bash", r#"{"command": "ls ~/Documents/Invoices/2026-03"}"#),
        result(3, "c1", "acme.pdf\nfigma.pdf\nhetzner.pdf\nlinear.pdf"),
        tool(4, "c2", "Read", r#"{"file_path": "/home/me/Documents/Invoices/2026-03/acme.pdf"}"#),
        result(5, "c2", "Invoice 2026-031 · ACME GmbH · EUR 1,240.00"),
        tool(
            6,
            "c4",
            "mcp__gmail__search_threads",
            r#"{"query": "invoice March 2026"}"#,
        ),
        result(7, "c4", "3 threads: Hetzner, Figma, Linear"),
        entry(
            8,
            EntryKind::Message {
                author: Author::Claude,
                text: "I found **four invoices** for March:\n\n| Vendor | Amount |\n| --- | ---: |\n| ACME GmbH | €1,240.00 |\n| Figma | €45.00 |\n| Hetzner | €38.12 |\n| Linear | €96.00 |\n\nI'll put them in `march-summary.md` next to the PDFs."
                    .to_owned(),
                attachments: Vec::new(),
                mentions: Vec::new(),
                sender: None,
            },
        ),
        entry(
            9,
            EntryKind::Output {
                path: totals,
                change: OutputChange::Created,
                work_file: false,
            },
        ),
        tool(
            10,
            "c3",
            "Write",
            r#"{"file_path": "/home/me/Documents/Invoices/2026-03/march-summary.md"}"#,
        ),
    ]
}

/// The permission prompt the open Task waits on.
pub(super) fn prompt() -> PermissionPrompt {
    PermissionPrompt {
        request: "perm-1".to_owned(),
        tool: "Write".to_owned(),
        display_name: Some("Write".to_owned()),
        description: Some("Create march-summary.md in Invoices/2026-03".to_owned()),
        input: "{\n  \"file_path\": \"/home/me/Documents/Invoices/2026-03/march-summary.md\",\n  \"content\": \"# March invoices\\n\\nTotal: €1,419.12\"\n}".to_owned(),
        reason: None,
        blocked_path: None,
        why: concierge_core::AskReason::ApprovalMode,
        trigger: None,
        allow_for_task: None,
        agent: None,
    }
}
