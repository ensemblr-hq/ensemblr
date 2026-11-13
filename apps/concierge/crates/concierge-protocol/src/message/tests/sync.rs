//! What syncing through the Sync server adds to the wire: other Machines'
//! turns, held messages, Folders' places, and how syncing goes.

use super::updates::failed_task_info;
use super::{FailureKind, RequestId, ServerFrame, Update};
use super::{PROJECT, TASK, project, round_trip, task};
use crate::account::{AccountEntry, SyncStatus};
use crate::project::{FolderPlace, FolderTarget, OutputInfo, ProjectInfo};
use crate::request::Request;
use crate::task::{ContextWindowUsage, TaskInfo, TaskStatus};
use concierge_core::OutputChange;
use serde_json::{Value, json};

#[test]
fn a_context_window_change_carries_the_tokens_used_and_the_window() {
    let update = ServerFrame::Update {
        subscription: RequestId(2),
        update: Update::ContextWindowChanged {
            context_window: Some(ContextWindowUsage {
                used: 19_848,
                window: 200_000,
            }),
        },
    };

    assert_eq!(
        round_trip(&update),
        json!({
            "frame": "update",
            "subscription": 2,
            "update": {
                "type": "context_window_changed",
                "context_window": {"used": 19_848, "window": 200_000},
            },
        })
    );
}

#[test]
fn another_machines_turn_is_a_status_that_is_not_busy() {
    let status = TaskStatus::Elsewhere {
        machine: "laptop".to_owned(),
        by: None,
    };

    assert_eq!(
        round_trip(&status),
        json!({"state": "elsewhere", "machine": "laptop"})
    );
    assert!(status.is_elsewhere());
    assert!(!status.is_busy());
    assert!(!status.awaits_user());
    assert!(!TaskStatus::Working.is_elsewhere());
}

#[test]
fn held_messages_and_the_lists_other_machines_changed_are_updates() {
    let held = Update::HeldChanged {
        held: vec![
            crate::HeldMessage {
                text: "and then?".to_owned(),
                attachments: Vec::new(),
            },
            crate::HeldMessage {
                text: String::new(),
                attachments: vec!["/scratch/report.pdf".into()],
            },
        ],
    };

    assert_eq!(
        round_trip(&held),
        json!({"type": "held_changed", "held": [
            {"text": "and then?"},
            {"text": "", "attachments": ["/scratch/report.pdf"]},
        ]})
    );
    assert_eq!(round_trip(&crate::Response::Held), json!({"type": "held"}));
    assert_eq!(
        round_trip(&Update::ProjectsChanged),
        json!({"type": "projects_changed"})
    );
    assert_eq!(
        round_trip(&Update::AutomationsChanged),
        json!({"type": "automations_changed"})
    );
}

#[test]
fn a_task_state_from_before_held_messages_reads_as_holding_none() {
    let json = json!({
        "task": serde_json::to_value(failed_task_info()).unwrap(),
        "last_entry": null,
        "partial": null,
        "prompts": [],
    });

    let state: crate::TaskState = serde_json::from_value(json).unwrap();

    assert_eq!(state.held, Vec::<crate::HeldMessage>::new());
}

#[test]
fn a_folder_place_says_where_it_is_here_and_where_it_came_from() {
    let mapped = FolderPlace {
        folder: "/Users/ada/Taxes".into(),
        here: Some("/home/ada/Taxes".into()),
        attached_on: Some("laptop".to_owned()),
    };
    let unmapped = FolderPlace {
        folder: "/home/ada/Bank".into(),
        here: None,
        attached_on: None,
    };

    assert_eq!(
        round_trip(&mapped),
        json!({
            "folder": "/Users/ada/Taxes",
            "here": "/home/ada/Taxes",
            "attached_on": "laptop",
        })
    );
    assert_eq!(
        round_trip(&unmapped),
        json!({"folder": "/home/ada/Bank", "here": null, "attached_on": null})
    );
}

