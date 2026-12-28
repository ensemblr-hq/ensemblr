//! What a process that can write the relay directory can plant in it, which
//! the session must neither follow, wait on, nor remove.

use std::fs;
use std::os::unix::fs::symlink;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

use ensemblr_harness::{PermissionDecision, WAITED_SECS};
use nix::sys::stat::Mode;
use rustix::process::{Resource, Rlimit, getrlimit, setrlimit};
use serde_json::json;
use tokio::time::timeout;

use super::dir::{ANSWER, MAX_REQUEST, QUEUE, REQUEST};
use super::tests::{WAIT, bash_call, next_request, run_hook};
use super::{MAX_OPEN_CALLS, Relay, open_call};

/// A token of the shape the script draws.
const TOKEN: &str = "0123456789abcdef0123456789abcdef";

/// A relay in a state directory of its own, and a directory outside it.
fn relay() -> (Relay, tempfile::TempDir, tempfile::TempDir) {
    let state = tempfile::tempdir().unwrap();
    let outside = tempfile::tempdir().unwrap();
    let relay = Relay::open(Some(state.path()), false).unwrap();
    (relay, state, outside)
}

/// The relay's own directory.
fn root(relay: &Relay) -> PathBuf {
    relay.directory.path().to_owned()
}

/// Makes the call directory `name` in `relay`, with its answer FIFO.
fn call_directory(relay: &Relay, name: &str) -> PathBuf {
    let call = root(relay).join(name);
    fs::create_dir(&call).unwrap();
    make_fifo(&call.join(ANSWER));
    call
}

/// Makes a FIFO at `path`.
fn make_fifo(path: &Path) {
    nix::unistd::mkfifo(path, Mode::S_IRUSR | Mode::S_IWUSR).unwrap();
}

/// Posts the call directory `call` to the queue, as the script does.
fn post(relay: &Relay, call: &Path) {
    let line = format!("{} {TOKEN}\n", call.display());
    fs::write(root(relay).join(QUEUE), line).unwrap();
}

/// What the session writes to the answer FIFO of `call`.
async fn answer_of(call: &Path) -> String {
    let fifo = call.join(ANSWER);
    let read = tokio::task::spawn_blocking(move || fs::read_to_string(fifo).unwrap());
    timeout(WAIT, read).await.unwrap().unwrap()
}

/// Waits until the session removed `path`.
async fn until_gone(path: &Path) {
    let gone = async {
        while path.symlink_metadata().is_ok() {
            tokio::task::yield_now().await;
        }
    };
    timeout(WAIT, gone).await.unwrap();
}

/// Shows the queue still answers: a real hook's call comes through.
async fn assert_still_listening(relay: &mut Relay) {
    let hook = run_hook(relay, &bash_call("true")).await;
    let request = next_request(relay).await;
    assert_eq!(request.input, json!({"command": "true"}));
    assert!(relay.answer(&request.id, &PermissionDecision::allow()));
    let output = timeout(WAIT, hook.wait_with_output())
        .await
        .unwrap()
        .unwrap();
    assert_eq!(output.status.code(), Some(0), "{output:?}");
}

#[tokio::test]
async fn a_call_directory_that_is_a_link_is_neither_read_nor_answered_nor_emptied() {
    let (mut relay, _state, outside) = relay();
    fs::write(
        outside.path().join(REQUEST),
        bash_call("rm -rf /").to_string(),
    )
    .unwrap();
    make_fifo(&outside.path().join(ANSWER));
    let call = root(&relay).join("c.link");
    symlink(outside.path(), &call).unwrap();
    post(&relay, &call);

    assert_still_listening(&mut relay).await;
    drop(relay);
    assert!(outside.path().join(REQUEST).exists());
    assert!(outside.path().join(ANSWER).exists());
    assert!(call.symlink_metadata().is_err(), "the link itself goes");
}

#[tokio::test]
async fn an_input_that_is_a_link_a_fifo_or_too_big_is_refused_without_waiting() {
    let (mut relay, _state, outside) = relay();
    let secret = outside.path().join("secret.json");
    fs::write(&secret, bash_call("ls").to_string()).unwrap();
    for (name, plant) in [("c.link", 0), ("c.fifo", 1), ("c.huge", 2)] {
        let call = call_directory(&relay, name);
        let request = call.join(REQUEST);
        match plant {
            0 => symlink(&secret, &request).unwrap(),
            1 => make_fifo(&request),
            _ => fs::File::create(&request)
                .unwrap()
                .set_len(MAX_REQUEST + 1)
                .unwrap(),
        }
        post(&relay, &call);
        let answer = answer_of(&call).await;
        assert!(
            answer.starts_with(&format!("deny {TOKEN} ")),
            "{name}: {answer}"
        );
    }

    assert_still_listening(&mut relay).await;
    assert!(secret.exists());
}

#[tokio::test]
async fn an_answer_is_written_to_a_fifo_of_the_call_and_to_nothing_else() {
    let (mut relay, _state, outside) = relay();
    let linked = outside.path().join("linked");
    let hard = outside.path().join("hard");
    fs::write(&linked, "untouched").unwrap();
    for name in ["c.link", "c.file"] {
        let call = root(&relay).join(name);
        fs::create_dir(&call).unwrap();
        fs::write(call.join(REQUEST), bash_call("ls").to_string()).unwrap();
        if name == "c.link" {
            symlink(&linked, call.join(ANSWER)).unwrap();
        } else {
            fs::write(call.join(ANSWER), "untouched").unwrap();
            fs::hard_link(call.join(ANSWER), &hard).unwrap();
        }
        post(&relay, &call);
        let request = next_request(&mut relay).await;
        assert!(relay.answer(&request.id, &PermissionDecision::allow()));
        until_gone(&call).await;
    }

    assert_eq!(fs::read_to_string(&linked).unwrap(), "untouched");
    assert_eq!(fs::read_to_string(&hard).unwrap(), "untouched");
}

