use concierge_client::{
    AccountEntry, AccountMachine, ClientError, Failure, FailureKind, PendingSignIn, SyncStatus,
};
use concierge_core::MachineId;

use super::{
    SyncLines, card_line, check_code, check_email, check_server, code_sent_line, failure_message,
    is_last_machine, machine_rows, machines_known, new_account_line, sync_lines,
};

const NOW: u64 = 1_800_000_000_000;
const MINUTE: i64 = 60_000;

fn account_id() -> concierge_core::AccountId {
    "0190f0e2-6c1e-7b1a-9f00-0000000000a1".parse().unwrap()
}

fn machine_id(n: u8) -> MachineId {
    format!("0190f0e2-6c1e-7b1a-9f00-00000000000{n}")
        .parse()
        .unwrap()
}

fn machine(n: u8, name: &str, this: bool, last_seen: i64) -> AccountMachine {
    AccountMachine {
        id: machine_id(n),
        name: name.to_owned(),
        this,
        signed_in: 0,
        last_seen,
    }
}

fn pending(new_account: bool) -> PendingSignIn {
    PendingSignIn {
        server: "https://sync.example.com".to_owned(),
        email: "ada@example.com".to_owned(),
        new_account,
        expires_at: 0,
    }
}

#[test]
fn a_server_address_is_trimmed_and_may_not_be_blank() {
    assert_eq!(
        check_server("  https://sync.example.com "),
        Ok("https://sync.example.com".to_owned())
    );
    assert_eq!(
        check_server("   "),
        Err("Enter the Sync server's address.".to_owned())
    );
}

#[test]
fn an_email_address_is_read_by_the_core_and_a_bad_one_says_why() {
    assert_eq!(
        check_email(" Ada@Example.com ").unwrap().as_str(),
        "ada@example.com"
    );
    assert_eq!(
        check_email("ada").unwrap_err(),
        "\"ada\" isn't an email address."
    );
    assert_eq!(
        check_email("").unwrap_err(),
        "An email address can't be blank."
    );
}

#[test]
fn a_code_drops_spaces_and_hyphens_and_must_be_six_digits() {
    assert_eq!(check_code("123 456").unwrap().as_str(), "123456");
    assert_eq!(check_code("123-456").unwrap().as_str(), "123456");
    assert_eq!(check_code("12345").unwrap_err(), "A code is six digits.");
    assert_eq!(check_code("12345a").unwrap_err(), "A code is six digits.");
}

#[test]
fn the_daemons_refusal_is_shown_in_its_own_words() {
    let refused = ClientError::Daemon(Failure::new(
        FailureKind::SyncServer,
        "sync.example.com doesn't accept sign-ups from example.org",
    ));
    assert_eq!(
        failure_message(&refused),
        "sync.example.com doesn't accept sign-ups from example.org"
    );
    assert_eq!(
        failure_message(&ClientError::Disconnected),
        "lost the connection to the Concierge daemon"
    );
}

#[test]
fn the_code_step_says_where_the_code_went_and_whether_it_makes_an_account() {
    assert_eq!(
        code_sent_line(&pending(false)),
        "We sent a code to `ada@example.com`. It works for ten minutes."
    );
    assert_eq!(new_account_line(&pending(false)), None);
    assert_eq!(
        new_account_line(&pending(true)).as_deref(),
        Some("Signing in makes a new Account on `https://sync.example.com`.")
    );
}

#[test]
fn the_card_line_names_the_server_and_how_syncing_goes() {
    let mut account = AccountEntry {
        account: account_id(),
        server: "https://sync.example.com".to_owned(),
        email: "ada@example.com".to_owned(),
        alias: None,
        machines: Vec::new(),
        problem: None,
        sync: None,
        signed_out_elsewhere: false,
    };
    assert_eq!(card_line(&account, NOW), "sync.example.com");
    account.sync = Some(SyncStatus {
        last_synced: Some(i64::try_from(NOW).unwrap() - 5 * MINUTE),
        problem: None,
        unsent: 2,
    });
    assert_eq!(
        card_line(&account, NOW),
        "sync.example.com · Last synced 5 min ago · 2 changes not sent yet"
    );
}

