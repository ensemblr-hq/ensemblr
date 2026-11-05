//! The trigger engine: each kind of Trigger starting Runs through a real
//! daemon, with a clock, a login and power events the tests control, and
//! the fake `claude` from phase 2.
#![expect(
    clippy::unwrap_used,
    reason = "the helpers outside #[test] functions fail the test on a broken fixture"
)]

#[allow(
    dead_code,
    reason = "each test binary uses a different part of the support module"
)]
mod support;

use std::fs;
use std::net::SocketAddr;
use std::time::Duration;

use chrono::{DateTime, TimeDelta};
use concierge_client::{
    AutomationInfo, AutomationSpec, Client, RunCause, RunInfo, RunOutcome, TriggerSpec,
};
use concierge_core::{AccessLevel, ApprovalMode, AutomationId};
use support::{Fake, HANDSHAKE, Harness, PATIENCE, REPLY, START};
use tokio::io::{AsyncReadExt as _, AsyncWriteExt as _};
use tokio::net::TcpStream;
use tokio::time::{sleep, timeout};

/// Reads the message and asks to write a file, then waits for an answer
/// that never comes: the Run stays awaiting approval.
const WAITS_FOR_APPROVAL: &str = r#"<
> {"type":"system","subtype":"init","session_id":"{{session_id}}"}
> {"type":"control_request","request_id":"perm-1","request":{"subtype":"can_use_tool","tool_name":"Write","display_name":"Write","input":{"file_path":"/home/user/note.txt","content":"hi"},"description":"note.txt","tool_use_id":"call-1"}}
<
"#;

/// Long enough for the engine to have ticked many times.
const SETTLE: Duration = Duration::from_millis(400);

/// Longer than a watched Folder's quiet spell.
const QUIET: Duration = Duration::from_millis(2600);

fn spec(name: &str, trigger: TriggerSpec) -> AutomationSpec {
    AutomationSpec {
        name: name.to_owned(),
        prompt: "Sort the new receipts".to_owned(),
        project: None,
        folders: Vec::new(),
        read_only: Vec::new(),
        access: AccessLevel::FullAccess,
        grants: Vec::new(),
        approval_mode: ApprovalMode::Auto,
        trigger,
        machines: None,
    }
}

fn every_minute() -> TriggerSpec {
    TriggerSpec::Schedule {
        cron: "* * * * *".to_owned(),
    }
}

fn replying() -> Harness {
    Harness::start(&format!("{HANDSHAKE}{REPLY}"))
}

async fn runs(client: &Client, automation: AutomationId) -> Vec<RunInfo> {
    client.automation_runs(automation, 20).await.unwrap()
}

/// Waits until `automation` has `count` Runs, then a while longer to be
/// sure no more come, and answers them.
async fn exactly(client: &Client, automation: AutomationId, count: usize) -> Vec<RunInfo> {
    timeout(PATIENCE, async {
        while runs(client, automation).await.len() < count {
            sleep(Duration::from_millis(20)).await;
        }
    })
    .await
    .unwrap_or_else(|_| panic!("{count} Runs in time"));
    sleep(SETTLE).await;
    let found = runs(client, automation).await;
    assert_eq!(found.len(), count, "{found:?}");
    found
}

/// Waits until `run` has an outcome.
async fn ended(client: &Client, automation: AutomationId, run: &RunInfo) -> RunOutcome {
    timeout(PATIENCE, async {
        loop {
            if let Some(outcome) = runs(client, automation)
                .await
                .iter()
                .find(|listed| listed.id == run.id)
                .and_then(|listed| listed.outcome)
            {
                return outcome;
            }
            sleep(Duration::from_millis(20)).await;
        }
    })
    .await
    .unwrap_or_else(|_| panic!("the Run to end in time"))
}

async fn listed(client: &Client, automation: AutomationId) -> AutomationInfo {
    client
        .list_automations()
        .await
        .unwrap()
        .into_iter()
        .find(|info| info.id == automation)
        .unwrap()
}

