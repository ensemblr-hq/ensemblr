//! The wire shape of the Project and Output requests and responses.

use concierge_core::OutputChange;
use serde_json::{Value, json};

use super::{TASK, project, round_trip, task};
use crate::project::{
    InstructionsPreview, MemoryFile, OutputInfo, ProjectInfo, ProjectMemory, ProjectOutput,
    TaskDirectories,
};
use crate::request::Request;
use crate::response::Response;
use crate::skill::{ConciergeSkill, HarnessSkill, HarnessSkills, SkillsList};
use crate::task::EntryKind;

/// Verifies project and output responses survive the wire.
#[test]
fn project_and_output_responses_survive_the_wire() {
    let responses = [
        Response::Projects {
            projects: vec![ProjectInfo {
                id: project(),
                name: "Taxes".to_owned(),
                folders: vec!["/home/ada/Taxes".into()],
                read_only: Vec::new(),
                places: Vec::new(),
                conflicts: Vec::new(),
                account: concierge_core::AccountChoice::ThisMachineOnly,
                ensemblr_projects: vec![crate::EnsemblrProjectInfo {
                    origin: None,
                    id: "4f1c2b7e".to_owned(),
                    name: "Website".to_owned(),
                }],
            }],
        },
        Response::Instructions {
            path: "/home/ada/.local/share/concierge/projects/p/CLAUDE.md".into(),
        },
    ];
    for response in responses {
        round_trip(&response);
    }
    let outputs = round_trip(&Response::Outputs {
        outputs: vec![OutputInfo {
            path: "/home/ada/report.md".into(),
            change: OutputChange::Created,
            work_file: false,
            elsewhere: None,
        }],
    });
    assert_eq!(outputs["outputs"][0]["change"], json!("created"));
}

#[test]
fn a_projects_outputs_memory_and_instructions_survive_the_wire() {
    let outputs = round_trip(&Response::ProjectOutputs {
        outputs: vec![ProjectOutput {
            task: task(),
            path: "/home/ada/Taxes/summary.pdf".into(),
            change: OutputChange::Changed,
            modified: Some(1_760_000_000_000),
            elsewhere: None,
        }],
    });
    assert_eq!(outputs["outputs"][0]["change"], json!("changed"));
    assert_eq!(outputs["outputs"][0]["task"], json!(task().to_string()));
    assert_eq!(outputs["outputs"][0]["elsewhere"], Value::Null);
    let elsewhere = round_trip(&Response::ProjectOutputs {
        outputs: vec![ProjectOutput {
            task: task(),
            path: "/Users/bob/Taxes/summary.pdf".into(),
            change: OutputChange::Created,
            modified: None,
            elsewhere: Some("Studio".to_owned()),
        }],
    });
    assert_eq!(elsewhere["outputs"][0]["elsewhere"], json!("Studio"));
    let memory = round_trip(&Response::Memory {
        memory: ProjectMemory {
            directory: "/home/ada/.claude/projects/p/memory".into(),
            files: vec![MemoryFile {
                path: "/home/ada/.claude/projects/p/memory/MEMORY.md".into(),
                description: None,
                modified: None,
            }],
        },
    });
    assert_eq!(memory["memory"]["files"][0]["description"], Value::Null);
    round_trip(&Response::MemoryText {
        text: "- [Tone](tone.md)\n".to_owned(),
    });
    let skills = round_trip(&Response::Skills {
        skills: SkillsList {
            concierge: vec![ConciergeSkill {
                name: "weekly-report".to_owned(),
                description: "Writes the weekly report".to_owned(),
                enabled: true,
                account: concierge_core::AccountChoice::ThisMachineOnly,
            }],
            directory: "/data/skills".into(),
            harnesses: vec![HarnessSkills {
                harness: concierge_core::Harness::Pi,
                directories: vec!["/home/ada/.pi/agent/skills".into()],
                skills: vec![HarnessSkill {
                    name: "pdf".to_owned(),
                    description: None,
                    path: "/home/ada/.pi/agent/skills/pdf/SKILL.md".into(),
                }],
            }],
        },
    });
    assert_eq!(skills["skills"]["harnesses"][0]["harness"], json!("pi"));
    round_trip(&Response::SkillText {
        text: "---\nname: pdf\n---\n".to_owned(),
    });
    let without_description: HarnessSkill = serde_json::from_value(json!({
        "name": "pdf",
        "path": "/p/SKILL.md",
    }))
    .unwrap();
    assert_eq!(without_description.description, None);
    round_trip(&Response::InstructionsPreview {
        preview: InstructionsPreview {
            text: "Answer in German.".to_owned(),
            truncated: false,
        },
    });
}

#[test]
fn a_tasks_directories_survive_the_wire_and_a_missing_project_reads_as_none() {
    assert_eq!(
        round_trip(&Request::TaskDirectories { task: task() }),
        json!({"type": "task_directories", "task": TASK})
    );
    let in_project = Response::TaskDirectories {
        directories: TaskDirectories {
            scratch: "/data/scratch/t".into(),
            project: Some("/data/projects/p".into()),
        },
    };
    assert_eq!(
        round_trip(&in_project)["directories"]["project"],
        json!("/data/projects/p")
    );
    let alone: Response = serde_json::from_value(json!({
        "type": "task_directories",
        "directories": {"scratch": "/data/scratch/t"},
    }))
    .unwrap();
    assert_eq!(
        alone,
        Response::TaskDirectories {
            directories: TaskDirectories {
                scratch: "/data/scratch/t".into(),
                project: None,
            },
        }
    );
}

#[test]
fn an_output_from_a_daemon_that_doesnt_judge_work_files_is_an_output() {
    let info: OutputInfo =
        serde_json::from_value(json!({"path": "/home/ada/report.md", "change": "created"}))
            .unwrap();
    let kind: EntryKind = serde_json::from_value(
        json!({"type": "output", "path": "/home/ada/report.md", "change": "changed"}),
    )
    .unwrap();

    assert!(!info.work_file);
    assert!(
        matches!(
            kind,
            EntryKind::Output {
                work_file: false,
                ..
            }
        ),
        "{kind:?}"
    );
}

#[test]
fn a_project_from_a_daemon_from_before_links_has_no_ensemblr_project() {
    let json = json!({
        "id": project().to_string(),
        "name": "Taxes",
        "folders": []
    });

    let read: ProjectInfo = serde_json::from_value(json).unwrap();

    assert_eq!(read.ensemblr_projects, []);
}
