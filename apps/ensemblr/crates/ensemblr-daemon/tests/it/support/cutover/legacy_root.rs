//! A synthetic Ensemblr 0.2 root. It creates only temporary paths and never
//! reads an existing installation or database.

use std::collections::BTreeMap;
use std::ffi::{OsStr, OsString};
use std::fs::{self, File, OpenOptions};
use std::io::{self, Write as _};
#[cfg(target_os = "linux")]
use std::os::unix::ffi::OsStringExt as _;
use std::os::unix::fs::{PermissionsExt as _, symlink};
use std::path::{Path, PathBuf};
#[cfg(target_os = "linux")]
use std::process::{Child, Stdio};
use std::process::{Command, Output};

use tempfile::TempDir;

use super::manifest::Manifest;

const SETTINGS: &str =
    include_str!("../../../../../ensemblr-core/tests/fixtures/ensemblr-0.2.settings.toml");
const GIT_DATE: &str = "2026-10-27T00:00:00Z";
const CLAUDE_ID: &str = "0192f2a0-7c1e-7d3a-9b4e-1f2a3b4c5d6e";
const CODEX_ID: &str = "0192f2a0-7c1e-7d3a-9b4e-1f2a3b4c5d6f";
const PI_ID: &str = "0192f2a0-7c1e-7d3a-9b4e-1f2a3b4c5d70";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ConfigCase {
    Valid,
    Malformed,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum WorkspaceShape {
    Linked,
    ArchivedSentinel,
    Broken,
    DuplicateBranch,
    UnsafeSymlink,
    #[cfg(target_os = "linux")]
    NonUtf8Path,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct WorkspaceFact {
    pub(crate) label: &'static str,
    pub(crate) path: PathBuf,
    pub(crate) branch: Option<OsString>,
    pub(crate) shape: WorkspaceShape,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct HarnessSessions {
    pub(crate) claude_home: PathBuf,
    pub(crate) claude: PathBuf,
    pub(crate) codex_home: PathBuf,
    pub(crate) codex: PathBuf,
    pub(crate) pi_home: PathBuf,
    pub(crate) pi: PathBuf,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct FixturePlaces {
    pub(crate) home: PathBuf,
    pub(crate) root: PathBuf,
    pub(crate) config_dir: PathBuf,
    pub(crate) data_dir: PathBuf,
    pub(crate) runtime_dir: PathBuf,
    pub(crate) daemon_dirs: PathBuf,
}

#[derive(Debug)]
pub(crate) struct LegacyRoot {
    temp: TempDir,
    legacy_database: File,
    pub(crate) places: FixturePlaces,
    pub(crate) config: PathBuf,
    pub(crate) valid_config: PathBuf,
    pub(crate) malformed_config: PathBuf,
    pub(crate) legacy_database_path: PathBuf,
    pub(crate) electron_dir: PathBuf,
    #[cfg_attr(
        not(target_os = "linux"),
        expect(dead_code, reason = "only the Linux cutover tests read the lock")
    )]
    pub(crate) singleton_lock: PathBuf,
    pub(crate) outside_guard: PathBuf,
    pub(crate) repositories: Vec<PathBuf>,
    pub(crate) workspaces: Vec<WorkspaceFact>,
    pub(crate) harness: HarnessSessions,
    command_environment: BTreeMap<OsString, OsString>,
}

impl LegacyRoot {
    /// Builds an isolated legacy root and release destination for the given config fixture.
    pub(crate) fn build(config_case: ConfigCase) -> io::Result<Self> {
        let temp = tempfile::tempdir()?;
        let top = temp.path();
        let places = FixturePlaces {
            home: top.join("home"),
            root: top.join("home/Ensemblr"),
            config_dir: top.join("home/.config/ensemblr"),
            data_dir: if cfg!(target_os = "linux") {
                top.join("home/.local/share/dev.ensemblr.app")
            } else {
                top.join("daemon/data")
            },
            runtime_dir: top.join("runtime/ensemblr"),
            daemon_dirs: top.join("daemon"),
        };
        for directory in [
            &places.home,
            &places.root,
            &places.config_dir,
            &places.data_dir,
            &places.runtime_dir,
            &places.daemon_dirs,
        ] {
            fs::create_dir_all(directory)?;
        }
        write(&places.root.join("concierge/keep.txt"), b"Concierge data\n")?;
        let command_environment = command_environment(&places);
        let outside_guard = top.join("outside/keep.txt");
        write(&outside_guard, b"outside must stay byte-identical\n")?;
        let (repositories, workspaces) = build_git(top, &places, &command_environment)?;
        let (config, valid_config, malformed_config) = build_configs(&places, config_case)?;
        let (legacy_database_path, legacy_database) = build_legacy_database(&places)?;
        let (electron_dir, singleton_lock) = build_electron_markers(&places)?;
        let harness = build_harness_sessions(&places, &workspaces)?;
        Ok(Self {
            temp,
            legacy_database,
            places,
            config,
            valid_config,
            malformed_config,
            legacy_database_path,
            electron_dir,
            singleton_lock,
            outside_guard,
            repositories,
            workspaces,
            harness,
            command_environment,
        })
    }

    pub(crate) fn top(&self) -> &Path {
        self.temp.path()
    }

    pub(crate) fn command_environment(&self) -> &BTreeMap<OsString, OsString> {
        &self.command_environment
    }

    pub(crate) fn manifest(&self) -> io::Result<Manifest> {
        Manifest::capture(
            self.top(),
            &[(&self.legacy_database_path, &self.legacy_database)],
            &self.repositories,
            &self.command_environment,
        )
    }

    pub(crate) fn outside_manifest(&self) -> io::Result<Manifest> {
        let outside = self
            .outside_guard
            .parent()
            .ok_or_else(|| io::Error::other("the outside guard has no parent directory"))?;
        Manifest::capture(outside, &[], &[], &self.command_environment)
    }

    /// Starts a harmless process with the fixture's Linux Electron flags.
    #[cfg(target_os = "linux")]
    pub(crate) fn spawn_legacy_process(&self) -> io::Result<LegacyProcess> {
        let search = self
            .command_environment
            .get(&OsString::from("PATH"))
            .ok_or_else(|| io::Error::other("fixture has no PATH"))?;
        let sleep = std::env::split_paths(search)
            .map(|dir| dir.join("sleep"))
            .find(|path| path.is_file())
            .ok_or_else(|| io::Error::other("fixture cannot find sleep"))?;
        let executable = self.top().join("Ensemblr");
        fs::copy(sleep, &executable)?;
        let mut command = Command::new(executable);
        command.env_clear().envs(&self.command_environment);
        let child = command
            .arg("300")
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()?;
        fs::remove_file(&self.singleton_lock)?;
        symlink(format!("fixture-host-{}", child.id()), &self.singleton_lock)?;
        Ok(LegacyProcess { child })
    }

    pub(crate) fn duplicate_claude_session(&self, workspace: &str) -> io::Result<PathBuf> {
        let cwd = fact(&self.workspaces, workspace)?;
        let copy = self
            .harness
            .claude_home
            .join(format!("projects/-duplicate-{workspace}/{CLAUDE_ID}.jsonl"));
        write(
            &copy,
            json_line(&serde_json::json!({"type":"user", "cwd":cwd})).as_bytes(),
        )?;
        Ok(copy)
    }
}

#[derive(Debug)]
#[cfg(target_os = "linux")]
pub(crate) struct LegacyProcess {
    child: Child,
}

#[cfg(target_os = "linux")]
impl LegacyProcess {
    pub(crate) fn id(&self) -> u32 {
        self.child.id()
    }
}

#[cfg(target_os = "linux")]
impl Drop for LegacyProcess {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

fn build_git(
    top: &Path,
    places: &FixturePlaces,
    environment: &BTreeMap<OsString, OsString>,
) -> io::Result<(Vec<PathBuf>, Vec<WorkspaceFact>)> {
    let alpha = build_alpha_repository(top, places, environment)?;
    let mut workspaces = build_alpha_workspaces(top, places, &alpha, environment)?;
    let repositories = finish_repositories(top, places, &alpha, &mut workspaces, environment)?;
    Ok((repositories, workspaces))
}

/// Creates the Alpha remote and its local repository with every fixture
/// branch checked out locally.
fn build_alpha_repository(
    top: &Path,
    places: &FixturePlaces,
    environment: &BTreeMap<OsString, OsString>,
) -> io::Result<PathBuf> {
    let origin = build_alpha_remote(top, environment)?;
    clone_alpha_repository(top, places, &origin, environment)
}

/// Creates and seeds Alpha's bare remote.
fn build_alpha_remote(
    top: &Path,
    environment: &BTreeMap<OsString, OsString>,
) -> io::Result<PathBuf> {
    let origin = top.join("remotes/alpha.git");
    let seed = top.join("build/alpha-seed");
    fs::create_dir_all(parent(&origin)?)?;
    git_paths(
        top,
        &["init", "--quiet", "--bare", "--initial-branch", "main"],
        &[&origin],
        &[],
        environment,
    )?;
    git_paths(
        top,
        &["clone", "--quiet"],
        &[&origin, &seed],
        &[],
        environment,
    )?;
    write(&seed.join("README.md"), b"alpha\n")?;
    write(&seed.join(".gitignore"), b".env\n")?;
    write(&seed.join(".ensemblr/settings.toml"), SETTINGS.as_bytes())?;
    write(&seed.join(".worktreeinclude"), b".env\n")?;
    git_text(&seed, &["add", "--all"], environment)?;
    git_text(&seed, &["commit", "--quiet", "-m", "fixture"], environment)?;
    git_text(&seed, &["push", "--quiet", "origin", "main"], environment)?;
    for branch in [
        "develop",
        "psoldunov/the-new-thing",
        "feature-x",
        "archived",
        "broken",
    ] {
        git_text(
            &seed,
            &["checkout", "--quiet", "-b", branch, "main"],
            environment,
        )?;
        write(
            &seed.join(format!("{}.txt", branch.replace('/', "-"))),
            branch.as_bytes(),
        )?;
        git_text(&seed, &["add", "--all"], environment)?;
        git_text(&seed, &["commit", "--quiet", "-m", branch], environment)?;
        git_text(&seed, &["push", "--quiet", "origin", branch], environment)?;
    }
    Ok(origin)
}

/// Clones Alpha's remote and makes each remote fixture branch local.
fn clone_alpha_repository(
    top: &Path,
    places: &FixturePlaces,
    origin: &Path,
    environment: &BTreeMap<OsString, OsString>,
) -> io::Result<PathBuf> {
    let alpha = places.root.join("repos/alpha");
    fs::create_dir_all(parent(&alpha)?)?;
    git_paths(
        top,
        &["clone", "--quiet"],
        &[origin, &alpha],
        &[],
        environment,
    )?;
    for branch in [
        "develop",
        "psoldunov/the-new-thing",
        "feature-x",
        "archived",
        "broken",
    ] {
        git_text(
            &alpha,
            &["branch", branch, &format!("origin/{branch}")],
            environment,
        )?;
    }
    Ok(alpha)
}

/// Adds Alpha's ordinary and deliberately unsafe legacy worktrees.
fn build_alpha_workspaces(
    top: &Path,
    places: &FixturePlaces,
    alpha: &Path,
    environment: &BTreeMap<OsString, OsString>,
) -> io::Result<Vec<WorkspaceFact>> {
    let workspace_root = places.root.join("workspaces/alpha");
    fs::create_dir_all(&workspace_root)?;
    let mut facts = add_linked_workspaces(&workspace_root, alpha, environment)?;
    populate_alpha_workspaces(alpha, &facts, environment)?;
    add_unusual_workspaces(top, &workspace_root, alpha, &mut facts, environment)?;
    Ok(facts)
}

/// Adds the ordinary worktrees that a legacy root may contain.
fn add_linked_workspaces(
    workspace_root: &Path,
    alpha: &Path,
    environment: &BTreeMap<OsString, OsString>,
) -> io::Result<Vec<WorkspaceFact>> {
    let mut facts = Vec::new();
    for (label, branch) in [
        ("schubert", "psoldunov/the-new-thing"),
        ("chopin", "develop"),
        ("locked", "feature-x"),
        ("liszt", "archived"),
        ("broken", "broken"),
    ] {
        let path = workspace_root.join(label);
        git_paths(
            alpha,
            &["worktree", "add", "--quiet"],
            &[&path],
            &[branch],
            environment,
        )?;
        let shape = match label {
            "liszt" => WorkspaceShape::ArchivedSentinel,
            "broken" => WorkspaceShape::Broken,
            _ => WorkspaceShape::Linked,
        };
        facts.push(WorkspaceFact {
            label,
            path,
            branch: Some(branch.into()),
            shape,
        });
    }
    Ok(facts)
}

/// Gives Alpha's worktrees their modified, locked, archived and broken state.
fn populate_alpha_workspaces(
    alpha: &Path,
    facts: &[WorkspaceFact],
    environment: &BTreeMap<OsString, OsString>,
) -> io::Result<()> {
    let schubert = fact(facts, "schubert")?;
    write(
        &schubert.join("README.md"),
        b"alpha, modified in the worktree\n",
    )?;
    write(&schubert.join("untracked.txt"), b"untracked\n")?;
    write(&schubert.join(".env"), b"SECRET=fixture\n")?;
    for (relative, bytes) in [
        (".context/plans/p.md", b"plan\n".as_slice()),
        (".context/attachments/a.png", b"not an image\n".as_slice()),
        (".context/terminals/t1.log", b"terminal\n".as_slice()),
        (".context/compute-queue/.keep", b"\n".as_slice()),
    ] {
        write(&schubert.join(relative), bytes)?;
    }
    git_paths(
        alpha,
        &["worktree", "lock"],
        &[fact(facts, "locked")?],
        &[],
        environment,
    )?;
    write(&fact(facts, "liszt")?.join(".ensemblr-archived"), b"\n")?;
    break_worktree(fact(facts, "broken")?)
}

/// Adds duplicate, escaping and non-UTF-8 legacy worktree entries.
fn add_unusual_workspaces(
    top: &Path,
    workspace_root: &Path,
    alpha: &Path,
    facts: &mut Vec<WorkspaceFact>,
    environment: &BTreeMap<OsString, OsString>,
) -> io::Result<()> {
    let duplicate = workspace_root.join("duplicate");
    git_paths(
        alpha,
        &["worktree", "add", "--quiet", "--detach"],
        &[&duplicate],
        &["main"],
        environment,
    )?;
    git_text(
        &duplicate,
        &["symbolic-ref", "HEAD", "refs/heads/develop"],
        environment,
    )?;
    facts.push(WorkspaceFact {
        label: "duplicate",
        path: duplicate,
        branch: Some("develop".into()),
        shape: WorkspaceShape::DuplicateBranch,
    });

    let outside_workspace = top.join("outside/workspace");
    fs::create_dir_all(&outside_workspace)?;
    let escape = workspace_root.join("escape");
    symlink(&outside_workspace, &escape)?;
    facts.push(WorkspaceFact {
        label: "escape",
        path: escape,
        branch: None,
        shape: WorkspaceShape::UnsafeSymlink,
    });
    #[cfg(target_os = "linux")]
    {
        let non_utf8 = workspace_root.join(OsString::from_vec(b"non-utf8-\xff".to_vec()));
        fs::create_dir(&non_utf8)?;
        facts.push(WorkspaceFact {
            label: "non_utf8",
            path: non_utf8,
            branch: None,
            shape: WorkspaceShape::NonUtf8Path,
        });
    }
    Ok(())
}

/// Adds the remaining repositories, refs, worktrees and archived context.
fn finish_repositories(
    top: &Path,
    places: &FixturePlaces,
    alpha: &Path,
    facts: &mut Vec<WorkspaceFact>,
    environment: &BTreeMap<OsString, OsString>,
) -> io::Result<Vec<PathBuf>> {
    git_text(
        alpha,
        &["update-ref", "refs/ensemblr/checkpoints/fixture/1", "HEAD"],
        environment,
    )?;
    git_text(
        alpha,
        &["update-ref", "refs/ensemblr/archived/fixture", "HEAD"],
        environment,
    )?;
    let beta = places.root.join("repos/beta");
    init_repository(&beta, environment)?;
    fs::create_dir_all(places.root.join("repos/notes"))?;
    let gamma = top.join("outside/gamma");
    init_repository(&gamma, environment)?;
    git_text(&gamma, &["branch", "bach"], environment)?;
    let bach = places.root.join("workspaces/gamma/bach");
    fs::create_dir_all(parent(&bach)?)?;
    git_paths(
        &gamma,
        &["worktree", "add", "--quiet"],
        &[&bach],
        &["bach"],
        environment,
    )?;
    facts.push(WorkspaceFact {
        label: "bach",
        path: bach,
        branch: Some("bach".into()),
        shape: WorkspaceShape::Linked,
    });
    let archive = places
        .root
        .join("archived-contexts/alpha/mozart-20260901T120000Z");
    write(&archive.join(".context/plans/x.md"), b"archived plan\n")?;
    write(&archive.join("archive-metadata.json"), b"{}\n")?;
    Ok(vec![alpha.to_path_buf(), beta, gamma])
}

fn build_configs(
    places: &FixturePlaces,
    case: ConfigCase,
) -> io::Result<(PathBuf, PathBuf, PathBuf)> {
    let samples = places.config_dir.join("fixture-configs");
    let valid = samples.join("valid.json");
    let malformed = samples.join("malformed.json");
    write(
        &valid,
        b"{\"schemaVersion\":1,\"app\":{\"general\":{\"language\":\"en\"}}}\n",
    )?;
    write(&malformed, b"{\"schemaVersion\": 1,\n")?;
    let config = places.config_dir.join("config.json");
    fs::copy(
        match case {
            ConfigCase::Valid => &valid,
            ConfigCase::Malformed => &malformed,
        },
        &config,
    )?;
    Ok((config, valid, malformed))
}

/// Creates an unreadable placeholder at the native legacy location for `places`.
/// The returned handle lets the fixture detect changes independently of its mode.
fn build_legacy_database(places: &FixturePlaces) -> io::Result<(PathBuf, File)> {
    let directory = if cfg!(target_os = "macos") {
        places
            .home
            .join("Library/Application Support/dev.ensemblr.app")
    } else {
        places.config_dir.clone()
    };
    fs::create_dir_all(&directory)?;
    let path = directory.join("ensemblr.db");
    let mut file = OpenOptions::new()
        .create_new(true)
        .read(true)
        .write(true)
        .open(&path)?;
    file.write_all(&[0xa5; 4096])?;
    file.sync_all()?;
    fs::set_permissions(&path, fs::Permissions::from_mode(0o000))?;
    Ok((path, file))
}

/// Writes the Electron app's data folder under `places`, with a singleton lock
/// naming a process that isn't running. Returns the folder and the lock.
fn build_electron_markers(places: &FixturePlaces) -> io::Result<(PathBuf, PathBuf)> {
    let electron = places.config_dir.join("electron");
    write(
        &electron.join("Local Storage/leveldb/CURRENT"),
        b"MANIFEST-fixture\n",
    )?;
    let lock = electron.join("SingletonLock");
    symlink("fixture-host-2147483646", &lock)?;
    Ok((electron, lock))
}

fn build_harness_sessions(
    places: &FixturePlaces,
    workspaces: &[WorkspaceFact],
) -> io::Result<HarnessSessions> {
    let schubert = fact(workspaces, "schubert")?;
    let chopin = fact(workspaces, "chopin")?;
    let bach = fact(workspaces, "bach")?;
    let claude_home = places.home.join(".claude");
    let claude_dir = claude_home.join("projects/-fixture-collision");
    let claude = claude_dir.join(format!("{CLAUDE_ID}.jsonl"));
    write(
        &claude,
        json_line(&serde_json::json!({"type":"user", "cwd":schubert})).as_bytes(),
    )?;
    write(&claude_dir.join("malformed.jsonl"), b"not json\n")?;
    symlink(&claude, claude_dir.join("symlink.jsonl"))?;

    let codex_home = places.home.join(".codex");
    let codex_dir = codex_home.join("sessions/2026/10/27");
    let codex = codex_dir.join(format!("rollout-2026-10-27T00-00-00-{CODEX_ID}.jsonl"));
    write(
        &codex,
        json_line(&serde_json::json!({
            "type":"session_meta",
            "payload":{"id":CODEX_ID, "cwd":chopin},
        }))
        .as_bytes(),
    )?;
    write(&codex_dir.join("rollout-malformed.jsonl"), b"not json\n")?;
    symlink(&codex, codex_dir.join("rollout-symlink.jsonl"))?;

    let pi_home = places.home.join(".pi/agent");
    let pi_dir = pi_home.join(format!("sessions/concierge-{PI_ID}"));
    let pi = pi_dir.join(format!("2026-10-27T00-00-00-000Z_{PI_ID}.jsonl"));
    write(
        &pi,
        json_line(&serde_json::json!({
            "type":"session",
            "id":PI_ID,
            "timestamp":"2026-10-27T00:00:00.000Z",
            "cwd":bach,
        }))
        .as_bytes(),
    )?;
    write(&pi_dir.join("malformed.jsonl"), b"not json\n")?;
    symlink(&pi, pi_dir.join("symlink.jsonl"))?;
    Ok(HarnessSessions {
        claude_home,
        claude,
        codex_home,
        codex,
        pi_home,
        pi,
    })
}

fn command_environment(places: &FixturePlaces) -> BTreeMap<OsString, OsString> {
    let runtime = places
        .runtime_dir
        .parent()
        .unwrap_or(&places.runtime_dir)
        .as_os_str()
        .to_owned();
    let mut environment = BTreeMap::from([
        (OsString::from("HOME"), places.home.as_os_str().to_owned()),
        (
            OsString::from("XDG_CONFIG_HOME"),
            places.home.join(".config").into_os_string(),
        ),
        (
            OsString::from("XDG_DATA_HOME"),
            places.home.join(".local/share").into_os_string(),
        ),
        (OsString::from("XDG_RUNTIME_DIR"), runtime),
        (
            OsString::from("ENSEMBLR_DIRS"),
            places.daemon_dirs.as_os_str().to_owned(),
        ),
        (
            OsString::from("ENSEMBLR_ROOT"),
            places.root.as_os_str().to_owned(),
        ),
        (
            OsString::from("ENSEMBLR_CONFIG_DIR"),
            places.config_dir.as_os_str().to_owned(),
        ),
        (
            OsString::from("ENSEMBLR_DATA_DIR"),
            places.data_dir.as_os_str().to_owned(),
        ),
        (
            OsString::from("ENSEMBLR_SOCKET"),
            places.runtime_dir.join("daemon.sock").into_os_string(),
        ),
        (
            OsString::from("GIT_CONFIG_GLOBAL"),
            OsString::from("/dev/null"),
        ),
        (OsString::from("GIT_CONFIG_NOSYSTEM"), OsString::from("1")),
        (OsString::from("GIT_OPTIONAL_LOCKS"), OsString::from("0")),
        (OsString::from("GIT_AUTHOR_NAME"), OsString::from("fixture")),
        (
            OsString::from("GIT_AUTHOR_EMAIL"),
            OsString::from("fixture@example.invalid"),
        ),
        (
            OsString::from("GIT_COMMITTER_NAME"),
            OsString::from("fixture"),
        ),
        (
            OsString::from("GIT_COMMITTER_EMAIL"),
            OsString::from("fixture@example.invalid"),
        ),
        (OsString::from("GIT_AUTHOR_DATE"), OsString::from(GIT_DATE)),
        (
            OsString::from("GIT_COMMITTER_DATE"),
            OsString::from(GIT_DATE),
        ),
    ]);
    if let Some(path) = std::env::var_os("PATH") {
        environment.insert("PATH".into(), path);
    }
    environment
}

fn init_repository(path: &Path, environment: &BTreeMap<OsString, OsString>) -> io::Result<()> {
    fs::create_dir_all(path)?;
    git_text(
        path,
        &["init", "--quiet", "--initial-branch", "main"],
        environment,
    )?;
    write(&path.join("README.md"), b"fixture\n")?;
    git_text(path, &["add", "README.md"], environment)?;
    git_text(path, &["commit", "--quiet", "-m", "fixture"], environment)
}

fn break_worktree(path: &Path) -> io::Result<()> {
    let marker = fs::read_to_string(path.join(".git"))?;
    let admin = marker
        .strip_prefix("gitdir: ")
        .map(str::trim)
        .map(PathBuf::from)
        .ok_or_else(|| io::Error::other("linked worktree marker has no gitdir"))?;
    fs::remove_dir_all(admin)
}

fn fact<'a>(facts: &'a [WorkspaceFact], label: &str) -> io::Result<&'a Path> {
    facts
        .iter()
        .find(|fact| fact.label == label)
        .map(|fact| fact.path.as_path())
        .ok_or_else(|| io::Error::other(format!("missing fixture fact {label}")))
}

/// Runs Git in `cwd` with string arguments and the supplied fixture environment.
pub(crate) fn git_text(
    cwd: &Path,
    args: &[&str],
    environment: &BTreeMap<OsString, OsString>,
) -> io::Result<()> {
    let args = args.iter().map(OsString::from).collect::<Vec<_>>();
    git(cwd, &args, environment)
}

fn git_paths(
    cwd: &Path,
    before: &[&str],
    paths: &[&Path],
    after: &[&str],
    environment: &BTreeMap<OsString, OsString>,
) -> io::Result<()> {
    let args = before
        .iter()
        .map(OsString::from)
        .chain(paths.iter().map(|path| path.as_os_str().to_owned()))
        .chain(after.iter().map(OsString::from))
        .collect::<Vec<_>>();
    git(cwd, &args, environment)
}

fn git(
    cwd: &Path,
    args: &[OsString],
    environment: &BTreeMap<OsString, OsString>,
) -> io::Result<()> {
    let mut command = Command::new("git");
    command
        .env_clear()
        .envs(environment)
        .current_dir(cwd)
        .arg("--no-optional-locks")
        .args(args);
    checked(&command.output()?, &command)
}

fn checked(output: &Output, command: &Command) -> io::Result<()> {
    if output.status.success() {
        Ok(())
    } else {
        let args = command
            .get_args()
            .map(OsStr::to_string_lossy)
            .collect::<Vec<_>>()
            .join(" ");
        Err(io::Error::other(format!(
            "git {args} failed: {}",
            String::from_utf8_lossy(&output.stderr).trim()
        )))
    }
}

fn parent(path: &Path) -> io::Result<&Path> {
    path.parent()
        .ok_or_else(|| io::Error::other(format!("{} has no parent", path.display())))
}

fn write(path: &Path, bytes: &[u8]) -> io::Result<()> {
    fs::create_dir_all(parent(path)?)?;
    fs::write(path, bytes)
}

fn json_line(value: &serde_json::Value) -> String {
    value.to_string() + "\n"
}
