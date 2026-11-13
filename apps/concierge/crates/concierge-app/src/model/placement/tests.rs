use concierge_client::{
    AutomationInfo, AutomationSpec, ProjectInfo, ReachPlace, ReachWarning, TaskInfo, TaskStatus,
    TriggerSpec,
};
use concierge_core::{AccessLevel, AccountChoice, AccountId, ApprovalMode, Harness};

use super::groups::{TopLevel, by_account, count, top_level};
use super::{
    Accounts, KnownAccount, LAST_MACHINE, Leaving, MovedKind, host, leaving_line, move_line,
    next_account, offers_account, reach_line, short_name,
};
use crate::model::projects::{ProjectList, sidebar};
use crate::model::tasks::TaskList;

fn account_id(n: u8) -> AccountId {
    format!("0190f0e2-6c1e-7b1a-9f00-0000000007{n:02}")
        .parse()
        .unwrap()
}

fn known(n: u8, email: &str, server: &str) -> KnownAccount {
    KnownAccount {
        id: account_id(n),
        email: email.to_owned(),
        server: server.to_owned(),
        alias: None,
    }
}

fn home() -> AccountChoice {
    AccountChoice::Account(account_id(1))
}

fn work() -> AccountChoice {
    AccountChoice::Account(account_id(2))
}

fn two_accounts() -> Accounts {
    Accounts::new(
        vec![
            known(1, "ada@home.example", "https://sync.home.example"),
            known(2, "ada@work.example", "https://sync.work.example/"),
        ],
        Some(work()),
    )
}

#[test]
fn the_default_account_falls_back_to_this_machine_only_once_the_machine_left_it() {
    assert_eq!(two_accounts().default_choice(), work());

    let mut left = two_accounts();
    left.set_default(Some(AccountChoice::Account(account_id(9))));
    assert_eq!(left.default_choice(), AccountChoice::ThisMachineOnly);

    let mut unsaid = two_accounts();
    unsaid.set_default(None);
    assert_eq!(unsaid.default_choice(), home());
    assert_eq!(
        Accounts::default().default_choice(),
        AccountChoice::ThisMachineOnly
    );
}

#[test]
fn an_account_is_named_by_its_address_unless_another_shares_it() {
    let accounts = two_accounts();
    assert_eq!(accounts.name(home()), "ada@home.example");
    assert_eq!(
        accounts.name(AccountChoice::ThisMachineOnly),
        "This Machine only"
    );
    assert_eq!(accounts.detail(work()), "Syncs through sync.work.example");

    let same = Accounts::new(
        vec![
            known(1, "ada@example.com", "https://sync.home.example"),
            known(2, "ada@example.com", "http://sync.work.example"),
        ],
        None,
    );
    assert_eq!(same.name(home()), "sync.home.example");
    assert_eq!(same.name(work()), "sync.work.example");
    assert_eq!(host("https://a.example/"), "a.example");
}

#[test]
fn an_alias_names_the_account_and_its_detail_keeps_the_address() {
    let mut aliased = known(2, "ada@work.example", "https://sync.work.example/");
    aliased.alias = Some("Work".to_owned());
    let accounts = Accounts::new(
        vec![
            known(1, "ada@work.example", "https://sync.home.example"),
            aliased,
        ],
        None,
    );
    assert_eq!(accounts.name(work()), "Work");
    assert_eq!(
        accounts.detail(work()),
        "ada@work.example on sync.work.example"
    );
    // The other one shares the address, so its server names it.
    assert_eq!(accounts.name(home()), "sync.home.example");
}

#[test]
fn pickers_list_every_account_then_this_machine_only() {
    let accounts = two_accounts();
    assert_eq!(
        accounts.choices(),
        [home(), work(), AccountChoice::ThisMachineOnly]
    );
    assert_eq!(
        accounts.others(work()),
        [home(), AccountChoice::ThisMachineOnly]
    );
    assert_eq!(
        next_account(work(), &accounts.choices()),
        AccountChoice::ThisMachineOnly
    );
    assert_eq!(
        next_account(AccountChoice::ThisMachineOnly, &accounts.choices()),
        home()
    );
}