#[test]
fn projects_tasks_outputs_and_automations_from_before_syncing_read_without_the_new_fields() {
    let project: ProjectInfo =
        serde_json::from_value(json!({"id": PROJECT, "name": "Taxes", "folders": []})).unwrap();
    let output: OutputInfo =
        serde_json::from_value(json!({"path": "/a.md", "change": "created"})).unwrap();
    let mut task = serde_json::to_value(failed_task_info()).unwrap();
    task.as_object_mut().unwrap().remove("places");
    let task: TaskInfo = serde_json::from_value(task).unwrap();

    assert!(project.places.is_empty() && project.conflicts.is_empty());
    assert_eq!(output.elsewhere, None);
    assert_eq!(task.places, Vec::<FolderPlace>::new());
}

#[test]
fn a_project_shows_its_places_and_conflicts() {
    let project = ProjectInfo {
        id: project(),
        name: "Taxes".to_owned(),
        folders: vec!["/Users/ada/Taxes".into()],
        read_only: Vec::new(),
        places: vec![FolderPlace {
            folder: "/Users/ada/Taxes".into(),
            here: None,
            attached_on: Some("laptop".to_owned()),
        }],
        conflicts: vec!["CLAUDE.conflict-laptop.md".into()],
        account: concierge_core::AccountChoice::ThisMachineOnly,
        ensemblr_projects: Vec::new(),
    };

    let json = round_trip(&project);

    assert_eq!(json["conflicts"], json!(["CLAUDE.conflict-laptop.md"]));
    assert_eq!(json["places"][0]["here"], Value::Null);
}

#[test]
fn an_output_only_on_another_machine_says_which() {
    let output = OutputInfo {
        path: "/Users/ada/Taxes/summary.md".into(),
        change: OutputChange::Changed,
        work_file: false,
        elsewhere: Some("laptop".to_owned()),
    };

    assert_eq!(round_trip(&output)["elsewhere"], json!("laptop"));
}

#[test]
fn a_signed_in_account_reports_how_syncing_goes() {
    let status = AccountEntry {
        account: "67e55044-10b1-426f-9247-bb680e5fe0c8".parse().unwrap(),
        server: "https://sync.example.com".to_owned(),
        email: "ada@example.com".to_owned(),
        alias: None,
        machines: Vec::new(),
        problem: None,
        sync: Some(SyncStatus {
            last_synced: Some(1_760_000_000_000),
            problem: Some("The server is down.".to_owned()),
            unsent: 3,
        }),
        signed_out_elsewhere: false,
    };

    let json = round_trip(&status);

    assert_eq!(
        json["sync"],
        json!({
            "last_synced": 1_760_000_000_000_i64,
            "problem": "The server is down.",
            "unsent": 3,
        })
    );
    let before: AccountEntry = serde_json::from_value(json!({
        "account": "67e55044-10b1-426f-9247-bb680e5fe0c8",
        "server": "https://sync.example.com",
        "email": "ada@example.com",
    }))
    .unwrap();
    assert!(before.sync.is_none());
}

#[test]
fn mapping_a_folder_names_what_it_belongs_to() {
    let project_request = Request::MapFolder {
        target: FolderTarget::Project { id: project() },
        folder: "/Users/ada/Taxes".into(),
        path: Some("/home/ada/Taxes".into()),
    };
    let forget = Request::MapFolder {
        target: FolderTarget::Task { id: task() },
        folder: "/Users/ada/Taxes".into(),
        path: None,
    };

    assert_eq!(
        round_trip(&project_request),
        json!({
            "type": "map_folder",
            "target": {"type": "project", "id": PROJECT},
            "folder": "/Users/ada/Taxes",
            "path": "/home/ada/Taxes",
        })
    );
    assert_eq!(
        round_trip(&forget),
        json!({
            "type": "map_folder",
            "target": {"type": "task", "id": TASK},
            "folder": "/Users/ada/Taxes",
            "path": null,
        })
    );
    let no_path: Request = serde_json::from_value(json!({
        "type": "map_folder",
        "target": {"type": "task", "id": TASK},
        "folder": "/Users/ada/Taxes",
    }))
    .unwrap();
    assert!(matches!(no_path, Request::MapFolder { path: None, .. }));
}

#[test]
fn a_folder_is_attached_read_and_write_unless_the_request_says_otherwise() {
    let older: Request = serde_json::from_value(json!({
        "type": "attach_folder",
        "task": TASK,
        "path": "/home/ada/Taxes",
    }))
    .unwrap();

    assert!(matches!(
        older,
        Request::AttachFolder {
            read_only: false,
            ..
        }
    ));
    assert_eq!(
        round_trip(&Request::SetFolderMode {
            target: FolderTarget::Task { id: task() },
            folder: "/home/ada/Taxes".into(),
            read_only: true,
        }),
        json!({
            "type": "set_folder_mode",
            "target": { "type": "task", "id": TASK },
            "folder": "/home/ada/Taxes",
            "read_only": true,
        })
    );
}