/// `info` as the engine lists it once it has armed it. A watched Folder's
/// watch is set up a moment after its Automation is saved, so the answer to
/// the save can still say it is being set up.
async fn armed(client: &Client, info: AutomationInfo) -> AutomationInfo {
    if info.armed {
        return info;
    }
    timeout(PATIENCE, async {
        loop {
            let now = listed(client, info.id).await;
            if now.armed {
                return now;
            }
            sleep(Duration::from_millis(20)).await;
        }
    })
    .await
    .unwrap_or_else(|_| panic!("the engine never armed {info:?}"))
}

/// The status a raw `request` to the webhook server gets.
async fn call(address: SocketAddr, request: &str) -> u16 {
    let mut stream = TcpStream::connect(address).await.unwrap();
    stream.write_all(request.as_bytes()).await.unwrap();
    let mut response = String::new();
    timeout(PATIENCE, stream.read_to_string(&mut response))
        .await
        .unwrap()
        .unwrap();
    let status = response.split(' ').nth(1).unwrap_or_default();
    status.parse().unwrap_or_else(|_| panic!("{response:?}"))
}

/// A webhook call to `automation` with `headers` and `body`.
fn post(address: SocketAddr, automation: AutomationId, headers: &[&str], body: &str) -> String {
    let mut request = format!(
        "POST /hooks/{automation} HTTP/1.1\r\nHost: 127.0.0.1:{}\r\nContent-Length: {}\r\n",
        address.port(),
        body.len()
    );
    for header in headers {
        request.push_str(header);
        request.push_str("\r\n");
    }
    request.push_str("\r\n");
    request.push_str(body);
    request
}

fn bearer(info: &AutomationInfo) -> String {
    format!(
        "Authorization: Bearer {}",
        info.webhook.as_ref().unwrap().secret
    )
}

#[tokio::test(flavor = "multi_thread")]
async fn a_schedule_starts_a_run_when_it_is_due() {
    let harness = replying();
    let client = harness.client().await;
    let automation = client
        .create_automation(spec("Receipts", every_minute()))
        .await
        .unwrap();

    sleep(SETTLE).await;
    assert_eq!(runs(&client, automation.id).await, []);
    harness.clock.advance(TimeDelta::seconds(31));

    let started = exactly(&client, automation.id, 1).await;
    assert_eq!(started[0].cause, RunCause::Schedule);
}

