//! Where things live: in one of this Machine's Accounts, or on This
//! Machine only, and moving them between the two (ADR 0097).
//!
//! On the wire an [`AccountChoice`] is the word `this-machine` or the
//! Account's id, a hyphenated UUID.

use concierge_core::{AccountChoice, AccountId, AutomationId, ProjectId, TaskId};
use serde::{Deserialize, Serialize};

use crate::wire;

/// The word that names This Machine only on the wire.
pub const THIS_MACHINE: &str = "this-machine";

/// `choice` as the wire writes it: `this-machine` or the Account's id.
#[must_use]
pub fn account_choice_word(choice: AccountChoice) -> String {
    match choice {
        AccountChoice::ThisMachineOnly => THIS_MACHINE.to_owned(),
        AccountChoice::Account(account) => account.to_string(),
    }
}

/// Reads [`account_choice_word`]'s word back, or `None` for text that is
/// neither.
#[must_use]
pub fn parse_account_choice(word: &str) -> Option<AccountChoice> {
    if word == THIS_MACHINE {
        return Some(AccountChoice::ThisMachineOnly);
    }
    word.parse::<AccountId>().ok().map(AccountChoice::Account)
}

/// A thing that can move to another Account (ADR 0097): a Project with
/// everything in it, a Task or Automation outside a Project, or a Skill.
/// On the wire, `{"kind": "project", "id": "…"}`; a Skill's id is its name.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum AccountThing {
    /// A Task outside a Project.
    Task {
        /// The Task.
        #[serde(with = "wire::id")]
        id: TaskId,
    },
    /// A Project, with its Tasks, Automations, Runs and files.
    Project {
        /// The Project.
        #[serde(with = "wire::id")]
        id: ProjectId,
    },
    /// An Automation outside a Project, with its Runs.
    Automation {
        /// The Automation.
        #[serde(with = "wire::id")]
        id: AutomationId,
    },
    /// A Concierge Skill. Two Accounts can each have a Skill of one name,
    /// so it names the Account it lives in as well.
    Skill {
        /// Its name.
        id: String,
        /// The Account the Skill lives in, or This Machine only.
        #[serde(with = "wire::account_choice")]
        from: AccountChoice,
    },
}

/// What [`Request::MoveToAccount`](crate::Request::MoveToAccount) moves,
/// and where.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AccountMove {
    /// What moves.
    pub thing: AccountThing,
    /// Where it goes.
    #[serde(with = "wire::account_choice")]
    pub account: AccountChoice,
}

/// Where a file taken into a message lies, when it belongs to a thing of
/// another Account.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ReachPlace {
    /// A Task's Scratch.
    Scratch,
    /// A Project's directory, outside its Memory.
    ProjectFiles,
    /// A Project's Memory.
    Memory,
    /// A Folder of a Task, Project or Automation.
    Folder,
}

/// Why the Composer warns about a Mention or Attachment: the file belongs
/// to a thing of another Account, and the message is about to take it to
/// `server`. The warning doesn't stop the message.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReachWarning {
    /// Where the thing the file belongs to lives.
    #[serde(with = "wire::account_choice")]
    pub from: AccountChoice,
    /// What kind of place the file is in.
    pub place: ReachPlace,
    /// The address of the Sync server the Task's Account syncs to, where
    /// the file is about to go.
    pub server: String,
}

#[cfg(test)]
mod tests {
    use concierge_core::{AccountChoice, AccountId, ProjectId};
    use serde_json::json;

    use super::{
        AccountMove, AccountThing, ReachPlace, ReachWarning, account_choice_word,
        parse_account_choice,
    };
    use crate::{NewTask, Request, Response};

    const TASK: &str = "0190f0e2-6c1e-7b1a-9f00-000000000001";
    const ACCOUNT: &str = "0190f0e2-6c1e-7b1a-9f00-000000000007";

    fn round_trip(request: &Request) -> serde_json::Value {
        let value = serde_json::to_value(request).unwrap();
        let back: Request = serde_json::from_value(value.clone()).unwrap();
        assert_eq!(&back, request);
        value
    }

    #[test]
    fn an_account_choice_is_this_machine_or_the_accounts_id() {
        let account: AccountId = "0190f0e2-6c1e-7b1a-9f00-000000000007".parse().unwrap();
        for choice in [
            AccountChoice::ThisMachineOnly,
            AccountChoice::Account(account),
        ] {
            assert_eq!(
                parse_account_choice(&account_choice_word(choice)),
                Some(choice)
            );
        }
        assert_eq!(
            account_choice_word(AccountChoice::ThisMachineOnly),
            "this-machine"
        );
        assert_eq!(
            account_choice_word(AccountChoice::Account(account)),
            account.to_string()
        );
        assert_eq!(parse_account_choice("work"), None);
    }

