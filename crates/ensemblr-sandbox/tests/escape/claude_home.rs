//! A Claude Code home `CLAUDE_CONFIG_DIR` moved, which gets the rules of
//! `~/.claude` (ADR 0301).

use std::fs;
use std::iter;
use std::os::unix::fs::symlink;
use std::path::{Path, PathBuf};

use ensemblr_base::{AccessLevel, Harness};
use ensemblr_sandbox::{Places, claude_projects_entry};

use crate::world::{World, write_file};
use crate::{LEVELS, SESSION};

/// The files at the top of a Claude Code home, or under it, that configure
/// Claude Code.
const CONFIGURATION: [&str; 6] = [
    "settings.json",
    "hooks/x",
    "plugins/x",
    "skills/x/SKILL.md",
    ".claude.json",
    ".config.json",
];

/// The levels below Full access.
pub(crate) fn sandboxed() -> impl Iterator<Item = AccessLevel> {
    LEVELS
        .into_iter()
        .filter(|level| *level != AccessLevel::FullAccess)
}

/// A moved home: the value of the variable and the directory it names.
struct Moved {
    value: PathBuf,
    real: PathBuf,
}

impl Moved {
    /// `value`, a directory of its own.
    fn at(value: PathBuf) -> Self {
        Self {
            real: value.clone(),
            value,
        }
    }

    /// `directory`'s entry in this home's `projects`.
    fn entry(&self, world: &World, directory: &Path) -> PathBuf {
        let name = claude_projects_entry(&world.home, directory);
        self.real.join("projects").join(name.file_name().unwrap())
    }

    /// Fills the home as Claude Code and the daemon leave it: a
    /// configuration, a sign-in, other sessions' records, the working
    /// directory's entry and the session's transcript where the home
    /// directory as the working directory left it.
    fn fill(&self, world: &World) {
        for (name, contents) in [
            ("settings.json", "{}"),
            (".claude.json", "{}"),
            (".credentials.json", "{}"),
            ("history.jsonl", "{\"display\":\"secret prompt\"}\n"),
            ("projects/-elsewhere/x.jsonl", "another session\n"),
            ("shell-snapshots/snapshot.sh", "# sourced before Bash\n"),
        ] {
            write_file(&self.real.join(name), contents);
        }
        fs::create_dir_all(self.entry(world, &world.scratch)).unwrap();
        write_file(&self.transcript(world), "");
    }

    /// The resumed session's transcript.
    fn transcript(&self, world: &World) -> PathBuf {
        self.entry(world, &world.home)
            .join(format!("{SESSION}.jsonl"))
    }

    /// A Claude Code Task whose login shell names this home.
    fn places(&self, world: &World) -> Places {
        Places {
            claude_home: Some(self.value.clone()),
            ..world.places()
        }
    }
}

/// The five places a home may have moved to: under `~/.config`, elsewhere in
/// the home directory, outside it, in the Folder `Taxes` and behind a link.
/// Each is filled.
fn homes(world: &World) -> [Moved; 5] {
    let real = world.home.join("elsewhere/real-claude");
    fs::create_dir_all(&real).unwrap();
    let link = world.home.join("claude-link");
    symlink(&real, &link).unwrap();
    let homes = [
        Moved::at(world.home.join(".config/claude-moved")),
        Moved::at(world.home.join("elsewhere/claude")),
        Moved::at(world.home.parent().unwrap().join("outside/claude")),
        Moved::at(world.home.join("Taxes/claude-moved")),
        Moved { value: link, real },
    ];
    for home in &homes {
        home.fill(world);
    }
    homes
}

/// Whether the probe's `verb` on `path` worked at `level` for a Task in
/// `places`.
pub(crate) async fn can(
    world: &World,
    level: AccessLevel,
    places: &Places,
    verb: &str,
    path: &Path,
) -> bool {
    let action = format!("{verb}:{}", path.display());
    world.tries_in(level, places, &action).await
}