#[test]
fn the_composer_offers_an_account_only_before_the_first_message_and_with_two_accounts() {
    let accounts = two_accounts();
    assert!(offers_account(true, true, &accounts));
    assert!(!offers_account(false, true, &accounts));
    assert!(!offers_account(true, false, &accounts));
    assert!(!offers_account(true, true, &Accounts::default()));
    let one = Accounts::new(vec![known(1, "a@b.example", "https://s.example")], None);
    assert!(!offers_account(true, true, &one));
    assert!(one.offers_choice());
    assert!(!one.groups_sidebar());
    assert!(accounts.groups_sidebar());
}

fn warned(from: AccountChoice) -> ReachWarning {
    ReachWarning {
        from,
        place: ReachPlace::Scratch,
        server: "https://sync.work.example".to_owned(),
    }
}

#[test]
fn the_reach_warning_counts_the_files_and_names_where_they_come_from_and_go() {
    let accounts = two_accounts();
    assert_eq!(reach_line(&[None, None], &accounts), None);
    assert_eq!(
        reach_line(&[None, Some(warned(home()))], &accounts).as_deref(),
        Some("This message takes a file from ada@home.example to sync.work.example.")
    );
    assert_eq!(
        reach_line(&[Some(warned(home())), Some(warned(home()))], &accounts).as_deref(),
        Some("This message takes 2 files from ada@home.example to sync.work.example.")
    );
    assert_eq!(
        reach_line(&[Some(warned(AccountChoice::ThisMachineOnly))], &accounts).as_deref(),
        Some("This message takes a file kept on This Machine only to sync.work.example.")
    );
    assert_eq!(
        reach_line(
            &[
                Some(warned(home())),
                Some(warned(AccountChoice::ThisMachineOnly))
            ],
            &accounts
        )
        .as_deref(),
        Some("This message takes 2 files from other Accounts to sync.work.example.")
    );
}

#[test]
fn signing_out_says_what_leaves_and_whether_the_server_keeps_it() {
    let leaving = Leaving {
        projects: 1,
        tasks: 3,
        automations: 0,
        skills: 1,
    };
    assert_eq!(
        leaving_line(&leaving, false),
        "1 Project, 3 Tasks and 1 Skill leave this Machine. The Sync server keeps them, and \
         signing in again with the Recovery key brings them back. A Project's Tasks, Memory and \
         Automations go with it."
    );
    assert_eq!(
        leaving_line(&leaving, true),
        "1 Project, 3 Tasks and 1 Skill leave this Machine. A Project's Tasks, Memory and \
         Automations go with it."
    );
    assert_eq!(
        leaving_line(&Leaving::default(), true),
        "Nothing of this Account is on this Machine."
    );
    assert!(LAST_MACHINE.contains("can't be undone"));
}

#[test]
fn a_move_says_what_goes_with_it_and_which_server_removes_it() {
    assert_eq!(
        move_line(MovedKind::Project, Some("sync.home.example")),
        "Its Tasks, Instructions, Memory and Automations move with it. It is removed from \
         sync.home.example for good."
    );
    assert_eq!(
        move_line(MovedKind::Task, Some("sync.home.example")),
        "It is removed from sync.home.example for good."
    );
    assert_eq!(
        move_line(MovedKind::Automation, None),
        "Its Runs move with it."
    );
    assert_eq!(move_line(MovedKind::Skill, None), "");
}

fn project(n: u8, account: AccountChoice) -> ProjectInfo {
    ProjectInfo {
        id: format!("0190f0e2-6c1e-7b1a-9f00-0000000001{n:02}")
            .parse()
            .unwrap(),
        name: format!("Project {n}"),
        folders: Vec::new(),
        read_only: Vec::new(),
        conflicts: Vec::new(),
        places: Vec::new(),
        account,
        ensemblr_projects: Vec::new(),
    }
}

fn task(n: u8, project: Option<&ProjectInfo>, account: AccountChoice) -> TaskInfo {
    TaskInfo {
        id: format!("0190f0e2-6c1e-7b1a-9f00-0000000000{n:02}")
            .parse()
            .unwrap(),
        title: Some(format!("Task {n}")),
        archived: false,
        pinned: None,
        project: project.map(|project| project.id),
        folders: Vec::new(),
        read_only: Vec::new(),
        access: AccessLevel::FullAccess,
        grants: Vec::new(),
        approval_mode: ApprovalMode::Ask,
        model: None,
        thinking_level: None,
        harness: Harness::ClaudeCode,
        harness_missing: false,
        can_change_harness: false,
        status: TaskStatus::Idle,
        created: 0,
        last_activity: u64::from(n),
        place: i64::from(n),
        places: Vec::new(),
        account,
        can_change_account: false,
        ensemblr_projects: Vec::new(),
    }
}

