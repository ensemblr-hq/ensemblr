//! The programs on this computer that a Task's Connectors use: started by a
//! connection that sends their token, spliced to it, and killed with
//! everything they started when it ends or the programs are dropped.
#![expect(clippy::unwrap_used, reason = "a broken fixture should fail the test")]

use std::ffi::OsString;
use std::path::Path;
use std::process::Stdio;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, mpsc};
use std::time::Duration;

use ensemblr_base::AccessLevel;
use ensemblr_sandbox::{HostedProgram, HostedPrograms, OnStarted, Sandbox};
use serde_json::{Value, json};
use tempfile::TempDir;
use tokio::io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader};
use tokio::net::TcpStream;
use tokio::process::Command;
use tokio::time::{Instant, sleep, timeout};

const INIT: &str = env!("CARGO_BIN_EXE_concierge-sandbox-init");
const WAIT: Duration = Duration::from_secs(10);

fn program(name: &str, script: &str) -> HostedProgram {
    HostedProgram {
        name: name.to_owned(),
        command: "sh".to_owned(),
        args: vec!["-c".to_owned(), script.to_owned()],
        env: Vec::new(),
    }
}

async fn start(programs: Vec<HostedProgram>, directory: &Path) -> HostedPrograms {
    HostedPrograms::start(programs, Vec::new(), directory.to_owned())
        .await
        .unwrap()
}

/// A sandbox with the built init; nothing here starts it.
fn sandbox() -> Sandbox {
    Sandbox::new("/usr/bin/true".into(), INIT.into())
}

/// Where `claude` in the sandbox finds the init: bound to a fixed path by
/// bubblewrap, at its own path under Seatbelt.
fn init_inside() -> String {
    if cfg!(target_os = "linux") {
        "/run/concierge/init".to_owned()
    } else {
        std::fs::canonicalize(INIT)
            .unwrap()
            .to_str()
            .unwrap()
            .to_owned()
    }
}

fn token(hosted: &HostedPrograms, name: &str) -> String {
    hosted.mcp_config(&sandbox(), AccessLevel::FolderAccess)["mcpServers"][name]["env"]["CONCIERGE_PIPE_TOKEN"]
        .as_str()
        .unwrap()
        .to_owned()
}

/// A connection that sent `token`, read line by line.
async fn connect(hosted: &HostedPrograms, token: &str) -> BufReader<TcpStream> {
    let mut stream = TcpStream::connect(("127.0.0.1", hosted.port()))
        .await
        .unwrap();
    stream
        .write_all(format!("{token}\n").as_bytes())
        .await
        .unwrap();
    BufReader::new(stream)
}

async fn line(connection: &mut BufReader<TcpStream>) -> String {
    let mut line = String::new();
    timeout(WAIT, connection.read_line(&mut line))
        .await
        .unwrap()
        .unwrap();
    line
}

/// Whether `connection` ends, rather than hangs, within [`WAIT`].
async fn ends(connection: &mut BufReader<TcpStream>) -> bool {
    let mut rest = Vec::new();
    matches!(
        timeout(WAIT, connection.read_to_end(&mut rest)).await,
        Ok(Ok(_) | Err(_))
    )
}

/// Whether `pid` runs: it exists and, where `/proc` says, isn't a zombie
/// waiting for whoever reaps orphans here.
fn is_running(pid: i32) -> bool {
    let exists =
        rustix::process::test_kill_process(rustix::process::Pid::from_raw(pid).unwrap()).is_ok();
    let zombie = std::fs::read_to_string(format!("/proc/{pid}/stat")).is_ok_and(|stat| {
        stat.rsplit_once(')')
            .is_some_and(|(_, rest)| rest.trim_start().starts_with('Z'))
    });
    exists && !zombie
}

async fn stops(pid: i32) -> bool {
    let deadline = Instant::now() + WAIT;
    while is_running(pid) {
        if Instant::now() > deadline {
            return false;
        }
        sleep(Duration::from_millis(20)).await;
    }
    true
}