#[test]
fn an_account_signed_out_elsewhere_says_so_on_its_card() {
    let mut account = synced(Some(SyncStatus {
        last_synced: Some(1),
        problem: None,
        unsent: 4,
    }));
    account.signed_out_elsewhere = true;
    assert_eq!(
        card_line(&account, NOW),
        "sync.example.com · Signed out elsewhere"
    );
}

#[test]
fn only_this_machine_listed_is_the_accounts_last() {
    let mut account = synced(None);
    account.machines = vec![machine(1, "laptop", true, 0)];
    assert!(is_last_machine(&account));
    account.machines.push(machine(2, "desktop", false, 0));
    assert!(!is_last_machine(&account));
}

#[test]
fn this_machine_is_tagged_and_the_others_say_when_they_were_last_seen() {
    let rows = machine_rows(
        &[
            machine(1, "laptop", true, 0),
            machine(
                2,
                "desktop",
                false,
                i64::try_from(NOW).unwrap() - 5 * MINUTE,
            ),
            machine(3, "mac mini", false, 0),
        ],
        NOW,
    );

    assert_eq!(rows[0].name, "laptop");
    assert!(rows[0].this);
    assert_eq!(rows[0].seen, None);
    assert_eq!(rows[1].id, machine_id(2));
    assert!(!rows[1].this);
    assert_eq!(rows[1].seen.as_deref(), Some("Last seen 5 min ago"));
    assert_eq!(rows[2].seen.as_deref(), Some("Not seen yet"));
}

fn synced(sync: Option<SyncStatus>) -> AccountEntry {
    AccountEntry {
        account: account_id(),
        server: "https://sync.example.com".to_owned(),
        email: "ada@example.com".to_owned(),
        alias: None,
        machines: Vec::new(),
        problem: None,
        sync,
        signed_out_elsewhere: false,
    }
}

#[test]
fn sync_lines_say_when_it_last_worked_how_much_waits_and_what_is_stuck() {
    let lines = sync_lines(
        &synced(Some(SyncStatus {
            last_synced: Some(i64::try_from(NOW).unwrap() - 5 * MINUTE),
            problem: Some("The server is out of space.".to_owned()),
            unsent: 3,
        })),
        NOW,
    );

    assert_eq!(lines.synced.as_deref(), Some("Last synced 5 min ago"));
    assert_eq!(lines.unsent.as_deref(), Some("3 changes not sent yet"));
    assert_eq!(
        lines.problem.as_deref(),
        Some("The server is out of space.")
    );
}

#[test]
fn sync_lines_hide_what_is_absent_and_say_one_change_in_the_singular() {
    let one = sync_lines(
        &synced(Some(SyncStatus {
            last_synced: None,
            problem: None,
            unsent: 1,
        })),
        NOW,
    );
    let settled = sync_lines(
        &synced(Some(SyncStatus {
            last_synced: Some(0),
            problem: None,
            unsent: 0,
        })),
        NOW,
    );

    assert_eq!(one.unsent.as_deref(), Some("1 change not sent yet"));
    assert_eq!(one.synced, None);
    assert_eq!(settled, SyncLines::default());
    assert_eq!(sync_lines(&synced(None), NOW), SyncLines::default());
}

#[test]
fn syncing_does_not_repeat_the_outage_the_account_already_names() {
    let status = |problem: &str| SyncStatus {
        last_synced: None,
        problem: Some(problem.to_owned()),
        unsent: 0,
    };
    let mut account = synced(Some(status("The server can't be reached.")));
    account.problem = Some("The server can't be reached.".to_owned());

    assert_eq!(sync_lines(&account, NOW).problem, None);

    // Another problem still shows.
    account.problem = Some("Your session ended.".to_owned());
    assert_eq!(
        sync_lines(&account, NOW).problem.as_deref(),
        Some("The server can't be reached.")
    );
}

#[test]
fn a_machine_list_not_read_yet_may_be_the_last() {
    let account = synced(None);
    assert!(
        is_last_machine(&account),
        "warn rather than delete unwarned"
    );
    assert!(!machines_known(&account));
}
