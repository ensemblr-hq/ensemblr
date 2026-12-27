//! A daemon with one Project whose clone has a local bare repository as its
//! `origin`, the fake remote, and a second clone of it, the seed, from which
//! tests merge settings changes. Time is driven by an atomic the tests move.

use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicI64, Ordering};
use std::time::{Duration, Instant};

use ensemblr_client::Client;
use ensemblr_core::automation::declaration::{Action, Shown};
use ensemblr_core::paths::Places;
use ensemblr_core::{AutomationName, ProjectId};
use ensemblr_protocol::{
    AutomationFailure, AutomationList, AutomationRequest, AutomationResponse, AutomationRunView,
    AutomationView, Failure, Request, Response, RunOutcome,
};
use tempfile::TempDir;

use crate::automation::{engine, handle, store};
use crate::config::Config;
pub(super) use crate::git::read::tests::git;
use crate::ops;
use crate::shared::Shared;

/// The time every test starts at, in milliseconds since the Unix epoch.
pub(super) const T0: i64 = 1_000_000_000_000;

/// One minute, the shortest `every`.
pub(super) const MINUTE: i64 = 60_000;

/// How long a test waits for a run to end.
const PATIENCE: Duration = Duration::from_secs(30);

/// Lets a test point a remote at a program that never answers, git's `ext`
/// transport, which is off by default.
const EXT_ENV: [(&str, &str); 3] = [
    ("GIT_CONFIG_COUNT", "1"),
    ("GIT_CONFIG_KEY_0", "protocol.ext.allow"),
    ("GIT_CONFIG_VALUE_0", "always"),
];

/// The daemon, its Project and the fake remote.
pub(super) struct Fixture {
    pub(super) temp: TempDir,
    pub(super) shared: Arc<Shared>,
    pub(super) project: ProjectId,
    pub(super) clock: Arc<AtomicI64>,
}

/// The daemons of `a` and `b` join a Fleet and each takes the other's list, as
/// an app does.
pub(super) async fn pair(a: &Client, b: &Client) {
    a.fleet_join().await.unwrap();
    b.fleet_join().await.unwrap();
    let from_a = a.fleet_view().await.unwrap().list;
    let from_b = b.fleet_view().await.unwrap().list;
    a.fleet_merge(from_b).await.unwrap();
    b.fleet_merge(from_a).await.unwrap();
}

/// A settings file with one automation, `job`, every minute, running
/// `command`.
pub(super) fn one(command: &str) -> String {
    settings(&[("job", "1m", command, "30s")])
}

/// Lets a spawned task run until it waits for something.
pub(super) async fn settle() {
    tokio::time::sleep(Duration::from_millis(300)).await;
}

/// A settings file declaring `blocks`, each `(name, every, command, timeout)`.
pub(super) fn settings(blocks: &[(&str, &str, &str, &str)]) -> String {
    blocks
        .iter()
        .map(|(name, every, command, timeout)| {
            format!(
                "[automations.{name}]\nevery = \"{every}\"\ncommand = \"{command}\"\ntimeout = \"{timeout}\"\n"
            )
        })
        .collect::<Vec<_>>()
        .join("\n")
}

/// The automation `text` names.
pub(super) fn name(text: &str) -> AutomationName {
    AutomationName::new(text).unwrap()
}

impl Fixture {
    /// A Project whose remote's Base branch holds `settings`, added to a
    /// daemon whose clock stands at [`T0`].
    ///
    /// # Panics
    ///
    /// When the fake remote, the daemon or the Project can't be made.
    pub(super) async fn new(settings: &str) -> Self {
        Self::with_git(settings, false).await
    }

    /// [`Self::new`], with git run through a wrapper when `slow_lookups`: while
    /// a file named `hang-lookups` is in the test's folder, its `symbolic-ref`
    /// and `rev-parse` never answer.
    ///
    /// # Panics
    ///
    /// When the fake remote, the wrapper, the daemon or the Project can't be
    /// made.
    ///
    /// `settings` is the text of its checkout's settings file.
    pub(super) async fn with_git(settings: &str, slow_lookups: bool) -> Self {
        Self::configured(settings, slow_lookups, |_, config| config).await
    }

