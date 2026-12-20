//! Both sides of the Ensemblr Bridge, through the two daemon processes'
//! public boundaries. The test has no dependency on an Ensemblr app crate.
#![expect(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "a broken process fixture should fail where its assumption broke"
)]

#[allow(
    dead_code,
    reason = "each integration-test binary uses a different part of support"
)]
mod support;

use std::ffi::{OsStr, OsString};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Output, Stdio};
use std::time::{Duration, Instant};

use concierge_client::{Client, ConnectorChangeSpec, ConnectorScope, TaskStatus, Update};
use concierge_core::{ApprovalMode, ConnectorSetting, TaskId};
use concierge_protocol::EnsemblrState;
use ensemblr_bridge::ControlFile;
use ensemblr_bridge::ops::GRACE_MS;
use serde_json::{Value, json};
use support::{Fake, Gate, HANDSHAKE, Harness, PATIENCE, updates_until};
use tempfile::TempDir;
use tokio::time::{sleep, timeout};

const INIT: &str =
    "> {\"type\":\"system\",\"subtype\":\"init\",\"session_id\":\"{{session_id}}\"}\n";
const ANSWER: &str = "> {\"type\":\"assistant\",\"message\":{\"id\":\"m1\",\"content\":[{\"type\":\"text\",\"text\":\"Hello\"}]},\"session_id\":\"{{session_id}}\",\"parent_tool_use_id\":null}\n";
const RESULT: &str = "> {\"type\":\"result\",\"subtype\":\"success\",\"is_error\":false,\"result\":\"Hello\",\"session_id\":\"{{session_id}}\"}\n";

struct Binaries {
    daemon: PathBuf,
    cli: PathBuf,
}

struct ProcessFixture {
    _directory: TempDir,
    root: PathBuf,
    home: PathBuf,
    scripts: PathBuf,
    dirs: PathBuf,
    binaries: Binaries,
    daemon: Child,
}

impl ProcessFixture {
    fn start() -> Self {
        let directory = tempfile::tempdir().unwrap();
        let root = directory.path().to_owned();
        let home = root.join("home");
        let scripts = root.join("scripts");
        let dirs = root.join("e");
        for path in [&home, &scripts, &dirs] {
            fs::create_dir(path).unwrap();
            assert!(path.starts_with(&root));
        }
        write_scripts(&scripts);
        let binaries = binaries();
        let mut command = clean_command(&binaries.daemon, &home);
        ensemblr_environment(&mut command, &dirs, &scripts);
        let daemon = command
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .unwrap();
        Self {
            _directory: directory,
            root,
            home,
            scripts,
            dirs,
            binaries,
            daemon,
        }
    }

    fn control_file(&self) -> PathBuf {
        let path = self.dirs.join("run/control.json");
        assert!(path.starts_with(&self.root));
        path
    }

    fn cli(&self, arguments: &[&OsStr]) -> Output {
        let mut command = clean_command(&self.binaries.cli, &self.home);
        ensemblr_environment(&mut command, &self.dirs, &self.scripts);
        command.args(arguments).output().unwrap()
    }

    async fn wait_for_control(&self) -> ControlFile {
        let path = self.control_file();
        timeout(PATIENCE, async {
            loop {
                if let Ok(bytes) = fs::read(&path)
                    && let Ok(file) = ControlFile::parse(&bytes)
                {
                    return file;
                }
                sleep(Duration::from_millis(20)).await;
            }
        })
        .await
        .expect("Ensemblr's private control file")
    }

    fn stop(&mut self) {
        let stopped = self.cli(&[OsStr::new("daemon"), OsStr::new("stop")]);
        assert!(stopped.status.success(), "{}", output(&stopped));
        let status = self.daemon.wait().unwrap();
        assert!(status.success(), "{status:?}");
    }
}

