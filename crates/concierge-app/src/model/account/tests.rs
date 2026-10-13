use concierge_client::{AccountMachine, ClientError, Failure, FailureKind, PendingSignIn};
use concierge_core::MachineId;

use super::{
    check_code, check_email, check_server, code_sent_line, failure_message, machine_rows,
    new_account_line, signed_in_line,
};

const NOW: u64 = 1_800_000_000_000;
const MINUTE: i64 = 60_000;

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
fn the_signed_in_line_names_the_server_and_the_address() {
    let account = concierge_client::SignedInAccount {
        server: "https://sync.example.com".to_owned(),
        email: "ada@example.com".to_owned(),
        machines: Vec::new(),
        problem: None,
    };
    assert_eq!(
        signed_in_line(&account),
        "Signed in to `https://sync.example.com` as `ada@example.com`."
    );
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