    /// [`Self::with_git`], with the daemon's configuration as `adjust` leaves
    /// it, given the test's folder.
    ///
    /// # Panics
    ///
    /// When the fake remote, the wrapper, the daemon or the Project can't be
    /// made.
    pub(super) async fn configured(
        settings: &str,
        slow_lookups: bool,
        adjust: impl FnOnce(&Path, Config) -> Config,
    ) -> Self {
        let temp = tempfile::tempdir().unwrap();
        let config = adjust(temp.path(), Self::config(temp.path(), slow_lookups));
        let shared = Shared::open(config).unwrap();
        Self::on(temp, shared, settings).await
    }

    /// The configuration of a daemon in `top`, with git run through the
    /// wrapper of [`Self::with_git`] when `slow_lookups`.
    ///
    /// # Panics
    ///
    /// When the wrapper can't be made.
    pub(super) fn config(top: &Path, slow_lookups: bool) -> Config {
        let wrapper = top.join("git-wrapper.sh");
        std::fs::write(
            &wrapper,
            format!(
                "#!/bin/sh\nif [ -e '{}/hang-lookups' ]; then\n  case \"$1\" in symbolic-ref|rev-parse) exec sleep 60;; esac\nfi\nexec git \"$@\"\n",
                top.display()
            ),
        )
        .unwrap();
        std::fs::set_permissions(
            &wrapper,
            std::os::unix::fs::PermissionsExt::from_mode(0o755),
        )
        .unwrap();
        Config {
            gh: top.join("no-gh"),
            git: if slow_lookups {
                wrapper
            } else {
                PathBuf::from("git")
            },
            git_env: crate::GIT_ENV
                .iter()
                .chain(EXT_ENV.iter())
                .map(|(key, value)| (OsString::from(key), OsString::from(value)))
                .collect(),
            harnesses: false,
            survey_patience: crate::PATIENCE,
            ..Config::new(Places::under(&top.join("dirs"))).without_file_watching()
        }
    }

    /// A Project on the open daemon `shared`, whose folder is `temp`, with its
    /// remote's Base branch holding `settings` and the clock at [`T0`].
    ///
    /// # Panics
    ///
    /// When the fake remote or the Project can't be made.
    pub(super) async fn on(temp: TempDir, shared: Arc<Shared>, settings: &str) -> Self {
        let top = temp.path();
        make_repo(top, "", settings);
        let clock = Arc::new(AtomicI64::new(T0));
        let driven = Arc::clone(&clock);
        shared
            .automations
            .set_clock(move || driven.load(Ordering::SeqCst));
        let added = ops::handle(
            &shared,
            Request::AddProject {
                path: top.join("repo"),
            },
        )
        .await;
        let Ok(Response::Project { project }) = added else {
            panic!("no Project: {added:?}");
        };
        Self {
            temp,
            shared,
            project: project.id,
            clock,
        }
    }

    /// Adds a second Project, with its own fake remote, whose Base branch
    /// holds `settings`; `tag` names its folders.
    pub(super) async fn add_project(&self, tag: &str, settings: &str) -> ProjectId {
        make_repo(self.temp.path(), tag, settings);
        let added = ops::handle(
            &self.shared,
            Request::AddProject {
                path: self.temp.path().join(format!("repo{tag}")),
            },
        )
        .await;
        let Ok(Response::Project { project }) = added else {
            panic!("no Project: {added:?}");
        };
        project.id
    }

    /// Points the clone `tag` names at a remote that never answers.
    pub(super) fn hang_remote(&self, tag: &str) {
        let script = self.temp.path().join("hang.sh");
        std::fs::write(&script, "#!/bin/sh\nsleep 30\n").unwrap();
        std::fs::set_permissions(&script, std::os::unix::fs::PermissionsExt::from_mode(0o755))
            .unwrap();
        let url = format!("ext::{}", script.display());
        git(
            &self.temp.path().join(format!("repo{tag}")),
            &["remote", "set-url", "origin", &url],
        );
    }

    /// Points the user's clone at a remote that makes the file `fetching` in
    /// the test's folder, waits for the file `fail` there and then fails.
    ///
    /// # Returns
    ///
    /// The two files.
    pub(super) fn block_remote(&self) -> (PathBuf, PathBuf) {
        let top = self.temp.path();
        let (script, fetching, fail) =
            (top.join("block.sh"), top.join("fetching"), top.join("fail"));
        let text = format!(
            "#!/bin/sh\ntouch {}\nwhile [ ! -e {} ]; do sleep 0.05; done\nexit 1\n",
            fetching.display(),
            fail.display()
        );
        std::fs::write(&script, text).unwrap();
        std::fs::set_permissions(&script, std::os::unix::fs::PermissionsExt::from_mode(0o755))
            .unwrap();
        let url = format!("ext::{}", script.display());
        git(
            &self.users_checkout(),
            &["remote", "set-url", "origin", &url],
        );
        (fetching, fail)
    }