#[test]
fn a_message_is_held_back_by_unmapped_folders_unless_it_says_otherwise() {
    let default: Request =
        serde_json::from_value(json!({"type": "send_message", "task": TASK, "text": "hi"}))
            .unwrap();
    let without = round_trip(&Request::SendMessage {
        task: task(),
        text: "hi".to_owned(),
        attachments: Vec::new(),
        without_unmapped: true,
    });

    assert!(matches!(
        default,
        Request::SendMessage {
            without_unmapped: false,
            ..
        }
    ));
    assert_eq!(without["without_unmapped"], json!(true));
    assert_eq!(
        round_trip(&FailureKind::UnmappedFolders),
        json!("unmapped_folders")
    );
}

#[test]
fn a_collaborators_turn_names_whose_it_is() {
    let status = TaskStatus::Elsewhere {
        machine: "Bo's laptop".to_owned(),
        by: Some("bo@example.com".to_owned()),
    };

    assert_eq!(
        round_trip(&status),
        json!({"state": "elsewhere", "machine": "Bo's laptop", "by": "bo@example.com"})
    );
    assert!(status.is_elsewhere());
}

#[test]
fn inviting_removing_and_typing_are_task_requests() {
    let account: concierge_core::AccountId =
        "00000000-0000-0000-0000-0000000000a1".parse().unwrap();
    assert_eq!(
        round_trip(&Request::InviteCollaborator {
            task: task(),
            email: "bo@example.com".to_owned(),
        }),
        json!({"type": "invite_collaborator", "task": TASK, "email": "bo@example.com"})
    );
    assert_eq!(
        round_trip(&Request::RemoveCollaborator {
            task: task(),
            account,
        }),
        json!({
            "type": "remove_collaborator",
            "task": TASK,
            "account": "00000000-0000-0000-0000-0000000000a1",
        })
    );
    assert_eq!(
        round_trip(&Request::SetTyping {
            task: task(),
            typing: true,
        }),
        json!({"type": "set_typing", "task": TASK, "typing": true})
    );
}

#[test]
fn who_shares_a_task_and_who_types_in_it_are_updates_and_nobody_is_the_default() {
    let sharing = crate::Sharing {
        owner: Some("ada@example.com".to_owned()),
        collaborators: vec![crate::Collaborator {
            account: "00000000-0000-0000-0000-0000000000a1".parse().unwrap(),
            email: "bo@example.com".to_owned(),
        }],
        removed: false,
    };

    assert_eq!(
        round_trip(&Update::SharingChanged {
            sharing: sharing.clone(),
        }),
        json!({"type": "sharing_changed", "sharing": {
            "owner": "ada@example.com",
            "collaborators": [{
                "account": "00000000-0000-0000-0000-0000000000a1",
                "email": "bo@example.com",
            }],
        }})
    );
    assert!(sharing.is_shared());
    assert!(!sharing.is_owner());
    assert_eq!(
        round_trip(&Update::TypingChanged {
            typing: vec!["bo@example.com".to_owned()],
        }),
        json!({"type": "typing_changed", "typing": ["bo@example.com"]})
    );
    let nobody = crate::Sharing::default();
    assert!(!nobody.is_shared());
    assert!(nobody.is_owner());
    assert_eq!(round_trip(&nobody), json!({}));
}

#[test]
fn a_message_from_another_account_names_its_sender_and_ones_own_leaves_it_out() {
    let from = |sender: Option<&str>| crate::EntryKind::Message {
        author: crate::Author::User,
        sender: sender.map(str::to_owned),
        text: "hi".to_owned(),
        attachments: Vec::new(),
        mentions: Vec::new(),
    };

    assert_eq!(
        round_trip(&from(Some("bo@example.com"))),
        json!({"type": "message", "author": "user", "sender": "bo@example.com", "text": "hi"})
    );
    assert_eq!(
        round_trip(&from(None)),
        json!({"type": "message", "author": "user", "text": "hi"})
    );
}