#[tokio::test]
async fn a_program_never_gets_the_appimage_runtimes_variables() {
    let directory = TempDir::new().unwrap();
    let names = ensemblr_base::appimage::LEAKED;
    let environment = names
        .into_iter()
        .chain(["KEEP_ME"])
        .map(|name| (OsString::from(name), OsString::from("set")))
        .collect();
    let script = names
        .into_iter()
        .chain(["KEEP_ME"])
        .map(|name| format!("${{{name}-unset}}"))
        .collect::<Vec<_>>()
        .join(" ");
    let hosted = HostedPrograms::start(
        vec![program("mail", &format!("echo \"{script}\""))],
        environment,
        directory.path().to_owned(),
    )
    .await
    .unwrap();

    let mut connection = connect(&hosted, &token(&hosted, "mail")).await;

    let expected = format!("{}set\n", "unset ".repeat(names.len()));
    assert_eq!(line(&mut connection).await, expected);
}

#[tokio::test]
async fn mcp_config_starts_the_init_as_a_pipe_with_each_programs_token() {
    let directory = TempDir::new().unwrap();
    let hosted = start(
        vec![program("mail", "cat"), program("notes", "cat")],
        directory.path(),
    )
    .await;
    let config = hosted.mcp_config(&sandbox(), AccessLevel::FolderAccess);
    let port = hosted.port().to_string();

    for name in ["mail", "notes"] {
        let token = token(&hosted, name);
        assert_eq!(token.len(), 64, "{name}");
        assert_eq!(
            config["mcpServers"][name],
            json!({
                "type": "stdio",
                "command": init_inside(),
                "args": ["--pipe", port],
                "env": { "CONCIERGE_PIPE_TOKEN": token },
            })
        );
    }
    assert_ne!(token(&hosted, "mail"), token(&hosted, "notes"));
    assert_eq!(config["mcpServers"].as_object().unwrap().len(), 2);
}

#[tokio::test]
async fn at_full_access_mcp_config_starts_the_init_where_it_is() {
    let directory = TempDir::new().unwrap();
    let hosted = start(vec![program("mail", "cat")], directory.path()).await;

    let config = hosted.mcp_config(&sandbox(), AccessLevel::FullAccess);

    assert_eq!(config["mcpServers"]["mail"]["command"], INIT);
}

#[tokio::test]
async fn a_connection_with_the_right_token_talks_to_its_program() {
    let directory = TempDir::new().unwrap();
    let hosted = start(vec![program("echo", "cat")], directory.path()).await;

    let mut connection = connect(&hosted, &token(&hosted, "echo")).await;
    connection.get_mut().write_all(b"hello\n").await.unwrap();

    assert_eq!(line(&mut connection).await, "hello\n");
}