    /// The fake remote.
    pub(super) fn remote(&self) -> PathBuf {
        self.temp.path().join("remote.git")
    }

    /// The user's own checkout of the Project.
    pub(super) fn users_checkout(&self) -> PathBuf {
        self.temp.path().join("repo")
    }

    /// The automation checkout.
    pub(super) fn checkout(&self) -> PathBuf {
        crate::automation::places::checkout_dir(&self.shared.config.places, self.project)
    }

    /// Merges `settings` into the remote's Base branch.
    pub(super) fn merge(&self, settings: &str) {
        let seed = self.temp.path().join("seed");
        write_settings(&seed, settings);
        git(&seed, &["commit", "--quiet", "--all", "--message", "merge"]);
        git(&seed, &["push", "--quiet", "origin", "main"]);
    }

    /// Merges `bytes`, which need not be text, into the remote's settings file.
    ///
    /// # Panics
    ///
    /// When the seed clone can't be written, committed or pushed.
    pub(super) fn merge_bytes(&self, bytes: &[u8]) {
        let seed = self.temp.path().join("seed");
        std::fs::write(seed.join(".ensemblr").join("settings.toml"), bytes).unwrap();
        git(&seed, &["commit", "--quiet", "--all", "--message", "merge"]);
        git(&seed, &["push", "--quiet", "origin", "main"]);
    }

    /// Makes git's ref lookups never answer; the fixture needs
    /// [`Self::with_git`] with its wrapper.
    ///
    /// # Panics
    ///
    /// When the marker file can't be written.
    pub(super) fn hang_lookups(&self) {
        std::fs::write(self.temp.path().join("hang-lookups"), "").unwrap();
    }

    /// Moves the clock to `now`.
    pub(super) fn at(&self, now: i64) {
        self.clock.store(now, Ordering::SeqCst);
    }

    /// Answers `request` as the socket would.
    pub(super) async fn request(
        &self,
        request: AutomationRequest,
    ) -> Result<AutomationResponse, AutomationFailure> {
        match handle(&self.shared, request).await {
            Ok(Response::Automation(answer)) => Ok(answer),
            Err(Failure::Automation(failure)) => Err(failure),
            other => panic!("unexpected answer: {other:?}"),
        }
    }

    /// Lists the Project's automations.
    pub(super) async fn list(&self) -> AutomationList {
        let Ok(AutomationResponse::Listed(list)) = self
            .request(AutomationRequest::List {
                project: self.project,
            })
            .await
        else {
            panic!("no list");
        };
        list
    }

    /// Asks the daemon to fetch the checkout, then lists.
    pub(super) async fn refresh(&self) -> AutomationList {
        let Ok(AutomationResponse::Listed(list)) = self
            .request(AutomationRequest::Refresh {
                project: self.project,
            })
            .await
        else {
            panic!("no list");
        };
        list
    }

    /// One automation as listed.
    pub(super) async fn view(&self, automation: &str) -> AutomationView {
        self.list()
            .await
            .automations
            .into_iter()
            .find(|view| view.name == name(automation))
            .unwrap_or_else(|| panic!("{automation} isn't listed"))
    }

    /// Turns `automation` on, showing the user `command`.
    pub(super) async fn enable(
        &self,
        automation: &str,
        command: &str,
    ) -> Result<AutomationResponse, AutomationFailure> {
        self.request(AutomationRequest::Enable {
            project: self.project,
            automation: name(automation),
            shown: Shown::Command {
                command: command.to_owned(),
            },
        })
        .await
    }

    /// Turns `automation` on with what the checkout declares and the links in
    /// effect.
    pub(super) async fn enable_declared(&self, automation: &str) {
        let list = self.refresh().await;
        let shown = list.shown_of(&self.view(automation).await.action);
        self.request(AutomationRequest::Enable {
            project: self.project,
            automation: name(automation),
            shown,
        })
        .await
        .unwrap();
    }

    /// Asks for a run of `automation` now.
    pub(super) async fn run_now(
        &self,
        automation: &str,
    ) -> Result<AutomationResponse, AutomationFailure> {
        self.request(AutomationRequest::RunNow {
            project: self.project,
            automation: name(automation),
        })
        .await
    }

