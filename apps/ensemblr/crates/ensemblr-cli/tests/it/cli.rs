//! The `ensemblr` binary: usage errors that send nothing, a socket nobody
//! answers on, and `daemon start` and `stop` against a daemon in this
//! process.
#![expect(
    clippy::unwrap_used,
    reason = "the helpers outside #[test] functions fail the test on a broken fixture"
)]

use std::path::Path;
use std::process::{Output, Stdio};
use std::time::Duration;

use ensemblr_core::env::DISPLAY_VARIABLES;
use ensemblr_core::paths::Places;
use ensemblr_core::product::{Channel, Product, UpdatePolicy};
use ensemblr_core::{BranchName, WorkspaceName};
use ensemblr_daemon::{Config, Daemon};
use ensemblr_protocol::frame::{read_message, write_message};
use ensemblr_protocol::handshake::{Hello, HelloReply};
use ensemblr_protocol::settings::{LaunchEnv, SettingsRequest};
use ensemblr_protocol::{
    WorkspaceSummary,
    ClientFrame, Failure, IntegrationsFailure, IntegrationsRequest, IntegrationsResponse,
    LinearScriptKind, LinearScriptState, Outcome, PROTOCOL_VERSION, Request, Response, ServerFrame,
};
use tokio::io::AsyncWriteExt as _;
use tokio::net::UnixListener;
use tokio::process::Command;
use tokio::time::timeout;

/// Long enough for a slow machine, short enough that a hang fails the test.
const PATIENCE: Duration = Duration::from_secs(20);

/// Runs `ensemblr --socket <socket> <arguments>`, stdin closed, without the
/// `ENSEMBLR_*` variables this process inherited.
async fn ensemblr(socket: &Path, arguments: &[&str]) -> Output {
    let mut command = Command::new(env!("CARGO_BIN_EXE_ensemblr"));
    for (name, _) in std::env::vars_os() {
        if name.as_encoded_bytes().starts_with(b"ENSEMBLR_") {
            command.env_remove(name);
        }
    }
    command
        .arg("--socket")
        .arg(socket)
        .args(arguments)
        .stdin(Stdio::null())
        .kill_on_drop(true);
    timeout(PATIENCE, command.output()).await.unwrap().unwrap()
}

/// Runs the CLI at `socket` with `arguments` and sends `input` to its confirmation prompt.
async fn ensemblr_with_input(socket: &Path, arguments: &[&str], input: &[u8]) -> Output {
    let mut command = Command::new(env!("CARGO_BIN_EXE_ensemblr"));
    command
        .arg("--socket")
        .arg(socket)
        .args(arguments)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(true);
    let mut child = command.spawn().unwrap();
    child.stdin.take().unwrap().write_all(input).await.unwrap();
    timeout(PATIENCE, child.wait_with_output())
        .await
        .unwrap()
        .unwrap()
}

fn stderr(output: &Output) -> String {
    String::from_utf8_lossy(&output.stderr).into_owned()
}

#[tokio::test]
async fn deleting_a_workspace_without_yes_exits_2_and_sends_nothing() {
    let directory = tempfile::tempdir().unwrap();
    let socket = directory.path().join("daemon.sock");
    let listener = UnixListener::bind(&socket).unwrap();

    let output = ensemblr(&socket, &["workspace", "delete", "bach"]).await;

    assert_eq!(output.status.code(), Some(2), "{}", stderr(&output));
    assert!(stderr(&output).contains("--yes"), "{}", stderr(&output));
    // The CLI has exited, so a connection it made would be waiting here.
    let connected = timeout(Duration::from_millis(200), listener.accept()).await;
    assert!(connected.is_err(), "the CLI connected");
}

#[tokio::test]
async fn a_socket_given_that_nobody_answers_on_starts_no_daemon() {
    let directory = tempfile::tempdir().unwrap();
    let socket = directory.path().join("daemon.sock");

    let output = ensemblr(&socket, &["project", "list"]).await;

    assert_eq!(output.status.code(), Some(1));
    assert!(
        stderr(&output).starts_with("ensemblr: the Ensemblr daemon isn't running"),
        "{}",
        stderr(&output)
    );
    assert!(!socket.exists());
}