#[tokio::test(flavor = "multi_thread")]
async fn matches_missed_while_the_daemon_was_stopped_start_one_run() {
    let mut harness = replying();
    let client = harness.client().await;
    let automation = client
        .create_automation(spec("Receipts", every_minute()))
        .await
        .unwrap();
    drop(client);

    harness.stop().await;
    harness.clock.advance(TimeDelta::minutes(10));
    harness.restart();
    let client = harness.client().await;

    exactly(&client, automation.id, 1).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_restart_with_nothing_due_starts_nothing() {
    let mut harness = replying();
    let client = harness.client().await;
    let automation = client
        .create_automation(spec("Receipts", every_minute()))
        .await
        .unwrap();
    drop(client);

    harness.stop().await;
    harness.restart();
    let client = harness.client().await;
    sleep(SETTLE).await;

    assert_eq!(runs(&client, automation.id).await, []);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_wake_and_a_tick_together_start_one_run() {
    let harness = replying();
    let client = harness.client().await;
    let automation = client
        .create_automation(spec("Receipts", every_minute()))
        .await
        .unwrap();

    harness.clock.advance(TimeDelta::hours(8));
    harness.wake();

    exactly(&client, automation.id, 1).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_schedule_that_fired_does_not_fire_again_after_a_restart_in_the_same_minute() {
    let mut harness = replying();
    let client = harness.client().await;
    let automation = client
        .create_automation(spec("Receipts", every_minute()))
        .await
        .unwrap();
    harness.clock.advance(TimeDelta::seconds(31));
    let first = exactly(&client, automation.id, 1).await;
    ended(&client, automation.id, &first[0]).await;
    drop(client);

    harness.stop().await;
    harness.restart();
    let client = harness.client().await;
    sleep(SETTLE).await;

    // Still 08:01:01: the match at 08:01:00 fired already.
    exactly(&client, automation.id, 1).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_schedule_that_fired_then_a_wake_and_a_tick_leave_it_at_one_run() {
    let harness = replying();
    let client = harness.client().await;
    let automation = client
        .create_automation(spec("Receipts", every_minute()))
        .await
        .unwrap();
    harness.clock.advance(TimeDelta::seconds(31));
    let first = exactly(&client, automation.id, 1).await;
    ended(&client, automation.id, &first[0]).await;

    harness.wake();
    sleep(SETTLE).await;
    harness.wake();
    sleep(SETTLE).await;

    exactly(&client, automation.id, 1).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_clock_far_behind_fires_nothing_and_moves_no_checkpoint() {
    let harness = replying();
    let client = harness.client().await;
    let automation = client
        .create_automation(spec("Receipts", every_minute()))
        .await
        .unwrap();
    // Let the engine see the clock before it goes wrong.
    sleep(SETTLE).await;

    // A reset RTC: ten days behind, then right again at 08:00:40, before
    // the 08:01 match. Had the checkpoint followed the bad clock, the
    // schedule would now count the matches since then and fire.
    harness.clock.advance(TimeDelta::days(-10));
    sleep(SETTLE).await;
    assert_eq!(runs(&client, automation.id).await, []);
    harness
        .clock
        .advance(TimeDelta::days(10) + TimeDelta::seconds(10));
    sleep(SETTLE).await;
    assert_eq!(runs(&client, automation.id).await, []);
    harness.clock.advance(TimeDelta::seconds(30));

    exactly(&client, automation.id, 1).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_save_lets_schedules_follow_a_clock_left_behind_by_a_jump_forward() {
    let harness = replying();
    let client = harness.client().await;
    let receipts = spec("Receipts", every_minute());
    let automation = client.create_automation(receipts.clone()).await.unwrap();
    sleep(SETTLE).await;

    // A one-off jump ten days ahead fires once and leaves the latest time
    // seen there; the clock coming back then looks unsynced.
    harness.clock.advance(TimeDelta::days(10));
    exactly(&client, automation.id, 1).await;
    harness.clock.advance(TimeDelta::days(-10));
    sleep(SETTLE).await;
    harness.clock.advance(TimeDelta::seconds(61));
    sleep(SETTLE).await;
    assert_eq!(runs(&client, automation.id).await.len(), 1);
    assert!(listed(&client, automation.id).await.problem.is_some());

    client
        .update_automation(automation.id, receipts)
        .await
        .unwrap();
    assert_eq!(listed(&client, automation.id).await.problem, None);
    // A schedule counts from its save (ADR 0021), here 08:01:31, whatever
    // checkpoint the jump left ten days ahead: 08:02 is the first match
    // after the save and fires, then 08:03.
    harness.clock.advance(TimeDelta::seconds(61));
    let second = exactly(&client, automation.id, 2).await;
    ended(&client, automation.id, &second[0]).await;
    harness.clock.advance(TimeDelta::seconds(60));

    exactly(&client, automation.id, 3).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_clock_that_goes_back_fires_nothing_until_the_schedule_comes_round_again() {
    let harness = replying();
    let client = harness.client().await;
    let automation = client
        .create_automation(spec("Receipts", every_minute()))
        .await
        .unwrap();

    // 07:00:30, an hour before the schedule's checkpoint.
    harness.clock.advance(TimeDelta::hours(-1));
    sleep(SETTLE).await;
    harness.clock.advance(TimeDelta::seconds(20));
    sleep(SETTLE).await;
    assert_eq!(runs(&client, automation.id).await, []);
    // 07:01:10: past the next minute after the clock went back.
    harness.clock.advance(TimeDelta::seconds(20));

    exactly(&client, automation.id, 1).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn editing_a_schedule_counts_it_from_the_edit() {
    // Without the regular tick, nothing looks at the moved clock until the
    // schedule's own timer, half a real minute away.
    let harness = Harness::with(&Fake {
        scenario: &format!("{HANDSHAKE}{REPLY}"),
        tick: Some(Duration::from_secs(3600)),
        ..Fake::default()
    });
    let client = harness.client().await;
    let made = client
        .create_automation(spec("Receipts", every_minute()))
        .await
        .unwrap();

    harness.clock.advance(TimeDelta::minutes(10));
    let edited = client
        .update_automation(
            made.id,
            AutomationSpec {
                prompt: "Sort and total the receipts".to_owned(),
                ..made.spec.clone()
            },
        )
        .await
        .unwrap();
    sleep(SETTLE).await;

    assert_eq!(runs(&client, made.id).await, []);
    // 08:10:30 is the edit; the next minute after it is 08:11.
    let next = DateTime::parse_from_rfc3339("2026-01-05T08:11:00Z").unwrap();
    assert_eq!(
        edited.next_run,
        Some(u64::try_from(next.timestamp_millis()).unwrap())
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn a_schedule_turned_off_starts_nothing_and_turning_it_on_catches_nothing_up() {
    let harness = replying();
    let client = harness.client().await;
    let made = client
        .create_automation(spec("Receipts", every_minute()))
        .await
        .unwrap();

    let off = client.set_automation_enabled(made.id, false).await.unwrap();
    harness.clock.advance(TimeDelta::minutes(10));
    sleep(SETTLE).await;
    assert_eq!(runs(&client, made.id).await, []);
    let on = client.set_automation_enabled(made.id, true).await.unwrap();
    sleep(SETTLE).await;

    assert_eq!(off.next_run, None);
    assert_eq!(runs(&client, made.id).await, []);
    // Turned on ten minutes after the start; the next minute after that.
    let start = DateTime::parse_from_rfc3339(START).unwrap();
    let next = u64::try_from(start.timestamp_millis()).unwrap() + 630_000;
    assert!(on.armed, "{on:?}");
    assert_eq!(on.next_run, Some(next));
    harness.clock.advance(TimeDelta::seconds(31));
    let started = exactly(&client, made.id, 1).await;
    assert_eq!(started[0].cause, RunCause::Schedule);
}

#[tokio::test(flavor = "multi_thread")]
async fn quick_writes_to_a_watched_folder_start_one_run() {
    let harness = replying();
    let client = harness.client().await;
    let inbox = harness.folder("Inbox");
    let automation = client
        .create_automation(spec(
            "Inbox",
            TriggerSpec::WatchedFolder {
                path: inbox.clone(),
            },
        ))
        .await
        .unwrap();

    for receipt in 0..5 {
        fs::write(inbox.join(format!("receipt-{receipt}.pdf")), "%PDF").unwrap();
        sleep(Duration::from_millis(100)).await;
    }
    sleep(QUIET).await;

    let started = exactly(&client, automation.id, 1).await;
    assert_eq!(started[0].cause, RunCause::WatchedFolder);
}

#[tokio::test(flavor = "multi_thread")]
async fn changes_to_a_watched_folder_while_its_run_works_start_nothing() {
    let harness = Harness::start(&format!("{HANDSHAKE}{WAITS_FOR_APPROVAL}"));
    let client = harness.client().await;
    let inbox = harness.folder("Inbox");
    let mut asking = spec(
        "Inbox",
        TriggerSpec::WatchedFolder {
            path: inbox.clone(),
        },
    );
    asking.approval_mode = ApprovalMode::Ask;
    let automation = client.create_automation(asking).await.unwrap();
    fs::write(inbox.join("first.pdf"), "%PDF").unwrap();
    exactly(&client, automation.id, 1).await;
    support::eventually(|| !harness.notices.notices().is_empty()).await;

    fs::write(inbox.join("second.pdf"), "%PDF").unwrap();
    sleep(QUIET).await;

    exactly(&client, automation.id, 1).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn claude_codes_own_writes_under_a_watched_home_start_nothing() {
    let harness = replying();
    let client = harness.client().await;
    let home = harness.home();
    let automation = client
        .create_automation(spec(
            "Home",
            TriggerSpec::WatchedFolder { path: home.clone() },
        ))
        .await
        .unwrap();

    fs::create_dir_all(home.join(".claude/projects/-home")).unwrap();
    fs::write(home.join(".claude/projects/-home/session.jsonl"), "{}").unwrap();
    fs::write(home.join(".claude.json"), "{}").unwrap();
    fs::write(home.join(".claude.json.backup.1"), "{}").unwrap();
    sleep(QUIET).await;
    assert_eq!(runs(&client, automation.id).await, []);

    fs::write(home.join("receipt.pdf"), "%PDF").unwrap();
    sleep(QUIET).await;

    let started = exactly(&client, automation.id, 1).await;
    assert_eq!(started[0].cause, RunCause::WatchedFolder);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_run_started_by_hand_owns_the_changes_in_its_watched_folder() {
    let harness = replying();
    let client = harness.client().await;
    let inbox = harness.folder("Inbox");
    let automation = client
        .create_automation(spec(
            "Inbox",
            TriggerSpec::WatchedFolder {
                path: inbox.clone(),
            },
        ))
        .await
        .unwrap();

    let by_hand = client
        .run_automation_now(automation.id)
        .await
        .unwrap()
        .started()
        .unwrap();
    // The Run writes its results into the Folder it watches.
    fs::write(inbox.join("summary.md"), "# Receipts").unwrap();
    sleep(QUIET).await;

    let found = exactly(&client, automation.id, 1).await;
    assert_eq!(found[0].id, by_hand.id);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_call_past_the_connection_cap_is_refused_at_once() {
    let harness = Harness::with(&Fake {
        scenario: &format!("{HANDSHAKE}{REPLY}"),
        webhook: true,
        ..Fake::default()
    });
    let client = harness.client().await;
    let info = client
        .create_automation(spec("Hook", TriggerSpec::LocalWebhook))
        .await
        .unwrap();
    let address = harness.webhook_address();
    // As many calls as are served at once, none finishing its request.
    let mut idle = Vec::new();
    for _ in 0..32 {
        idle.push(TcpStream::connect(address).await.unwrap());
    }
    sleep(SETTLE).await;

    let refused = call(address, &post(address, info.id, &[&bearer(&info)], "")).await;

    assert_eq!(refused, 503);
    drop(idle);
    sleep(SETTLE).await;
    let served = call(address, &post(address, info.id, &[&bearer(&info)], "")).await;
    assert_eq!(served, 202);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_webhook_call_with_the_secret_starts_a_run_and_one_while_it_works_is_refused() {
    let harness = Harness::with(&Fake {
        scenario: &format!("{HANDSHAKE}{WAITS_FOR_APPROVAL}"),
        webhook: true,
        ..Fake::default()
    });
    let client = harness.client().await;
    let mut asking = spec("Hook", TriggerSpec::LocalWebhook);
    asking.approval_mode = ApprovalMode::Ask;
    let info = client.create_automation(asking).await.unwrap();
    let address = harness.webhook_address();
    let secret = bearer(&info);

    let first = call(address, &post(address, info.id, &[&secret], "{\"x\":1}")).await;
    support::eventually(|| !harness.notices.notices().is_empty()).await;
    let second = call(address, &post(address, info.id, &[&secret], "")).await;

    assert_eq!(first, 202);
    assert_eq!(second, 429);
    let started = exactly(&client, info.id, 1).await;
    assert_eq!(started[0].cause, RunCause::LocalWebhook);
    assert_eq!(
        listed(&client, info.id).await.webhook.unwrap().url,
        format!("http://127.0.0.1:{}/hooks/{}", address.port(), info.id)
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn a_webhook_call_without_the_secret_or_from_a_browser_is_refused() {
    let harness = Harness::with(&Fake {
        scenario: &format!("{HANDSHAKE}{REPLY}"),
        webhook: true,
        ..Fake::default()
    });
    let client = harness.client().await;
    let info = client
        .create_automation(spec("Hook", TriggerSpec::LocalWebhook))
        .await
        .unwrap();
    let other = client
        .create_automation(spec("Typed", TriggerSpec::TerminalCommand))
        .await
        .unwrap();
    let address = harness.webhook_address();
    let secret = bearer(&info);
    let id = info.id;
    let wrong =
        "Authorization: Bearer 0000000000000000000000000000000000000000000000000000000000000000";
    let get = format!(
        "GET /hooks/{id} HTTP/1.1\r\nHost: 127.0.0.1:{}\r\n{secret}\r\n\r\n",
        address.port()
    );
    let elsewhere = format!(
        "POST /hooks/{id} HTTP/1.1\r\nHost: attacker.example:{}\r\n{secret}\r\nContent-Length: 0\r\n\r\n",
        address.port()
    );
    let large = format!(
        "POST /hooks/{id} HTTP/1.1\r\nHost: 127.0.0.1:{}\r\n{secret}\r\nContent-Length: 70000\r\n\r\n",
        address.port()
    );

    let statuses = [
        call(address, &post(address, id, &[wrong], "")).await,
        call(address, &post(address, id, &[], "")).await,
        call(
            address,
            &post(address, id, &[&secret, "Origin: https://example.com"], ""),
        )
        .await,
        call(address, &elsewhere).await,
        call(address, &get).await,
        call(address, &large).await,
        call(address, &post(address, other.id, &[&secret], "")).await,
    ];

    assert_eq!(statuses, [401, 401, 403, 403, 405, 413, 401]);
    sleep(SETTLE).await;
    assert_eq!(runs(&client, id).await, []);
    assert_eq!(runs(&client, other.id).await, []);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_webhook_call_to_an_automation_turned_off_is_refused_like_a_wrong_secret() {
    let harness = Harness::with(&Fake {
        scenario: &format!("{HANDSHAKE}{REPLY}"),
        webhook: true,
        ..Fake::default()
    });
    let client = harness.client().await;
    let info = client
        .create_automation(spec("Hook", TriggerSpec::LocalWebhook))
        .await
        .unwrap();
    let address = harness.webhook_address();
    let secret = bearer(&info);
    client.set_automation_enabled(info.id, false).await.unwrap();

    let refused = call(address, &post(address, info.id, &[&secret], "")).await;
    sleep(SETTLE).await;

    assert_eq!(refused, 401);
    assert_eq!(runs(&client, info.id).await, []);
    client.set_automation_enabled(info.id, true).await.unwrap();
    let served = call(address, &post(address, info.id, &[&secret], "")).await;
    assert_eq!(served, 202);
    exactly(&client, info.id, 1).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_new_login_fires_once_and_a_restart_in_the_same_login_does_not() {
    let mut harness = replying();
    let client = harness.client().await;
    let automation = client
        .create_automation(spec("Morning", TriggerSpec::LoginOrWake))
        .await
        .unwrap();
    drop(client);

    harness.stop().await;
    harness.restart();
    let client = harness.client().await;
    sleep(SETTLE).await;
    assert_eq!(runs(&client, automation.id).await, []);
    drop(client);
    harness.stop().await;
    harness.login = "boot-1/2".to_owned();
    harness.restart();
    let client = harness.client().await;
    let started = exactly(&client, automation.id, 1).await;
    drop(client);
    harness.stop().await;
    harness.restart();
    let client = harness.client().await;

    assert_eq!(started[0].cause, RunCause::LoginOrWake);
    exactly(&client, automation.id, 1).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_wake_fires_login_or_wake_automations_once_in_thirty_seconds() {
    let harness = replying();
    let client = harness.client().await;
    let automation = client
        .create_automation(spec("Morning", TriggerSpec::LoginOrWake))
        .await
        .unwrap();

    harness.wake();
    let first = exactly(&client, automation.id, 1).await;
    ended(&client, automation.id, &first[0]).await;
    harness.clock.advance(TimeDelta::seconds(10));
    harness.wake();
    exactly(&client, automation.id, 1).await;
    harness.clock.advance(TimeDelta::seconds(25));
    harness.wake();

    exactly(&client, automation.id, 2).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn every_kind_of_trigger_starts_a_run() {
    let harness = Harness::with(&Fake {
        scenario: &format!("{HANDSHAKE}{REPLY}"),
        webhook: true,
        ..Fake::default()
    });
    let client = harness.client().await;
    let inbox = harness.folder("Inbox");
    let make = |name: &'static str, trigger: TriggerSpec| {
        let client = &client;
        async move { client.create_automation(spec(name, trigger)).await.unwrap() }
    };
    let scheduled = make("Scheduled", every_minute()).await;
    let watching = make(
        "Watching",
        TriggerSpec::WatchedFolder {
            path: inbox.clone(),
        },
    )
    .await;
    let hooked = make("Hooked", TriggerSpec::LocalWebhook).await;
    let waking = make("Waking", TriggerSpec::LoginOrWake).await;
    let typed = make("Typed", TriggerSpec::TerminalCommand).await;
    let address = harness.webhook_address();

    harness.clock.advance(TimeDelta::seconds(31));
    fs::write(inbox.join("receipt.pdf"), "%PDF").unwrap();
    let hook = call(address, &post(address, hooked.id, &[&bearer(&hooked)], "")).await;
    harness.wake();
    client.trigger_automation(typed.id).await.unwrap();
    sleep(QUIET).await;

    assert_eq!(hook, 202);
    for (automation, cause) in [
        (scheduled.id, RunCause::Schedule),
        (watching.id, RunCause::WatchedFolder),
        (hooked.id, RunCause::LocalWebhook),
        (waking.id, RunCause::LoginOrWake),
        (typed.id, RunCause::TerminalCommand),
    ] {
        let started = exactly(&client, automation, 1).await;
        assert_eq!(started[0].cause, cause, "{started:?}");
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn the_list_shows_an_automation_turned_off_as_not_armed_with_no_next_run() {
    let harness = replying();
    let client = harness.client().await;
    let scheduled = client
        .create_automation(spec("Scheduled", every_minute()))
        .await
        .unwrap();
    let typed = client
        .create_automation(spec("Typed", TriggerSpec::TerminalCommand))
        .await
        .unwrap();

    for automation in [scheduled.id, typed.id] {
        client
            .set_automation_enabled(automation, false)
            .await
            .unwrap();
    }

    for automation in [scheduled.id, typed.id] {
        let found = listed(&client, automation).await;
        assert!(!found.enabled, "{found:?}");
        assert!(!found.armed, "{found:?}");
        assert_eq!(found.problem, None);
        assert_eq!(found.next_run, None);
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn the_list_shows_what_the_engine_knows_about_each_trigger() {
    // This harness has no webhook server.
    let mut harness = replying();
    let client = harness.client().await;
    let inbox = harness.folder("Inbox");
    let scheduled = client
        .create_automation(spec("Scheduled", every_minute()))
        .await
        .unwrap();
    let watching = client
        .create_automation(spec(
            "Watching",
            TriggerSpec::WatchedFolder {
                path: inbox.clone(),
            },
        ))
        .await
        .unwrap();
    let hooked = client
        .create_automation(spec("Hooked", TriggerSpec::LocalWebhook))
        .await
        .unwrap();
    let waking = client
        .create_automation(spec("Waking", TriggerSpec::LoginOrWake))
        .await
        .unwrap();

    let start = DateTime::parse_from_rfc3339(START).unwrap();
    let next_minute = u64::try_from(start.timestamp_millis()).unwrap() + 30_000;
    assert!(scheduled.armed);
    assert_eq!(scheduled.next_run, Some(next_minute));
    let watching = armed(&client, watching).await;
    assert_eq!(watching.problem, None);
    assert!(!hooked.armed);
    assert!(
        hooked
            .problem
            .as_deref()
            .is_some_and(|problem| problem.contains("off on this Machine")),
        "{hooked:?}"
    );
    assert!(waking.armed);
    drop(client);

    fs::remove_dir(&inbox).unwrap();
    harness.stop().await;
    harness.restart();
    let client = harness.client().await;
    // The Folder is set up on a blocking thread, so right after the start
    // it may still say so.
    let missing = timeout(PATIENCE, async {
        loop {
            let found = listed(&client, watching.id).await;
            if found
                .problem
                .as_deref()
                .is_some_and(|problem| problem.contains("isn't there"))
            {
                return found;
            }
            sleep(Duration::from_millis(20)).await;
        }
    })
    .await
    .unwrap();
    assert!(!missing.armed, "{missing:?}");
    fs::create_dir(&inbox).unwrap();
    timeout(PATIENCE, async {
        while !listed(&client, watching.id).await.armed {
            sleep(Duration::from_millis(20)).await;
        }
    })
    .await
    .unwrap();
}