    /// One engine tick at `now`, which the clock moves to as well.
    pub(super) async fn tick(&self, now: i64) {
        self.at(now);
        engine::tick_once(&self.shared, now).await;
    }

    /// `automation`'s newest run.
    pub(super) fn latest(&self, automation: &str) -> Option<AutomationRunView> {
        store::latest(&self.shared.state.store(), self.project)
            .unwrap()
            .remove(&name(automation))
    }

    /// How many rows `table` holds, whatever Project they belong to.
    ///
    /// # Panics
    ///
    /// When the query fails, such as a missing table.
    pub(super) fn rows(&self, table: &str) -> i64 {
        self.shared
            .state
            .store()
            .read(|connection| {
                Ok(
                    connection.query_row(&format!("SELECT count(*) FROM {table}"), [], |row| {
                        row.get(0)
                    })?,
                )
            })
            .unwrap()
    }

    /// How many runs of `automation` the store holds.
    pub(super) fn runs(&self, automation: &str) -> i64 {
        self.shared
            .state
            .store()
            .read(|connection| {
                Ok(connection.query_row(
                    "SELECT count(*) FROM automation_runs WHERE project = ?1 AND automation = ?2",
                    rusqlite::params![self.project.to_string(), automation],
                    |row| row.get(0),
                )?)
            })
            .unwrap()
    }

    /// Waits until `automation`'s newest run is over and returns it.
    ///
    /// # Panics
    ///
    /// When the run hasn't ended after [`PATIENCE`], or the store can't be read.
    pub(super) async fn wait_ended(&self, automation: &str) -> AutomationRunView {
        let deadline = Instant::now() + PATIENCE;
        loop {
            if let Some(run) = self.latest(automation)
                && run.outcome.ended()
            {
                return run;
            }
            assert!(Instant::now() < deadline, "{automation}'s run never ended");
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
    }

    /// Waits until `automation`'s newest run is running.
    ///
    /// # Panics
    ///
    /// When it isn't after 40 seconds.
    pub(super) async fn wait_running(&self, automation: &str) {
        let deadline = Instant::now() + Duration::from_secs(40);
        while !matches!(
            self.latest(automation).map(|run| run.outcome),
            Some(RunOutcome::Running)
        ) {
            assert!(
                Instant::now() < deadline,
                "the run never started: {:?}",
                self.latest(automation)
            );
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
    }

    /// The text of `automation`'s newest run's log.
    pub(super) async fn log_text(&self, automation: &str) -> String {
        let Ok(AutomationResponse::Log { text, .. }) = self
            .request(AutomationRequest::Logs {
                project: self.project,
                automation: name(automation),
                run: None,
            })
            .await
        else {
            panic!("no log");
        };
        text
    }
}

impl Drop for Fixture {
    /// Closes the daemon the fixture holds.
    fn drop(&mut self) {
        self.shared.close();
    }
}

/// Makes the fake remote `remote<tag>.git`, seeds it with `settings` and
/// clones it as `repo<tag>`, the user's checkout.
fn make_repo(top: &Path, tag: &str, settings: &str) {
    let remote = top.join(format!("remote{tag}.git"));
    let seed = top.join(format!("seed{tag}"));
    std::fs::create_dir_all(&remote).unwrap();
    std::fs::create_dir_all(&seed).unwrap();
    git(
        &remote,
        &["init", "--bare", "--quiet", "--initial-branch", "main"],
    );
    git(&seed, &["init", "--quiet", "--initial-branch", "main"]);
    git(
        &seed,
        &["remote", "add", "origin", remote.to_str().unwrap()],
    );
    write_settings(&seed, settings);
    git(&seed, &["add", "."]);
    git(&seed, &["commit", "--quiet", "--message", "first"]);
    git(&seed, &["push", "--quiet", "origin", "main"]);
    git(
        top,
        &[
            "clone",
            "--quiet",
            remote.to_str().unwrap(),
            &format!("repo{tag}"),
        ],
    );
}

/// Writes `settings` to the settings file of the repository at `dir`.
fn write_settings(dir: &Path, settings: &str) {
    let folder = dir.join(".ensemblr");
    std::fs::create_dir_all(&folder).unwrap();
    std::fs::write(folder.join("settings.toml"), settings).unwrap();
}

/// The command `view` declares; panics on a pickup.
pub(super) fn command_of(view: &AutomationView) -> &str {
    match &view.action {
        Action::Command { command, .. } => command,
        Action::Pickup { .. } => panic!("{} is a pickup", view.name),
    }
}