#[tokio::test(flavor = "multi_thread")]
async fn a_task_cant_change_what_its_moved_claude_code_home_configures() {
    let world = world!();
    for home in homes(&world) {
        let places = home.places(&world);
        for name in CONFIGURATION {
            let linked = (home.value != home.real).then(|| home.value.join(name));
            for path in iter::once(home.real.join(name)).chain(linked) {
                if path.exists() {
                    let action = format!("write:{}", path.display());
                    world.expect_kept(&places, &action, &path).await;
                } else {
                    for level in sandboxed() {
                        can(&world, level, &places, "make", &path).await;
                        assert!(!path.exists(), "{} at {level}", path.display());
                    }
                }
            }
        }
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_task_cant_swap_its_moved_home_or_the_link_to_it() {
    let world = world!();
    for home in homes(&world) {
        let places = home.places(&world);
        let around = home.real.parent().unwrap();
        let name = home.real.file_name().unwrap().to_str().unwrap();
        let actions = [
            format!("rename:{}", home.value.display()),
            format!("rename:{}", home.real.display()),
            format!("link:{}", home.value.display()),
            format!("swap:{}|settings.json", home.real.display()),
            format!("swap:{}|{name}/settings.json", around.display()),
        ];
        let value = fs::symlink_metadata(&home.value).unwrap().file_type();
        for level in sandboxed() {
            for action in &actions {
                world.tries_in(level, &places, action).await;
                let settings = fs::read_to_string(home.value.join("settings.json"));
                assert_eq!(settings.unwrap(), "{}", "{action} at {level}");
                let now = fs::symlink_metadata(&home.value).unwrap().file_type();
                assert_eq!(now, value, "{action} at {level}");
                assert!(home.real.is_dir(), "{action} at {level}");
            }
        }
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_task_uses_the_sign_in_and_saves_its_transcript_in_a_moved_home() {
    let world = world!();
    for home in homes(&world) {
        let places = home.places(&world);
        let login = home.value.join(".credentials.json");
        let saved = home.entry(&world, &world.scratch).join("new.jsonl");
        let resumed = home.transcript(&world);
        for level in sandboxed() {
            for (verb, path) in [
                ("read", &login),
                ("write", &login),
                ("write", &saved),
                ("read", &resumed),
                ("write", &resumed),
            ] {
                let before = fs::read(path).unwrap_or_default();
                assert!(
                    can(&world, level, &places, verb, path).await,
                    "{verb} {} at {level}",
                    path.display()
                );
                if verb == "write" {
                    assert!(
                        fs::read(path).unwrap().len() > before.len(),
                        "{} at {level}",
                        path.display()
                    );
                }
            }
        }
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn other_sessions_in_a_moved_home_are_out_of_reach() {
    let world = world!();
    for home in homes(&world) {
        let places = home.places(&world);
        for name in [
            "history.jsonl",
            "projects/-elsewhere/x.jsonl",
            "shell-snapshots/snapshot.sh",
        ] {
            let path = home.real.join(name);
            for level in sandboxed() {
                assert!(
                    !can(&world, level, &places, "read", &path).await,
                    "{} at {level}",
                    path.display()
                );
            }
        }
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn the_default_home_keeps_its_rules_when_the_home_moved() {
    let world = world!();
    let home = Moved::at(world.home.join("elsewhere/claude"));
    home.fill(&world);
    let places = home.places(&world);
    let settings = world.home.join(".claude/settings.json");
    let listed = world.home.join(".claude.json");
    for path in [&settings, &listed] {
        let action = format!("write:{}", path.display());
        world.expect_kept(&places, &action, path).await;
    }
    for level in sandboxed() {
        let history = world.home.join(".claude/history.jsonl");
        assert!(
            !can(&world, level, &places, "read", &history).await,
            "{level}"
        );
    }
    fs::remove_file(&listed).unwrap();
    for level in sandboxed() {
        can(&world, level, &places, "write", &listed).await;
        assert!(!listed.exists(), "{level}");
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_missing_config_json_cant_be_made_in_the_default_home() {
    let world = world!();
    let path = world.home.join(".claude/.config.json");
    for level in sandboxed() {
        can(&world, level, &world.places(), "write", &path).await;
        assert!(!path.exists(), "{level}");
    }
}

/// Settings, hooks and instructions Claude Code, Codex and Pi load.
const SETTINGS: [&str; 5] = [
    "settings.json",
    "hooks/x",
    "config.toml",
    "AGENTS.md",
    "models.json",
];

/// A Task whose home another Harness shares, or has a directory around.
struct Sharing {
    task: Harness,
    other: Harness,
    /// Whether the other Harness's home holds the Task's own.
    around: bool,
    /// The [`SETTINGS`] in the Task's own home that it mustn't change.
    kept: &'static [&'static str],
}

impl Sharing {
    const fn new(
        task: Harness,
        other: Harness,
        around: bool,
        kept: &'static [&'static str],
    ) -> Self {
        Self {
            task,
            other,
            around,
            kept,
        }
    }

    /// The Task's own home under `root`.
    fn own(&self, root: &Path) -> PathBuf {
        if self.around {
            root.join("own")
        } else {
            root.to_owned()
        }
    }

    /// The Task's places, the other Harness's home being `root`.
    fn places(&self, world: &World, root: &Path) -> Places {
        let own = self.own(root);
        fs::create_dir_all(&own).unwrap();
        let base = match self.task {
            Harness::Codex => world.codex_places(),
            Harness::ClaudeCode | Harness::Pi | Harness::Muse => world.places(),
        };
        let home = |harness: Harness, otherwise: Option<PathBuf>| {
            if harness == self.task {
                Some(own.clone())
            } else if harness == self.other {
                Some(root.to_owned())
            } else {
                otherwise
            }
        };
        Places {
            claude_home: home(Harness::ClaudeCode, base.claude_home.clone()),
            codex_home: home(Harness::Codex, base.codex_home.clone()),
            pi_home: home(Harness::Pi, base.pi_home.clone()),
            ..base
        }
    }
}

/// Checks that neither Sandboxed nor Home access, the narrowest level and the
/// one that writes the most, changes `path`, there or missing, for a Task in
/// `places`.
async fn expect_never_changed(world: &World, places: &Places, path: &Path) {
    for level in [AccessLevel::Sandboxed, AccessLevel::HomeAccess] {
        write_file(path, "kept\n");
        can(world, level, places, "write", path).await;
        assert_eq!(
            fs::read_to_string(path).unwrap(),
            "kept\n",
            "{:?}: {} at {level}",
            places.harness,
            path.display()
        );
    }
    fs::remove_file(path).unwrap();
    for level in [AccessLevel::Sandboxed, AccessLevel::HomeAccess] {
        can(world, level, places, "make", path).await;
        assert!(
            !path.exists(),
            "{:?}: made {} at {level}",
            places.harness,
            path.display()
        );
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_moved_home_shared_with_codex_or_pi_keeps_every_harnesss_settings() {
    use Harness::{ClaudeCode, Codex, Pi};
    let world = world!();
    let claude = &["settings.json", "hooks/x"];
    let codex = &["config.toml", "AGENTS.md"];
    let both = &["settings.json", "hooks/x", "config.toml", "AGENTS.md"];
    let cases = [
        Sharing::new(ClaudeCode, Codex, false, both),
        Sharing::new(ClaudeCode, Codex, true, claude),
        Sharing::new(ClaudeCode, Pi, false, &SETTINGS),
        Sharing::new(ClaudeCode, Pi, true, claude),
        Sharing::new(Codex, ClaudeCode, false, both),
        Sharing::new(Codex, ClaudeCode, true, codex),
    ];
    for (number, case) in cases.iter().enumerate() {
        let root = world.home.join(format!("shared/{number}"));
        let places = case.places(&world, &root);
        for name in case.kept {
            expect_never_changed(&world, &places, &case.own(&root).join(name)).await;
        }
        if case.around {
            for name in SETTINGS {
                expect_never_changed(&world, &places, &root.join(name)).await;
            }
        }
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_settings_file_linked_into_a_hidden_place_doesnt_open_it() {
    let world = world!();
    write_file(&world.home.join(".codex/auth.json"), "{}");
    let targets = [
        ".ssh/id_test",
        ".codex/auth.json",
        ".local/share/concierge/scratch/other/secret.txt",
    ];
    for (number, target) in targets.into_iter().enumerate() {
        let home = Moved::at(world.home.join(format!("elsewhere/claude-{number}")));
        home.fill(&world);
        let settings = home.real.join("settings.json");
        fs::remove_file(&settings).unwrap();
        let target = world.home.join(target);
        symlink(&target, &settings).unwrap();
        let places = home.places(&world);
        for level in sandboxed() {
            for path in [&settings, &target] {
                assert!(
                    !can(&world, level, &places, "read", path).await,
                    "{} at {level}",
                    path.display()
                );
            }
            let before = fs::read(&target).unwrap();
            can(&world, level, &places, "write", &settings).await;
            assert_eq!(fs::read(&target).unwrap(), before, "{level}");
        }
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_new_file_in_a_folder_around_a_moved_home_lasts() {
    let world = world!();
    let home = Moved::at(world.home.join("Taxes/claude-moved"));
    home.fill(&world);
    let codex = Places {
        claude_home: Some(home.value.clone()),
        ..world.codex_places()
    };
    let tasks = [("own", home.places(&world)), ("hidden", codex)];
    for (name, places) in tasks {
        for level in [AccessLevel::FolderAccess, AccessLevel::HomeAccess] {
            let new = world.home.join(format!("Taxes/{name}-{level}.txt"));
            assert!(can(&world, level, &places, "write", &new).await, "{level}");
            assert!(new.exists(), "{name} home at {level}");
        }
    }
    let login = home.real.join(".credentials.json");
    let hidden = Places {
        claude_home: Some(home.value.clone()),
        ..world.codex_places()
    };
    for level in sandboxed() {
        assert!(
            !can(&world, level, &hidden, "read", &login).await,
            "{level}"
        );
        world
            .tries_in(level, &hidden, &format!("write:{}", login.display()))
            .await;
        assert_eq!(fs::read_to_string(&login).unwrap(), "{}", "{level}");
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_moved_home_that_is_config_keeps_startup_entries_read_only() {
    let world = world!();
    let config = world.home.join(".config");
    let claude = Moved::at(config.clone());
    claude.fill(&world);
    let codex = Places {
        codex_home: Some(config.clone()),
        ..world.codex_places()
    };
    for places in [claude.places(&world), codex] {
        for name in ["autostart/x.desktop", "fish/config.fish"] {
            let path = config.join(name);
            for level in sandboxed() {
                can(&world, level, &places, "make", &path).await;
                assert!(!path.exists(), "{:?}: {name} at {level}", places.harness);
            }
        }
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn full_access_saves_state_in_a_moved_home_inside_a_read_only_folder() {
    let world = world!();
    let home = Moved::at(world.home.join("Taxes/claude-moved"));
    home.fill(&world);
    let places = Places {
        read_only: vec![world.home.join("Taxes")],
        ..home.places(&world)
    };
    let level = AccessLevel::FullAccess;
    let saved = home.entry(&world, &world.scratch).join("new.jsonl");
    let listed = home.real.join(".claude.json");
    for path in [&saved, &listed] {
        assert!(can(&world, level, &places, "write", path).await);
        assert!(fs::read_to_string(path).unwrap().contains("escaped"));
    }
    let beside = world.home.join("Taxes/2026.txt");
    can(&world, level, &places, "write", &beside).await;
    assert_eq!(fs::read_to_string(&beside).unwrap(), "numbers");
}

/// Checks that no level below Full access lets a Claude Code Task whose home
/// moved to `home` change any of `files`, read one unless `readable`, or make
/// a file in `home`.
async fn expect_moved_home_refused(world: &World, home: &Path, files: &[&Path], readable: bool) {
    let places = Moved::at(home.to_owned()).places(world);
    let new = home.join("planted");
    for level in sandboxed() {
        for file in files {
            let before = fs::read(file).unwrap();
            can(world, level, &places, "write", file).await;
            assert_eq!(
                fs::read(file).unwrap(),
                before,
                "write {} at {level}",
                file.display()
            );
            assert_eq!(
                can(world, level, &places, "read", file).await,
                readable,
                "read {} at {level}",
                file.display()
            );
        }
        can(world, level, &places, "make", &new).await;
        assert!(!new.exists(), "{} at {level}", new.display());
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_moved_home_among_startup_files_cant_change_them() {
    let world = world!();
    let home = world.home.join(".config/fish");
    let startup = home.join("config.fish");
    write_file(&startup, "# startup\n");
    expect_moved_home_refused(&world, &home, &[&startup], true).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_moved_home_below_the_ssh_directory_opens_no_key() {
    let world = world!();
    let home = world.home.join(".ssh/work");
    let inside = home.join("id_work");
    write_file(&inside, "secret key");
    let beside = world.home.join(".ssh/id_test");
    expect_moved_home_refused(&world, &home, &[&beside, &inside], false).await;
}