#[tokio::test]
async fn daemon_stop_without_a_daemon_says_so() {
    let directory = tempfile::tempdir().unwrap();

    let output = ensemblr(&directory.path().join("daemon.sock"), &["daemon", "stop"]).await;

    assert!(output.status.success(), "{}", stderr(&output));
    assert!(
        stderr(&output).contains("isn't running"),
        "{}",
        stderr(&output)
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn daemon_start_names_the_running_daemon_and_daemon_stop_stops_it() {
    let directory = tempfile::tempdir().unwrap();
    let daemon = Daemon::start(Config {
        harnesses: false,
        ..Config::new(Places::under(directory.path()))
    })
    .await
    .unwrap();
    let socket = daemon.socket().to_owned();

    let started = ensemblr(&socket, &["daemon", "start"]).await;
    assert!(started.status.success(), "{}", stderr(&started));
    assert!(
        stderr(&started).contains(&format!("process {}", std::process::id())),
        "{}",
        stderr(&started)
    );

    // `daemon stop` waits for shutdown to release the socket lock.
    let stopping = tokio::spawn({
        let socket = socket.clone();
        async move { ensemblr(&socket, &["daemon", "stop"]).await }
    });
    timeout(PATIENCE, daemon.stopped()).await.unwrap();
    daemon.shutdown().await;
    let stopped = stopping.await.unwrap();

    assert!(stopped.status.success(), "{}", stderr(&stopped));
    assert!(
        stderr(&stopped).contains("Stopped the daemon."),
        "{}",
        stderr(&stopped)
    );
    assert!(!socket.exists());
}

/// The CLI previews a suggested root and applies an alternate root only after confirmation.
#[tokio::test(flavor = "multi_thread")]
async fn cutover_previews_the_suggested_root_and_applies_only_the_confirmed_root() {
    let directory = tempfile::tempdir().unwrap();
    let scratch = directory.path().canonicalize().unwrap();
    let home = scratch.join("home");
    let places = Places {
        root: home.join("Ensemblr"),
        config_dir: home.join(".config/ensemblr"),
        data_dir: scratch.join("data"),
        socket: directory.path().join("d.sock"),
    };
    std::fs::create_dir_all(&places.config_dir).unwrap();
    std::fs::write(places.config_file(), "{\"schemaVersion\":1}\n").unwrap();
    let suggested_root = places.root.clone();
    let source_root = home.join("Legacy Root");
    std::fs::create_dir_all(&source_root).unwrap();
    let mut config = Config::new(places);
    config.product = Product {
        channel: Channel::Release,
        update_policy: UpdatePolicy::SelfUpdating,
    };
    config.harnesses = false;
    config.harness_homes.codex = home.join(".codex");
    config.harness_homes.pi = home.join(".pi/agent");
    config.harness_homes.home = home;
    let receipt = config.places.data_dir.join("cutover-applied");
    let daemon = Daemon::start(config).await.unwrap();
    let socket = daemon.socket().to_owned();

    let missing = ensemblr(&socket, &["cutover", "--dry-run"]).await;
    assert_eq!(missing.status.code(), Some(1));
    let instruction = stderr(&missing);
    let suggested = suggested_root.to_str().unwrap();
    assert!(instruction.contains(suggested), "{instruction}");
    assert!(instruction.contains("--root PATH"), "{instruction}");
    assert_eq!(missing.stdout.as_slice(), b"");
    assert!(!suggested_root.exists());

    std::fs::create_dir(&suggested_root).unwrap();
    let preview = ensemblr(&socket, &["cutover", "--dry-run"]).await;
    assert!(preview.status.success(), "{}", stderr(&preview));
    let preview = String::from_utf8(preview.stdout).unwrap();
    assert!(preview.starts_with("Cutover plan "), "{preview}");
    assert!(
        preview.contains(&format!("source_root={suggested};")),
        "{preview}"
    );
    assert!(preview.contains("Projects: 0 adopt"), "{preview}");
    assert!(preview.contains("Board state: not counted"), "{preview}");
    assert!(!receipt.exists());

    let root = source_root.to_str().unwrap();
    let alternate = ensemblr(&socket, &["cutover", "--dry-run", "--root", root]).await;
    assert!(alternate.status.success(), "{}", stderr(&alternate));
    let alternate = String::from_utf8(alternate.stdout).unwrap();
    assert!(
        alternate.contains(&format!("source_root={root};")),
        "{alternate}"
    );
    assert!(!receipt.exists());

    let canceled = ensemblr_with_input(&socket, &["cutover"], b"no\n").await;
    assert!(canceled.status.success(), "{}", stderr(&canceled));
    let prompt = stderr(&canceled);
    assert!(prompt.contains(suggested), "{prompt}");
    assert_eq!(prompt.matches("Type yes").count(), 1, "{prompt}");
    assert!(
        String::from_utf8(canceled.stdout)
            .unwrap()
            .contains("Cutover canceled.")
    );
    assert!(!receipt.exists());

    let applied = ensemblr_with_input(&socket, &["cutover", "--root", root], b"yes\n").await;
    assert!(applied.status.success(), "{}", stderr(&applied));
    let prompt = stderr(&applied);
    assert!(prompt.contains(root), "{prompt}");
    assert_eq!(prompt.matches("Type yes").count(), 1, "{prompt}");
    let applied = String::from_utf8(applied.stdout).unwrap();
    assert!(
        applied.contains(&format!("source_root={root};")),
        "{applied}"
    );
    assert!(
        applied.contains("Adopted 0 Projects, 0 Workspaces and 0 Sessions."),
        "{applied}"
    );
    let receipt: serde_json::Value =
        serde_json::from_slice(&std::fs::read(receipt).unwrap()).unwrap();
    assert_eq!(receipt["root"].as_str(), Some(root));

    daemon.shutdown().await;
}

/// The developer CLI refuses the installed socket before dialing it.
#[tokio::test]
async fn a_developer_cli_refuses_the_installed_socket() {
    use ensemblr_client::places;
    use ensemblr_core::paths::{Env, resolve};
    use ensemblr_core::product::Product;

    let product = Product::built();
    if product.is_release_build() {
        return;
    }
    let directory = tempfile::tempdir().unwrap();
    let home = directory.path().as_os_str().to_owned();
    let installed = resolve(
        &Env {
            home: Some(home.clone()),
            xdg_runtime_dir: Some(home.clone()),
            ..Env::default()
        },
        places::platform(),
        product.channel,
    )
    .unwrap();

    for explicit_socket in [false, true] {
        let mut command = Command::new(env!("CARGO_BIN_EXE_ensemblr"));
        command
            .env_clear()
            .env("HOME", &home)
            .env("XDG_RUNTIME_DIR", &home)
            .kill_on_drop(true);
        if explicit_socket {
            command.arg("--socket").arg(&installed.socket);
        } else {
            command.env("ENSEMBLR_SOCKET", &installed.socket);
        }
        let output = timeout(PATIENCE, command.args(["project", "list"]).output())
            .await
            .unwrap()
            .unwrap();
        assert_eq!(output.status.code(), Some(1));
        assert!(
            stderr(&output).contains("protected place"),
            "{}",
            stderr(&output)
        );
    }
}

/// Answers one request on `listener` with `outcome` and returns the request sent by the CLI.
async fn linear_request(listener: UnixListener, outcome: Outcome) -> Request {
    let (mut stream, _) = listener.accept().await.unwrap();
    let _: Hello = read_message(&mut stream).await.unwrap().unwrap();
    write_message(
        &mut stream,
        &HelloReply::Welcome {
            protocol: PROTOCOL_VERSION,
            daemon: "test".to_owned(),
            cutover_review_pending: false,
        },
    )
    .await
    .unwrap();
    let frame: ClientFrame = read_message(&mut stream).await.unwrap().unwrap();
    write_message(
        &mut stream,
        &ServerFrame::Response {
            id: frame.id,
            outcome,
        },
    )
    .await
    .unwrap();
    frame.request
}

/// Checks which inputs the CLI sends and how it reports success or refusal.
#[tokio::test]
async fn linear_open_sends_flags_or_environment_and_returns_the_daemon_result() {
    let directory = tempfile::tempdir().unwrap();
    let cwd = directory.path().canonicalize().unwrap();
    let socket = directory.path().join("linear.sock");
    let cli_name = if cfg!(target_os = "macos") {
        "ensemblr-cli"
    } else {
        "ensemblr"
    };
    let cli = directory.path().join(cli_name);
    stage_cli(&cli);
    launch_probe(&directory.path().join("ensemblr-app"));

    for (flags, env_issue, env_dir, issue, dir, refused) in [
        (
            &["--issue", "TSC-1", "--work-dir", "."][..],
            "TSC-2",
            "env path",
            "TSC-1",
            Some(""),
            false,
        ),
        (
            &[][..],
            "TSC-2",
            "env path",
            "TSC-2",
            Some("env path"),
            false,
        ),
        (&["--issue", "TSC-3"][..], "", "", "TSC-3", None, true),
    ] {
        let listener = UnixListener::bind(&socket).unwrap();
        let outcome = if refused {
            Outcome::Err(Failure::Integrations(
                IntegrationsFailure::LinearIssueNotFound {
                    identifier: issue.to_owned(),
                },
            ))
        } else {
            Outcome::Ok(Response::Integrations(
                IntegrationsResponse::LinearIssueOpened {
                    workspace: "0192f2a0-7c1e-7d3a-9b4e-ffffffffffff".parse().unwrap(),
                    created: false,
                    shown: true,
                },
            ))
        };
        let request = tokio::spawn(linear_request(listener, outcome));
        let output = timeout(
            PATIENCE,
            Command::new(&cli)
                .arg("--socket")
                .arg(&socket)
                .args(["linear", "open"])
                .args(flags)
                .current_dir(&cwd)
                .env("LINEAR_ISSUE_IDENTIFIER", env_issue)
                .env("LINEAR_WORK_DIR", env_dir)
                .env_remove("APPIMAGE")
                .kill_on_drop(true)
                .output(),
        )
        .await
        .unwrap()
        .unwrap();

        assert_eq!(
            output.status.code(),
            Some(i32::from(refused)),
            "{}",
            stderr(&output)
        );
        if refused {
            assert!(
                stderr(&output).contains(&format!("no connected Linear account has {issue}")),
                "{}",
                stderr(&output)
            );
        }
        assert_eq!(
            request.await.unwrap(),
            Request::Integrations(IntegrationsRequest::OpenLinearIssue {
                identifier: issue.to_owned(),
                work_dir: dir.map(|dir| cwd.join(dir)),
                account: None,
            })
        );
        std::fs::remove_file(&socket).unwrap();
    }
}

/// Serves the CLI's `open-in` on `listener`: lists `workspace` as the only
/// live Workspace, accepts the launch, and returns the request that asked for
/// it.
async fn open_in_daemon(listener: UnixListener, workspace: WorkspaceSummary) -> Request {
    let (mut stream, _) = listener.accept().await.unwrap();
    let _: Hello = read_message(&mut stream).await.unwrap().unwrap();
    write_message(
        &mut stream,
        &HelloReply::Welcome {
            protocol: PROTOCOL_VERSION,
            daemon: "test".to_owned(),
            cutover_review_pending: false,
        },
    )
    .await
    .unwrap();
    loop {
        let frame: ClientFrame = read_message(&mut stream).await.unwrap().unwrap();
        let (response, asked) = match frame.request {
            Request::ListWorkspaces { archived, .. } => {
                let workspaces = if archived {
                    Vec::new()
                } else {
                    vec![workspace.clone()]
                };
                (Response::Workspaces { workspaces }, None)
            }
            request => (Response::Done, Some(request)),
        };
        write_message(
            &mut stream,
            &ServerFrame::Response {
                id: frame.id,
                outcome: Outcome::Ok(response),
            },
        )
        .await
        .unwrap();
        if let Some(asked) = asked {
            return asked;
        }
    }
}

#[tokio::test]
async fn open_in_sends_every_session_variable_the_app_sends() {
    let directory = tempfile::tempdir().unwrap();
    let socket = directory.path().join("open-in.sock");
    let listener = UnixListener::bind(&socket).unwrap();
    let workspace = ensemblr_protocol::testing::workspace_summary(
        "0192f2a0-7c1e-7d3a-9b4e-ffffffffffff".parse().unwrap(),
        "0192f2a0-7c1e-7d3a-9b4e-eeeeeeeeeeee".parse().unwrap(),
        WorkspaceName::new("bach").unwrap(),
        BranchName::new("me/bach").unwrap(),
    );
    let id = workspace.id;
    let daemon = tokio::spawn(open_in_daemon(listener, workspace));
    let mut command = Command::new(env!("CARGO_BIN_EXE_ensemblr"));
    command
        .arg("--socket")
        .arg(&socket)
        .args(["open-in", "bach", "zed"])
        .env("XDG_ACTIVATION_TOKEN", "token")
        .kill_on_drop(true);
    for name in DISPLAY_VARIABLES {
        command.env(name, format!("{name} value"));
    }

    let output = timeout(PATIENCE, command.output()).await.unwrap().unwrap();

    assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
    assert_eq!(
        timeout(PATIENCE, daemon).await.unwrap().unwrap(),
        Request::Settings(SettingsRequest::OpenIn {
            workspace: id,
            path: None,
            target: "zed".to_owned(),
            launch: LaunchEnv {
                activation_token: Some("token".to_owned()),
                display: DISPLAY_VARIABLES
                    .map(|name| (name.to_owned(), format!("{name} value")))
                    .to_vec(),
            },
        })
    );
}

/// Checks that an empty issue variable produces usage status without touching the socket.
#[tokio::test]
async fn linear_open_without_an_issue_exits_2_before_connecting() {
    let directory = tempfile::tempdir().unwrap();
    let socket = directory.path().join("linear.sock");
    let listener = UnixListener::bind(&socket).unwrap();
    let output = timeout(
        PATIENCE,
        Command::new(env!("CARGO_BIN_EXE_ensemblr"))
            .arg("--socket")
            .arg(&socket)
            .args(["linear", "open"])
            .env("LINEAR_ISSUE_IDENTIFIER", "")
            .env_remove("LINEAR_WORK_DIR")
            .kill_on_drop(true)
            .output(),
    )
    .await
    .unwrap()
    .unwrap();

    assert_eq!(output.status.code(), Some(2), "{}", stderr(&output));
    assert!(stderr(&output).contains("--issue"), "{}", stderr(&output));
    assert!(
        timeout(Duration::from_millis(200), listener.accept())
            .await
            .is_err()
    );
}

/// Checks that setup sends the write request and prints the resulting path and entry.
#[tokio::test]
async fn linear_setup_script_prints_the_written_path_and_entry() {
    let directory = tempfile::tempdir().unwrap();
    let socket = directory.path().join("linear.sock");
    let listener = UnixListener::bind(&socket).unwrap();
    let path = directory.path().join("coding-tools.json");
    let request = tokio::spawn(linear_request(
        listener,
        Outcome::Ok(Response::Integrations(IntegrationsResponse::LinearScript {
            state: LinearScriptState {
                path: path.clone(),
                kind: LinearScriptKind::Ensemblr,
            },
        })),
    ));

    let output = ensemblr(&socket, &["linear", "setup-script", "--replace"]).await;

    assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains(path.to_str().unwrap()), "{stdout}");
    assert!(stdout.contains("Ensemblr"), "{stdout}");
    assert_eq!(
        request.await.unwrap(),
        Request::Integrations(IntegrationsRequest::SetUpLinearScript { replace: true })
    );
}

/// Places the test CLI beside a fake app at `cli`, including across filesystems.
fn stage_cli(cli: &Path) {
    let binary = env!("CARGO_BIN_EXE_ensemblr");
    if std::fs::hard_link(binary, cli).is_err() {
        std::fs::copy(binary, cli).unwrap();
    }
}

/// Writes an executable at `program` that records launch arguments and the runtime environment.
fn launch_probe(program: &Path) {
    use std::os::unix::fs::PermissionsExt as _;
    std::fs::write(
        program,
        r#"#!/bin/sh
printf '%s\n' "$#" "${APPIMAGE-unset}" "${APPDIR-unset}" "${NO_CLEANUP-unset}" \
    "${APPIMAGE_EXTRACT_AND_RUN-unset}" "$TMPDIR" "${ENSEMBLR_ORIGINAL_TMPDIR-unset}" "${LD_LIBRARY_PATH-unset}" >"$0.probe"
mv "$0.probe" "$0.launched"
"#,
    )
    .unwrap();
    std::fs::set_permissions(program, std::fs::Permissions::from_mode(0o700)).unwrap();
}

/// Checks the launch target, cleanup of inherited variables, and extraction mode.
#[tokio::test]
async fn linear_open_launches_the_platform_app() {
    let directory = tempfile::tempdir().unwrap();
    let socket = directory.path().join("linear.sock");
    let image = directory.path().join("Ensemblr App.AppImage");
    let mount = directory.path().join(".mount_Ensemblr");
    let extracted = directory.path().join("appimage_extracted_fixture");
    std::fs::create_dir(&mount).unwrap();
    let missing = directory.path().join("unresolved-appdir");
    let cases = if cfg!(target_os = "linux") {
        &[
            ("native", None, false, false, false),
            ("inherited", Some(mount.as_path()), false, false, false),
            ("missing", Some(missing.as_path()), false, false, false),
            ("no-appdir", None, false, false, false),
            ("mounted", Some(mount.as_path()), true, false, false),
            ("shown", Some(mount.as_path()), true, true, false),
            ("extracted", Some(extracted.as_path()), true, false, true),
        ][..]
    } else {
        &[
            ("native", None, false, false, false),
            ("native-shown", None, false, true, false),
            ("inherited", Some(mount.as_path()), false, false, false),
        ][..]
    };
    for &(name, appdir, use_image, shown, unpack) in cases {
        let bin = match name {
            "mounted" | "shown" => mount.join("usr/bin"),
            "extracted" => extracted.join("usr/bin"),
            _ => directory.path().join(name),
        };
        std::fs::create_dir_all(&bin).unwrap();
        let cli = bin.join("ensemblr");
        if !cli.exists() {
            stage_cli(&cli);
        }
        let sibling = bin.join("ensemblr-app");
        launch_probe(&sibling);
        launch_probe(&image);

        let listener = UnixListener::bind(&socket).unwrap();
        let server = tokio::spawn(linear_request(
            listener,
            Outcome::Ok(Response::Integrations(
                IntegrationsResponse::LinearIssueOpened {
                    workspace: "0192f2a0-7c1e-7d3a-9b4e-ffffffffffff".parse().unwrap(),
                    created: true,
                    shown,
                },
            )),
        ));
        let mut command = Command::new(&cli);
        command
            .arg("--socket")
            .arg(&socket)
            .args(["linear", "open", "--issue", "TSC-1"])
            .env_remove("LINEAR_WORK_DIR")
            .env_remove("APPDIR")
            .env_remove("APPIMAGE")
            .env_remove("APPIMAGE_EXTRACT_AND_RUN")
            .env_remove("NO_CLEANUP")
            .env_remove("ENSEMBLR_ORIGINAL_TMPDIR")
            .env("TMPDIR", directory.path())
            .env("LD_LIBRARY_PATH", &missing)
            .kill_on_drop(true);
        let inherited_appimage = use_image || appdir.is_some() || name == "no-appdir";
        if inherited_appimage {
            command.env("APPIMAGE", &image).env("NO_CLEANUP", "1");
        }
        if name == "inherited" {
            command.env("APPIMAGE_EXTRACT_AND_RUN", "1");
        }
        if let Some(appdir) = appdir {
            command.env("APPDIR", appdir);
        }
        let output = timeout(PATIENCE, command.output()).await.unwrap().unwrap();
        assert_eq!(output.status.code(), Some(0), "{name}: {}", stderr(&output));
        server.await.unwrap();
        std::fs::remove_file(&socket).unwrap();

        let image_marker = image.with_file_name("Ensemblr App.AppImage.launched");
        let sibling_marker = sibling.with_file_name("ensemblr-app.launched");
        if cfg!(target_os = "linux") && shown {
            tokio::time::sleep(Duration::from_millis(200)).await;
            assert!(!image_marker.try_exists().unwrap(), "{name}: image ran");
            assert!(!sibling_marker.try_exists().unwrap(), "{name}: sibling ran");
            continue;
        }
        let (expected, unexpected) = if use_image {
            (image_marker, sibling_marker)
        } else {
            (sibling_marker, image_marker)
        };
        let report = read_launch_probe(&expected, &unexpected).await;
        assert_launch_environment(&report, directory.path(), &extracted, unpack);
        let library_path = report.lines().nth(7).unwrap();
        if cfg!(target_os = "linux") && inherited_appimage {
            assert_eq!(library_path, "unset");
        } else {
            assert_eq!(Path::new(library_path), missing);
        }
        std::fs::remove_file(expected).unwrap();
    }
}

/// Reads the probe at `expected` and verifies the other destination `unexpected` never ran.
async fn read_launch_probe(expected: &Path, unexpected: &Path) -> String {
    let report = timeout(PATIENCE, async {
        loop {
            match std::fs::read_to_string(expected) {
                Ok(report) => return report,
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => (),
                Err(error) => panic!("reading {}: {error}", expected.display()),
            }
            assert!(
                !unexpected.try_exists().unwrap(),
                "{} ran",
                unexpected.display()
            );
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    })
    .await
    .unwrap();
    assert!(
        !unexpected.try_exists().unwrap(),
        "{} ran",
        unexpected.display()
    );
    report
}

/// Checks the launch `report` for no arguments or inherited runtime variables.
/// When `unpack` is requested, checks for a private directory under `caller`
/// and outside the previous `extracted` directory.
fn assert_launch_environment(report: &str, caller: &Path, extracted: &Path, unpack: bool) {
    let fields = report.lines().collect::<Vec<_>>();
    let extraction_flag = if unpack { "1" } else { "unset" };
    assert_eq!(
        &fields[..5],
        &["0", "unset", "unset", "unset", extraction_flag]
    );
    let tmpdir = Path::new(fields[5]);
    if unpack {
        use std::os::unix::fs::PermissionsExt as _;
        assert_eq!(
            tmpdir.parent(),
            Some(caller.canonicalize().unwrap().as_path())
        );
        assert!(!tmpdir.starts_with(extracted));
        assert_eq!(
            tmpdir.metadata().unwrap().permissions().mode() & 0o777,
            0o700
        );
        assert_eq!(Path::new(fields[6]), caller);
    } else {
        assert_eq!(tmpdir, caller);
        assert_eq!(fields[6], "unset");
    }
}

/// Checks setup recheck waits for a delayed failed sign-in while old passing evidence remains visible.
#[tokio::test]
async fn setup_recheck_waits_for_retained_forge_evidence_to_be_replaced() {
    use std::fs;
    use std::os::unix::fs::PermissionsExt as _;

    use ensemblr_client::{Client, settings::Followed};
    use ensemblr_core::setup::{CheckId, CheckState, SetupReport};

    let directory = tempfile::tempdir().unwrap();
    let gh = directory.path().join("gh");
    fs::write(
        &gh,
        r#"#!/bin/sh
here="$(dirname "$0")"
case "$1" in
--version) echo 'gh version 2.62.0' ;;
config) echo https ;;
auth)
    if [ -f "$here/recheck" ]; then
        touch "$here/auth-waiting"
        while [ ! -f "$here/release" ]; do sleep 0.01; done
        exit 1
    fi
    echo 'Logged in to github.com account octocat' ;;
esac
"#,
    )
    .unwrap();
    fs::set_permissions(&gh, fs::Permissions::from_mode(0o755)).unwrap();
    let daemon = Daemon::start(Config {
        gh,
        glab: directory.path().join("missing-glab"),
        harnesses: false,
        ..Config::new(Places::under(&directory.path().join("places")))
    })
    .await
    .unwrap();
    let client = Client::connect(daemon.socket(), "CLI recheck test")
        .await
        .unwrap();
    let mut subscription = client.subscribe_setup().await.unwrap();
    timeout(PATIENCE, async {
        let mut report = subscription.start().clone();
        while !report
            .checks
            .iter()
            .any(|check| check.id == CheckId::GhSignedIn && check.state == CheckState::Passed)
        {
            match subscription.next().await.unwrap() {
                Followed::Changed(now) | Followed::Resubscribed(now) => report = now,
                Followed::Disconnected => panic!("recheck test disconnected"),
            }
        }
    })
    .await
    .unwrap();
    fs::write(directory.path().join("recheck"), "").unwrap();
    let release = async {
        timeout(PATIENCE, async {
            while !directory.path().join("auth-waiting").exists() {
                tokio::time::sleep(Duration::from_millis(10)).await;
            }
        })
        .await
        .unwrap();
        tokio::time::sleep(Duration::from_millis(300)).await;
        fs::write(directory.path().join("release"), "").unwrap();
    };
    let (output, ()) = tokio::join!(
        ensemblr(daemon.socket(), &["setup", "--recheck", "--json"]),
        release
    );
    assert!(output.status.success(), "{}", stderr(&output));
    let report: SetupReport = serde_json::from_slice(&output.stdout).unwrap();
    assert!(
        report
            .checks
            .iter()
            .any(|check| check.id == CheckId::GhSignedIn
                && matches!(check.state, CheckState::Failed(_))),
        "{report:?}"
    );
    daemon.shutdown().await;
}

mod kaneo;