fn automation(n: u8, account: AccountChoice) -> AutomationInfo {
    AutomationInfo {
        id: format!("0190f0e2-6c1e-7b1a-9f00-0000000003{n:02}")
            .parse()
            .unwrap(),
        slug: format!("automation-{n}"),
        spec: AutomationSpec {
            name: format!("Automation {n}"),
            prompt: "Sort the receipts".to_owned(),
            project: None,
            folders: Vec::new(),
            read_only: Vec::new(),
            access: AccessLevel::FolderAccess,
            grants: Vec::new(),
            approval_mode: ApprovalMode::Ask,
            trigger: TriggerSpec::TerminalCommand,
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
        account,
    }
}

#[test]
fn the_sidebar_groups_each_account_in_sign_in_order_and_this_machine_only_last() {
    let home_project = project(1, home());
    let mut tasks = TaskList::default();
    tasks.reset(vec![
        task(1, Some(&home_project), home()),
        task(2, None, work()),
        task(3, None, AccountChoice::ThisMachineOnly),
    ]);
    let mut projects = ProjectList::default();
    projects.reset(vec![home_project.clone()]);
    let automations = [automation(1, work())];
    let shown = sidebar(&tasks, &projects);

    let groups = by_account(&shown, &automations, &two_accounts(), &[]);

    let places: Vec<_> = groups.iter().map(|group| group.account).collect();
    assert_eq!(places, [home(), work(), AccountChoice::ThisMachineOnly]);
    let [home_group, work_group, this_machine] = groups.as_slice() else {
        panic!("three groups");
    };
    assert_eq!(home_group.projects.len(), 1);
    assert_eq!(home_group.projects[0].tasks.len(), 1);
    assert_eq!(home_group.standalone.len(), 0);
    assert_eq!(work_group.standalone[0].title.as_deref(), Some("Task 2"));
    assert_eq!(work_group.automations.len(), 1);
    assert_eq!(this_machine.standalone.len(), 1);
}

#[test]
fn an_empty_account_keeps_its_group_and_this_machine_only_shows_only_with_something() {
    let tasks = TaskList::default();
    let projects = ProjectList::default();
    let shown = sidebar(&tasks, &projects);

    let groups = by_account(&shown, [], &two_accounts(), &[]);

    assert_eq!(groups.len(), 2);
    assert!(groups.iter().all(super::groups::AccountGroup::is_empty));

    let naming = by_account(
        &shown,
        [],
        &two_accounts(),
        &[AccountChoice::ThisMachineOnly],
    );
    assert_eq!(
        naming.last().map(|group| group.account),
        Some(AccountChoice::ThisMachineOnly)
    );
}

#[test]
fn an_accounts_top_level_things_are_counted_without_what_its_projects_hold() {
    let home_project = project(1, home());
    let standalone = task(2, None, home());
    let mut tasks = TaskList::default();
    tasks.reset(vec![
        task(1, Some(&home_project), home()),
        standalone.clone(),
        task(3, None, work()),
    ]);
    let projects = [home_project.clone()];
    let automations = [automation(1, home()), automation(2, work())];

    let things = top_level(home(), &tasks, &projects, &automations, []);

    assert_eq!(
        things,
        [
            TopLevel::Project(home_project.id),
            TopLevel::Task(standalone.id),
            TopLevel::Automation(automations[0].id),
        ]
    );
    assert_eq!(
        count(&things),
        Leaving {
            projects: 1,
            tasks: 1,
            automations: 1,
            skills: 0,
        }
    );
}

#[test]
fn a_short_name_keeps_the_part_of_the_address_that_tells_accounts_apart() {
    assert_eq!(
        short_name("ada.lovelace@lovelace-labs.example"),
        "ada.lovelace@lovelace-labs"
    );
    assert_eq!(short_name("ada@home.example"), "ada@home");
    // An Alias, or anything that isn't an address, stays as it is.
    assert_eq!(short_name("Work"), "Work");
    assert_eq!(short_name("This Machine only"), "This Machine only");
}