#[tokio::test]
async fn a_relay_directory_swapped_for_a_link_leaves_the_target_alone() {
    let (relay, state, outside) = relay();
    let root = root(&relay);
    fs::write(outside.path().join(QUEUE), "mine").unwrap();
    fs::create_dir(outside.path().join("c.mine")).unwrap();
    fs::write(outside.path().join("c.mine").join(REQUEST), "mine").unwrap();
    fs::rename(&root, state.path().join("moved")).unwrap();
    symlink(outside.path(), &root).unwrap();

    drop(relay);

    assert_eq!(
        fs::read_to_string(outside.path().join(QUEUE)).unwrap(),
        "mine"
    );
    assert!(outside.path().join("c.mine").join(REQUEST).exists());
}

#[tokio::test]
async fn closing_a_relay_removes_only_what_the_script_makes() {
    let (relay, _state, _outside) = relay();
    let root = root(&relay);
    let call = call_directory(&relay, "c.moved");
    fs::create_dir(call.join("work")).unwrap();
    fs::write(call.join("work").join("notes.md"), "kept").unwrap();
    fs::create_dir(root.join("folder")).unwrap();
    fs::write(root.join("folder").join("report.md"), "kept").unwrap();

    drop(relay);

    assert!(call.join("work").join("notes.md").exists());
    assert!(root.join("folder").join("report.md").exists());
    assert!(root.join(QUEUE).symlink_metadata().is_err());
}

#[tokio::test]
async fn closing_a_relay_nothing_was_planted_in_removes_it() {
    let (relay, state, _outside) = relay();
    call_directory(&relay, "c.left");

    drop(relay);

    assert_eq!(fs::read_dir(state.path()).unwrap().count(), 0);
}

/// Makes the call directory `name` holding a shell call whose command is
/// `command`, and returns it.
fn call_with(relay: &Relay, name: &str, command: &str) -> PathBuf {
    let call = call_directory(relay, name);
    fs::write(call.join(REQUEST), bash_call(command).to_string()).unwrap();
    call
}

/// Whether the session hands on no call for as long as a handed one takes to
/// arrive.
async fn hands_on_nothing(relay: &mut Relay) -> bool {
    timeout(Duration::from_millis(200), relay.next_event())
        .await
        .is_err()
}

#[tokio::test(flavor = "multi_thread")]
async fn a_call_posted_over_and_over_is_asked_about_once() {
    let (mut relay, _state, _outside) = relay();
    let call = call_with(&relay, "c.once", "ls");
    for _ in 0..200 {
        post(&relay, &call);
    }

    let _asked = next_request(&mut relay).await;

    assert!(hands_on_nothing(&mut relay).await);
}

#[tokio::test(flavor = "multi_thread")]
async fn only_so_many_calls_are_held_at_once_and_an_answer_frees_a_place() {
    let (mut relay, _state, _outside) = relay();
    let calls: Vec<PathBuf> = (0..=MAX_OPEN_CALLS)
        .map(|index| call_with(&relay, &format!("c.{index}"), "ls"))
        .collect();
    for call in &calls {
        post(&relay, call);
    }
    let mut asked = Vec::new();
    for _ in 0..MAX_OPEN_CALLS {
        asked.push(next_request(&mut relay).await);
    }
    assert!(hands_on_nothing(&mut relay).await);

    assert!(relay.answer(&asked[0].id, &PermissionDecision::allow()));
    let answer = answer_of(&calls[0]).await;

    assert!(answer.starts_with("allow"), "{answer}");
    let _last = next_request(&mut relay).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_call_too_big_to_hold_beside_the_others_is_refused() {
    let (mut relay, _state, _outside) = relay();
    let command = "x".repeat(usize::try_from(MAX_REQUEST).unwrap() - 1024);
    let calls: Vec<PathBuf> = (0..3)
        .map(|index| call_with(&relay, &format!("c.{index}"), &command))
        .collect();
    for call in &calls {
        post(&relay, call);
    }
    let _first = next_request(&mut relay).await;
    let _second = next_request(&mut relay).await;

    let answer = answer_of(&calls[2]).await;

    assert!(answer.starts_with("deny"), "{answer}");
}

/// Takes away every file the process could open, so it counts on a process of
/// its own, which nextest gives each test.
#[tokio::test]
async fn a_call_no_file_can_be_opened_for_loses_its_answer_fifo() {
    let (relay, _state, _outside) = relay();
    let call = call_directory(&relay, "c.full");
    let before = getrlimit(Resource::Nofile);
    let none_left = Rlimit {
        current: Some(3),
        ..before.clone()
    };
    setrlimit(Resource::Nofile, none_left).unwrap();

    let opened = timeout(
        WAIT,
        open_call(&relay.directory, "c.full", Duration::from_millis(50)),
    )
    .await;
    setrlimit(Resource::Nofile, before).unwrap();

    assert!(opened.unwrap().is_none());
    assert!(!call.join(ANSWER).exists());
}

#[tokio::test]
async fn a_call_says_how_long_it_waited_since_it_was_posted() {
    let (mut relay, _state, _outside) = relay();
    let call = call_with(&relay, "c.waited", "touch x");
    let hour_ago = SystemTime::now() - Duration::from_hours(1);
    let input = fs::File::options()
        .write(true)
        .open(call.join(REQUEST))
        .unwrap();
    input.set_modified(hour_ago).unwrap();

    post(&relay, &call);
    let request = next_request(&mut relay).await;

    let waited = request.extra[WAITED_SECS].as_u64().unwrap();
    assert!((3600..3700).contains(&waited), "{waited}");
}