    #[test]
    fn a_thing_names_its_kind_and_id() {
        let project: ProjectId = "0190f0e2-6c1e-7b1a-9f00-000000000003".parse().unwrap();
        let thing = AccountThing::Project { id: project };
        let value = serde_json::to_value(&thing).unwrap();
        assert_eq!(value, json!({"kind": "project", "id": project.to_string()}));
        assert_eq!(
            serde_json::from_value::<AccountThing>(value).unwrap(),
            thing
        );
        let skill = AccountThing::Skill {
            id: "taxes".to_owned(),
            from: AccountChoice::ThisMachineOnly,
        };
        let value = serde_json::to_value(&skill).unwrap();
        assert_eq!(
            value,
            json!({"kind": "skill", "id": "taxes", "from": "this-machine"})
        );
        assert_eq!(
            serde_json::from_value::<AccountThing>(value).unwrap(),
            skill
        );
    }

    #[test]
    fn two_skills_of_one_name_in_two_accounts_are_two_things() {
        let named = |account: &str| AccountThing::Skill {
            id: "taxes".to_owned(),
            from: AccountChoice::Account(account.parse().unwrap()),
        };
        let (home, work) = (
            named(ACCOUNT),
            named("0190f0e2-6c1e-7b1a-9f00-000000000008"),
        );
        assert_ne!(home, work);
        for thing in [&home, &work] {
            let value = serde_json::to_value(thing).unwrap();
            assert_eq!(
                &serde_json::from_value::<AccountThing>(value).unwrap(),
                thing
            );
        }
    }

    #[test]
    fn a_warning_names_where_the_file_comes_from_and_goes() {
        let warning = ReachWarning {
            from: AccountChoice::ThisMachineOnly,
            place: ReachPlace::ProjectFiles,
            server: "https://sync.example.com".to_owned(),
        };
        let value = serde_json::to_value(&warning).unwrap();
        assert_eq!(
            value,
            json!({
                "from": "this-machine",
                "place": "project_files",
                "server": "https://sync.example.com",
            })
        );
        assert_eq!(
            serde_json::from_value::<ReachWarning>(value).unwrap(),
            warning
        );
    }

    #[test]
    fn the_requests_about_accounts_survive_the_wire() {
        let account = AccountChoice::Account(ACCOUNT.parse().unwrap());
        assert_eq!(
            round_trip(&Request::SetAccount {
                task: TASK.parse().unwrap(),
                account,
            }),
            json!({"type": "set_account", "task": TASK, "account": ACCOUNT})
        );
        assert_eq!(
            round_trip(&Request::MoveToAccount(AccountMove {
                thing: AccountThing::Task {
                    id: TASK.parse().unwrap(),
                },
                account: AccountChoice::ThisMachineOnly,
            })),
            json!({
                "type": "move_to_account",
                "thing": {"kind": "task", "id": TASK},
                "account": "this-machine",
            })
        );
        assert_eq!(
            round_trip(&Request::AccountReach {
                task: TASK.parse().unwrap(),
                paths: vec!["/home/ada/notes.md".into()],
            }),
            json!({"type": "account_reach", "task": TASK, "paths": ["/home/ada/notes.md"]})
        );
        let created = round_trip(&Request::CreateTask(NewTask {
            account: Some(account),
            ..NewTask::default()
        }));
        assert_eq!(created["account"], json!(ACCOUNT));
        let project = round_trip(&Request::CreateProject {
            name: "Taxes".to_owned(),
            folders: Vec::new(),
            read_only: Vec::new(),
            account: Some(AccountChoice::ThisMachineOnly),
        });
        assert_eq!(project["account"], json!("this-machine"));
    }

    #[test]
    fn a_request_from_before_accounts_takes_the_default_account() {
        let request: Request =
            serde_json::from_value(json!({"type": "create_project", "name": "Taxes"})).unwrap();
        assert!(matches!(
            request,
            Request::CreateProject { account: None, .. }
        ));
        let refused = serde_json::from_value::<Request>(
            json!({"type": "set_account", "task": TASK, "account": "work"}),
        );
        assert!(refused.is_err());
    }

    #[test]
    fn the_answer_about_reach_keeps_the_order_of_the_paths() {
        let answer = Response::AccountReach {
            warnings: vec![
                None,
                Some(ReachWarning {
                    from: AccountChoice::Account(ACCOUNT.parse().unwrap()),
                    place: ReachPlace::Scratch,
                    server: "https://sync.example.com".to_owned(),
                }),
            ],
        };
        let value = serde_json::to_value(&answer).unwrap();
        assert_eq!(value["type"], json!("account_reach"));
        assert_eq!(value["warnings"][0], json!(null));
        assert_eq!(serde_json::from_value::<Response>(value).unwrap(), answer);
    }
}