#[tokio::test]
async fn a_program_runs_in_the_directory_with_its_variables_over_the_environment() {
    let directory = TempDir::new().unwrap();
    let mut layered = program("env", r#"echo "$PWD $FIRST $SECOND"; cat"#);
    layered.env = vec![("SECOND".to_owned(), "own".to_owned())];
    let environment = vec![
        (OsString::from("FIRST"), OsString::from("shell")),
        (OsString::from("SECOND"), OsString::from("shell")),
    ];
    let hosted = HostedPrograms::start(vec![layered], environment, directory.path().to_owned())
        .await
        .unwrap();

    let mut connection = connect(&hosted, &token(&hosted, "env")).await;

    let real = std::fs::canonicalize(directory.path()).unwrap();
    assert_eq!(
        line(&mut connection).await,
        format!("{} shell own\n", real.display())
    );
}

#[tokio::test]
async fn a_wrong_token_gets_nothing_and_starts_nothing() {
    let directory = TempDir::new().unwrap();
    let marker = directory.path().join("started");
    let script = format!("touch '{}'; cat", marker.display());
    let hosted = start(vec![program("mail", &script)], directory.path()).await;
    let wrong = "0".repeat(64);

    let mut connection = connect(&hosted, &wrong).await;
    let _ = connection.get_mut().write_all(b"hello\n").await;

    assert!(ends(&mut connection).await);
    assert!(!marker.exists());
}

#[tokio::test]
async fn the_end_of_the_connection_kills_the_program_and_what_it_started() {
    let directory = TempDir::new().unwrap();
    let hosted = start(
        vec![program("mail", "sleep 1000 & echo $!; cat")],
        directory.path(),
    )
    .await;

    let mut connection = connect(&hosted, &token(&hosted, "mail")).await;
    let started: i32 = line(&mut connection).await.trim().parse().unwrap();
    assert!(is_running(started));
    drop(connection);

    assert!(stops(started).await);
}

#[tokio::test]
async fn the_programs_exit_closes_the_connection() {
    let directory = TempDir::new().unwrap();
    let hosted = start(
        vec![program("once", "read line; echo \"got $line\"")],
        directory.path(),
    )
    .await;

    let mut connection = connect(&hosted, &token(&hosted, "once")).await;
    connection.get_mut().write_all(b"ping\n").await.unwrap();

    assert_eq!(line(&mut connection).await, "got ping\n");
    assert!(ends(&mut connection).await);
}

#[tokio::test]
async fn dropping_the_programs_kills_every_program_and_what_it_started() {
    let directory = TempDir::new().unwrap();
    let hosted = start(
        vec![program("mail", "sleep 1000 & echo $!; cat")],
        directory.path(),
    )
    .await;
    let mut connection = connect(&hosted, &token(&hosted, "mail")).await;
    let started: i32 = line(&mut connection).await.trim().parse().unwrap();

    drop(hosted);

    assert!(stops(started).await);
    assert!(ends(&mut connection).await);
}

/// What `path` holds once it is there. The program that writes it renames it
/// into place, so it is never read half written.
///
/// # Panics
///
/// When it isn't there within `WAIT`.
async fn published(path: &Path) -> String {
    let deadline = Instant::now() + WAIT;
    loop {
        if let Ok(text) = tokio::fs::read_to_string(path).await {
            return text;
        }
        assert!(
            Instant::now() < deadline,
            "nothing wrote {}",
            path.display()
        );
        sleep(Duration::from_millis(20)).await;
    }
}

#[tokio::test]
async fn dropping_the_programs_while_a_group_is_recorded_kills_what_it_started() {
    let directory = TempDir::new().unwrap();
    let report = directory.path().join("started");
    let (release, released) = mpsc::channel::<()>();
    let released = Mutex::new(released);
    let hosted = HostedPrograms::start_recorded(
        vec![program(
            "mail",
            &format!(
                "sleep 1000 & echo $! > '{0}.part'; mv '{0}.part' '{0}'; wait",
                report.display()
            ),
        )],
        Vec::new(),
        directory.path().to_owned(),
        Arc::new(move |_group| {
            let _released = released.lock().unwrap().recv();
            Box::new(())
        }),
    )
    .await
    .unwrap();
    let connection = connect(&hosted, &token(&hosted, "mail")).await;
    let started = published(&report).await;

    drop(hosted);

    let stopped = stops(started.trim().parse().unwrap()).await;
    release.send(()).unwrap();
    drop(connection);
    assert!(stopped);
}

#[tokio::test]
async fn a_second_connection_replaces_the_first_instance() {
    let directory = TempDir::new().unwrap();
    let hosted = start(
        vec![program("mail", "sleep 1000 & echo $!; cat")],
        directory.path(),
    )
    .await;
    let token = token(&hosted, "mail");
    let mut first = connect(&hosted, &token).await;
    let first_started: i32 = line(&mut first).await.trim().parse().unwrap();

    let mut second = connect(&hosted, &token).await;
    let second_started: i32 = line(&mut second).await.trim().parse().unwrap();

    assert!(stops(first_started).await);
    assert!(ends(&mut first).await);
    assert!(is_running(second_started));
    second.get_mut().write_all(b"still here\n").await.unwrap();
    assert_eq!(line(&mut second).await, "still here\n");
}

#[tokio::test]
async fn a_program_that_cant_start_closes_the_connection() {
    let directory = TempDir::new().unwrap();
    let missing = HostedProgram {
        name: "missing".to_owned(),
        command: "/nonexistent/program".to_owned(),
        args: Vec::new(),
        env: Vec::new(),
    };
    let hosted = start(vec![missing], directory.path()).await;

    let mut connection = connect(&hosted, &token(&hosted, "missing")).await;

    assert!(ends(&mut connection).await);
}

#[tokio::test]
async fn the_inits_pipe_reaches_a_hosted_program_end_to_end() {
    let directory = TempDir::new().unwrap();
    let hosted = start(vec![program("echo", "cat")], directory.path()).await;
    let server = &hosted.mcp_config(&sandbox(), AccessLevel::FolderAccess)["mcpServers"]["echo"];
    let args: Vec<&str> = server["args"]
        .as_array()
        .unwrap()
        .iter()
        .map(|arg| arg.as_str().unwrap())
        .collect();

    let mut pipe = Command::new(INIT)
        .args(&args)
        .env(
            "CONCIERGE_PIPE_TOKEN",
            server["env"]["CONCIERGE_PIPE_TOKEN"].as_str().unwrap(),
        )
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .kill_on_drop(true)
        .spawn()
        .unwrap();
    let message = json!({ "jsonrpc": "2.0", "id": 1, "method": "ping" }).to_string();
    let mut stdin = pipe.stdin.take().unwrap();
    stdin
        .write_all(format!("{message}\n").as_bytes())
        .await
        .unwrap();
    let mut stdout = BufReader::new(pipe.stdout.take().unwrap());
    let mut echoed = String::new();
    timeout(WAIT, stdout.read_line(&mut echoed))
        .await
        .unwrap()
        .unwrap();
    assert_eq!(serde_json::from_str::<Value>(&echoed).unwrap()["id"], 1);

    // The end of its input ends `cat`, which closes the connection.
    drop(stdin);
    let status = timeout(WAIT, pipe.wait()).await.unwrap().unwrap();
    assert_eq!(status.code(), Some(0));
}

/// What a callback was told, and how many of the values it returned are
/// still held.
#[derive(Debug, Default)]
struct Notebook {
    groups: Mutex<Vec<u32>>,
    held: Arc<AtomicUsize>,
}

struct Held(Arc<AtomicUsize>);

impl Drop for Held {
    fn drop(&mut self) {
        self.0.fetch_sub(1, Ordering::SeqCst);
    }
}

impl Notebook {
    fn callback(self: &Arc<Self>) -> OnStarted {
        let notebook = Arc::clone(self);
        Arc::new(move |group| {
            notebook.groups.lock().unwrap().push(group);
            notebook.held.fetch_add(1, Ordering::SeqCst);
            Box::new(Held(Arc::clone(&notebook.held)))
        })
    }
}

#[tokio::test]
async fn a_programs_group_is_reported_while_it_runs_and_let_go_once_reaped() {
    let directory = TempDir::new().unwrap();
    let ledger = Arc::new(Notebook::default());
    let hosted = HostedPrograms::start_recorded(
        vec![program("mail", "echo $$; cat")],
        Vec::new(),
        directory.path().to_owned(),
        ledger.callback(),
    )
    .await
    .unwrap();

    let mut connection = connect(&hosted, &token(&hosted, "mail")).await;
    let leader: u32 = line(&mut connection).await.trim().parse().unwrap();

    assert_eq!(*ledger.groups.lock().unwrap(), [leader]);
    assert_eq!(ledger.held.load(Ordering::SeqCst), 1);
    drop(connection);
    let deadline = Instant::now() + WAIT;
    while ledger.held.load(Ordering::SeqCst) != 0 {
        assert!(Instant::now() < deadline, "the program stayed held");
        sleep(Duration::from_millis(20)).await;
    }
}