impl Drop for ProcessFixture {
    fn drop(&mut self) {
        let _killed = self.daemon.kill();
        let _waited = self.daemon.wait();
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn both_daemons_supervise_a_workspace_and_deliver_an_agent_message() {
    let mut ensemblr = ProcessFixture::start();
    let control = ensemblr.wait_for_control().await;
    let gate = Gate::new();
    let scenario = format!("{HANDSHAKE}<\n{INIT}{}{ANSWER}{RESULT}", gate.wait());
    // Full access keeps the linked clone read-only in the sandbox
    // (ADR 0187), so the Task needs the stand-in.
    let mut concierge = Harness::with(&Fake {
        scenario: &scenario,
        ensemblr: Some(&ensemblr.control_file()),
        sandbox: true,
        ..Fake::default()
    });
    let client = concierge.client().await;
    bridge_running(&client).await;
    add_project(&ensemblr);
    let task = linked_task(&client).await;
    let mut task_updates = client.subscribe_task(task).await.unwrap();
    client
        .send_message(task, "Supervise Ensemblr", Vec::new())
        .await
        .unwrap();
    if task_updates.state().task.status != TaskStatus::Working {
        updates_until(&mut task_updates, |update| {
            matches!(
                update,
                Update::Status {
                    status: TaskStatus::Working
                }
            )
        })
        .await;
    }
    let mcp = format!("{}/mcp", control.url);
    let token = timeout(PATIENCE, async {
        loop {
            if let Some(token) = concierge
                .ensemblr_tokens()
                .last()
                .filter(|token| token.as_str() != "unset")
                .filter(|_| {
                    concierge
                        .invocations()
                        .last()
                        .is_some_and(|invocation| invocation.contains(&mcp))
                })
            {
                return token.clone();
            }
            sleep(Duration::from_millis(20)).await;
        }
    })
    .await
    .expect("the Task's Ensemblr token and MCP server");

    let workspace = create_workspace(&mcp, &token);
    prove_agent_round_trip(&mcp, &token, &workspace).await;

    client.set_ensemblr_task(Some(task)).await.unwrap();
    let second = start_when_ready(&mcp, &token, &workspace, "bridge-message").await;
    let second_id = second["agentSessionId"].as_str().unwrap().to_owned();
    updates_until(&mut task_updates, |update| {
        matches!(update, Update::HeldChanged { held } if held.iter().any(|message| {
            message.text.contains("Both daemons reached Concierge")
        }))
    })
    .await;
    assert_eq!(client.restart_daemon(false).await.unwrap(), 1);
    client.cancel_daemon_restart().await.unwrap();
    wait_for_tool_result(&ensemblr, &second_id).await;
    call(
        &mcp,
        &token,
        "ensemblr_wait_for_agents",
        &json!({"targets": [second_id], "mode": "all", "timeoutMs": 20_000}),
    )
    .unwrap();

    // The script's second turn starts only once Concierge has stopped and
    // its last poll's grace has run out, however long the stop took.
    concierge.stop().await;
    sleep(Duration::from_millis(GRACE_MS + 1_000)).await;
    let sent = ensemblr.cli(&[
        OsStr::new("session"),
        OsStr::new("send"),
        OsStr::new(&second_id),
        OsStr::new("Tell Concierge it stopped."),
        OsStr::new("--wait"),
    ]);
    assert!(sent.status.success(), "{}", output(&sent));
    let log = ensemblr.cli(&[
        OsStr::new("session"),
        OsStr::new("log"),
        OsStr::new(&second_id),
        OsStr::new("--json"),
    ]);
    assert!(log.status.success(), "{}", output(&log));
    let log = String::from_utf8(log.stdout).unwrap();
    assert!(log.contains("notification"), "{log}");
    assert!(!log.contains("not-found"), "{log}");
    assert!(!log.contains("No Concierge"), "{log}");
    ensemblr.stop();
}

async fn wait_for_tool_result(ensemblr: &ProcessFixture, session: &str) {
    timeout(PATIENCE, async {
        loop {
            let log = ensemblr.cli(&[
                OsStr::new("session"),
                OsStr::new("log"),
                OsStr::new(session),
                OsStr::new("--json"),
            ]);
            assert!(log.status.success(), "{}", output(&log));
            let page: Value = serde_json::from_slice(&log.stdout).unwrap();
            let acknowledged = page["entries"].as_array().is_some_and(|entries| {
                entries
                    .iter()
                    .any(|entry| entry["kind"]["type"] == "tool_result")
            });
            if acknowledged {
                return;
            }
            sleep(Duration::from_millis(20)).await;
        }
    })
    .await
    .expect("Concierge to acknowledge the agent's message");
}

/// A Task with the Ensemblr Connector on, linked to Ensemblr's one Project.
async fn linked_task(client: &Client) -> TaskId {
    let linked = client.ensemblr_projects().await.unwrap();
    assert_eq!(linked.len(), 1, "{linked:?}");
    let task = client.create_task(ApprovalMode::Auto).await.unwrap().id;
    client
        .set_connectors(
            ConnectorScope::Task { task },
            false,
            vec![ConnectorChangeSpec {
                connector: Some("ensemblr".to_owned()),
                setting: Some(ConnectorSetting::Allowed),
            }],
        )
        .await
        .unwrap();
    client
        .set_task_ensemblr_projects(task, linked)
        .await
        .unwrap();
    task
}

/// Adds a Project to Ensemblr, which the Task links before it starts.
fn add_project(ensemblr: &ProcessFixture) {
    let repository = repository(&ensemblr.root);
    let added = ensemblr.cli(&[
        OsStr::new("project"),
        OsStr::new("add"),
        repository.as_os_str(),
        OsStr::new("--json"),
    ]);
    assert!(added.status.success(), "{}", output(&added));
}

/// Creates a Workspace in the one Project the Task's token reaches.
fn create_workspace(mcp: &str, token: &str) -> String {
    let projects = call(mcp, token, "ensemblr_list_projects", &json!({})).unwrap();
    let project = projects["projects"][0]["projectId"].as_str().unwrap();
    call(
        mcp,
        token,
        "ensemblr_create_workspace",
        &json!({"projectId": project, "name": "bridge-proof"}),
    )
    .unwrap()["workspaceId"]
        .as_str()
        .unwrap()
        .to_owned()
}

async fn prove_agent_round_trip(mcp: &str, token: &str, workspace: &str) {
    let first = start_when_ready(mcp, token, workspace, "e2e").await;
    let first_id = first["agentSessionId"].as_str().unwrap();
    call(
        mcp,
        token,
        "ensemblr_wait_for_agents",
        &json!({"targets": [first_id], "mode": "all", "timeoutMs": 20_000}),
    )
    .unwrap();
    let last = call(
        mcp,
        token,
        "ensemblr_get_last_message",
        &json!({"agentSessionId": first_id}),
    )
    .unwrap();
    assert_eq!(last["message"], "Done.");
}

async fn bridge_running(client: &Client) {
    timeout(PATIENCE, async {
        loop {
            let report = client.connectors(ConnectorScope::Defaults).await.unwrap();
            if report
                .ensemblr
                .is_some_and(|bridge| bridge.state == EnsemblrState::Running)
            {
                return;
            }
            sleep(Duration::from_millis(20)).await;
        }
    })
    .await
    .expect("Concierge to discover Ensemblr");
}

async fn start_when_ready(mcp: &str, token: &str, workspace: &str, script: &str) -> Value {
    let deadline = Instant::now() + PATIENCE;
    loop {
        let started = call(
            mcp,
            token,
            "ensemblr_start_conversation",
            &json!({
                "workspaceId": workspace,
                "prompt": "Run the integration script.",
                "model": format!("fake/{script}")
            }),
        );
        match started {
            Ok(started) => return started,
            Err(_) if Instant::now() < deadline => sleep(Duration::from_millis(20)).await,
            Err(error) => panic!("the Workspace never became ready: {error}"),
        }
    }
}

fn call(mcp: &str, token: &str, name: &str, arguments: &Value) -> Result<Value, String> {
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .proxy(None)
        .timeout_global(Some(PATIENCE))
        .build()
        .into();
    let authorization = format!("Bearer {token}");
    let body = json!({
        "jsonrpc": "2.0",
        "id": 1,
        "method": "tools/call",
        "params": {"name": name, "arguments": arguments}
    })
    .to_string();
    let mut response = agent
        .post(mcp)
        .header("Authorization", authorization.as_str())
        .header("Accept", "application/json")
        .header("Content-Type", "application/json")
        .send(body.as_bytes())
        .map_err(|error| error.to_string())?;
    if response.status().as_u16() != 200 {
        return Err(format!("HTTP {}", response.status()));
    }
    let response = response
        .body_mut()
        .with_config()
        .limit(1 << 20)
        .read_to_vec()
        .map_err(|error| error.to_string())?;
    let response: Value = serde_json::from_slice(&response).map_err(|error| error.to_string())?;
    let content = response["result"]["content"][0]["text"]
        .as_str()
        .ok_or_else(|| response.to_string())?;
    let value: Value = serde_json::from_str(content).map_err(|error| error.to_string())?;
    if response["result"]["isError"] == true {
        Err(value.to_string())
    } else {
        Ok(value)
    }
}

fn repository(root: &Path) -> PathBuf {
    let repository = root.join("repository");
    fs::create_dir(&repository).unwrap();
    fs::write(repository.join("README.md"), "# Bridge proof\n").unwrap();
    for arguments in [
        vec!["init", "--initial-branch=main"],
        vec!["config", "user.name", "Bridge Test"],
        vec!["config", "user.email", "bridge@example.invalid"],
        vec!["add", "README.md"],
        vec!["commit", "-m", "test fixture"],
    ] {
        let mut command = clean_command(OsStr::new("git"), &root.join("home"));
        let output = command
            .current_dir(&repository)
            .args(arguments)
            .output()
            .unwrap();
        assert!(output.status.success(), "{}", self::output(&output));
    }
    assert!(repository.starts_with(root));
    repository
}

fn write_scripts(scripts: &Path) {
    fs::write(
        scripts.join("e2e.jsonl"),
        concat!(
            "{\"step\":\"script\",\"name\":\"e2e\",\"version\":1}\n",
            "{\"step\":\"text\",\"literal\":\"Done.\"}\n",
            "{\"step\":\"end\"}\n"
        ),
    )
    .unwrap();
    // Two turns: the first while Concierge runs, the second after it stopped.
    fs::write(
        scripts.join("bridge-message.jsonl"),
        concat!(
            "{\"step\":\"script\",\"name\":\"bridge-message\",\"version\":1}\n",
            "{\"step\":\"tool\",\"name\":\"mcp__ensemblr__ensemblr_message_concierge\",",
            "\"input\":{\"reason\":\"done\",\"message\":\"Both daemons reached Concierge\"},",
            "\"result\":\"scripted\"}\n",
            "{\"step\":\"end\"}\n",
            "{\"step\":\"tool\",\"name\":\"mcp__ensemblr__ensemblr_message_concierge\",",
            "\"input\":{\"reason\":\"done\",\"message\":\"Concierge has stopped\"},",
            "\"result\":\"scripted\"}\n",
            "{\"step\":\"text\",\"literal\":\"Bridge script finished.\"}\n",
            "{\"step\":\"end\"}\n"
        ),
    )
    .unwrap();
}

fn clean_command(program: impl AsRef<OsStr>, home: &Path) -> Command {
    let mut command = Command::new(program);
    command.env_clear().env("HOME", home).env(
        "PATH",
        std::env::var_os("PATH").unwrap_or_else(|| OsString::from("/usr/bin:/bin")),
    );
    command
}

fn ensemblr_environment(command: &mut Command, dirs: &Path, scripts: &Path) {
    command
        .env("ENSEMBLR_DIRS", dirs)
        .env("ENSEMBLR_FAKE_HARNESS", "1")
        .env("ENSEMBLR_FAKE_SCRIPTS", scripts);
}

fn binaries() -> Binaries {
    let directory = match std::env::var_os("CONCIERGE_TEST_ENSEMBLR_BIN") {
        Some(configured) => {
            let configured = PathBuf::from(configured);
            if configured.is_dir() {
                configured
            } else {
                configured
                    .parent()
                    .expect("CONCIERGE_TEST_ENSEMBLR_BIN to have a parent")
                    .to_owned()
            }
        }
        None => std::env::current_exe()
            .unwrap()
            .parent()
            .and_then(Path::parent)
            .expect("the test executable below target/<profile>/deps")
            .to_owned(),
    };
    let binaries = Binaries {
        daemon: directory.join("ensemblr-daemon"),
        cli: directory.join("ensemblr"),
    };
    assert!(
        binaries.daemon.is_file() && binaries.cli.is_file(),
        "build ensemblr-daemon first; `just test` does"
    );
    binaries
}

fn output(output: &Output) -> String {
    format!(
        "stdout:\n{}\nstderr:\n{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    )
}
