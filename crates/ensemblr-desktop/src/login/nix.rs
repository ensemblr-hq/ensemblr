//! Whether a Nix configuration starts the app at login (ADR 0143). Then it
//! decides, and the app's own switch would only fight it: the next switch
//! of the configuration puts its choice back.
//!
//! What counts is what the system has, never a guess from how the app was
//! installed:
//!
//! - Linux: the app's systemd user unit is a file in the Nix store, as
//!   home-manager links it (or NixOS, under `/etc/systemd/user`). The
//!   modules in `nix/` always install the unit and add it to a target's
//!   `.wants` only while `ui.autostart` is on, so the unit says Nix decides
//!   and the `.wants` link says what it decided.
//! - macOS: a launchd agent in `~/Library/LaunchAgents` or
//!   `/Library/LaunchAgents` starts the app from the Nix store, as
//!   home-manager's or nix-darwin's `launchd` options write it. It opens
//!   the app at login while it runs at load and isn't disabled.

use std::fs;
use std::path::{Component, Path, PathBuf};

use super::{DecidedBy, LoginItems, OpenAtLogin};

/// Where Nix keeps what it builds.
const STORE: &str = "/nix/store";

/// Where a Nix configuration would start this app at login.
#[derive(Debug, Clone)]
pub struct NixAutostart {
    /// The folders systemd reads user units from, the user's first.
    unit_dirs: Vec<PathBuf>,
    /// The app's unit, such as `ensemblr-ui.service`.
    unit: String,
    /// The folders launchd reads agents from.
    agent_dirs: Vec<PathBuf>,
    /// What names this app in an agent's program path: its bundle, or its
    /// executable outside one.
    names: Vec<String>,
    /// The Nix store.
    store: PathBuf,
}

impl NixAutostart {
    /// The places this system would hold it, for the app whose systemd
    /// unit is `unit` and whose program is the one running.
    #[must_use]
    pub fn new(unit: &str) -> Self {
        let home = std::env::var_os("HOME").map(PathBuf::from);
        let config = std::env::var_os("XDG_CONFIG_HOME")
            .map(PathBuf::from)
            .filter(|config| config.is_absolute())
            .or_else(|| home.as_ref().map(|home| home.join(".config")));
        let unit_dirs = config
            .map(|config| config.join("systemd/user"))
            .into_iter()
            .chain([PathBuf::from("/etc/systemd/user")])
            .collect();
        let agent_dirs = home
            .map(|home| home.join("Library/LaunchAgents"))
            .into_iter()
            .chain([PathBuf::from("/Library/LaunchAgents")])
            .collect();
        let names = std::env::current_exe()
            .ok()
            .and_then(|program| program_name(&program))
            .into_iter()
            .collect();
        Self {
            unit_dirs,
            unit: unit.to_owned(),
            agent_dirs,
            names,
            store: PathBuf::from(STORE),
        }
    }

    /// Whether the app opens at login, when a Nix configuration decides
    /// that; `None` when nothing from Nix starts it.
    #[must_use]
    pub fn read(&self) -> Option<bool> {
        self.systemd().or_else(|| self.launchd())
    }

    /// The systemd unit's answer.
    fn systemd(&self) -> Option<bool> {
        let store = canonical(&self.store);
        let managed = self.unit_dirs.iter().any(|dir| {
            fs::canonicalize(dir.join(&self.unit)).is_ok_and(|unit| unit.starts_with(&store))
        });
        managed.then(|| self.unit_dirs.iter().any(|dir| wanted(dir, &self.unit)))
    }

    /// The first launchd agent's answer that starts this app from the store.
    fn launchd(&self) -> Option<bool> {
        let store = canonical(&self.store);
        self.agent_dirs
            .iter()
            .flat_map(|dir| plists(dir))
            .filter_map(|path| fs::read_to_string(path).ok())
            .map(|text| Agent::parse(&text))
            .find(|agent| agent.starts(&self.store, &store, &self.names))
            .map(|agent| agent.at_login())
    }
}

/// `path` with its links resolved, or as it is when it can't be.
fn canonical(path: &Path) -> PathBuf {
    fs::canonicalize(path).unwrap_or_else(|_| path.to_owned())
}

/// What names `program` in an agent: the bundle it runs from, else its
/// file name.
// shortcut: two channels' executables outside a bundle share a name, so a
// dev build run from cargo reads a Release agent as its own; give agents a
// channel-specific name if that ever matters.
fn program_name(program: &Path) -> Option<String> {
    let bundle = program.components().find_map(|component| match component {
        Component::Normal(name) => Path::new(name)
            .extension()
            .is_some_and(|extension| extension.eq_ignore_ascii_case("app"))
            .then(|| name.to_str().map(str::to_owned))
            .flatten(),
        _ => None,
    });
    bundle.or_else(|| program.file_name()?.to_str().map(str::to_owned))
}

/// Whether some target in `dir` wants `unit`: a link in any `*.wants`.
fn wanted(dir: &Path, unit: &str) -> bool {
    fs::read_dir(dir).is_ok_and(|entries| {
        entries.flatten().any(|entry| {
            entry.file_name().to_string_lossy().ends_with(".wants")
                && entry.path().join(unit).exists()
        })
    })
}

/// The property lists in `dir`, in name order.
fn plists(dir: &Path) -> Vec<PathBuf> {
    let mut paths: Vec<PathBuf> = fs::read_dir(dir)
        .map(|entries| {
            entries
                .flatten()
                .map(|entry| entry.path())
                .filter(|path| {
                    path.extension()
                        .is_some_and(|extension| extension.eq_ignore_ascii_case("plist"))
                })
                .collect()
        })
        .unwrap_or_default();
    paths.sort();
    paths
}

/// What a launchd agent's XML property list says, as far as this reads it:
/// its strings, and the keys whose value is true or false.
#[derive(Debug, Default)]
struct Agent {
    strings: Vec<String>,
    flags: Vec<(String, bool)>,
}

impl Agent {
    /// Reads `text`. A binary property list reads as an empty one.
    fn parse(text: &str) -> Self {
        let mut agent = Self::default();
        let mut key: Option<String> = None;
        let mut rest = text;
        while let Some((_, after)) = rest.split_once('<') {
            let Some((tag, after)) = after.split_once('>') else {
                break;
            };
            rest = after;
            let empty = tag.ends_with('/');
            let name = tag.trim_end_matches('/').trim();
            match name {
                "key" | "string" => {
                    let (text, after) = if empty {
                        ("", rest)
                    } else {
                        rest.find("</")
                            .and_then(|end| rest.split_at_checked(end))
                            .unwrap_or((rest, ""))
                    };
                    let value = unescape(text);
                    rest = after;
                    if name == "key" {
                        key = Some(value);
                    } else {
                        agent.strings.push(value);
                        key = None;
                    }
                }
                flag @ ("true" | "false") => {
                    if let Some(key) = key.take() {
                        agent.flags.push((key, flag == "true"));
                    }
                }
                _ => {}
            }
        }
        agent
    }

    /// Whether it starts the app one of `names` names from the store, at
    /// `store` as written or at `canonical` with its links resolved.
    fn starts(&self, store: &Path, canonical: &Path, names: &[String]) -> bool {
        self.strings.iter().map(Path::new).any(|path| {
            (path.starts_with(store) || path.starts_with(canonical))
                && path.components().any(|component| {
                    names
                        .iter()
                        .any(|name| component.as_os_str() == name.as_str())
                })
        })
    }

    /// Whether it starts at login: it runs at load or is kept alive, and
    /// isn't disabled.
    fn at_login(&self) -> bool {
        let flag = |name: &str| self.flags.iter().any(|(key, value)| key == name && *value);
        (flag("RunAtLoad") || flag("KeepAlive")) && !flag("Disabled")
    }
}

/// `text` with XML's five entities replaced.
fn unescape(text: &str) -> String {
    text.trim()
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&apos;", "'")
        .replace("&amp;", "&")
}

/// The app's own login item, unless a Nix configuration decides.
#[derive(Debug)]
pub struct NixOr<T> {
    nix: NixAutostart,
    app: T,
}

impl<T> NixOr<T> {
    /// `app`, unless `nix` finds a Nix configuration starting the app.
    #[must_use]
    pub const fn new(nix: NixAutostart, app: T) -> Self {
        Self { nix, app }
    }
}

impl<T: LoginItems> LoginItems for NixOr<T> {
    fn read(&self) -> Result<OpenAtLogin, String> {
        match self.nix.read() {
            Some(on) => Ok(decided_by_nix(on)),
            None => self.app.read(),
        }
    }

    fn set(&self, on: bool) -> Result<OpenAtLogin, String> {
        match self.nix.read() {
            Some(now) => Ok(decided_by_nix(now)),
            None => self.app.set(on),
        }
    }
}

const fn decided_by_nix(on: bool) -> OpenAtLogin {
    OpenAtLogin {
        on,
        decided_by: DecidedBy::Nix,
    }
}

#[cfg(test)]
mod tests {
    use std::os::unix::fs::symlink;

    use super::*;

    const UNIT: &str = "ensemblr-ui.service";

    /// A home with a store beside it, and nothing installed yet.
    struct Home {
        dir: tempfile::TempDir,
    }

    impl Home {
        fn new() -> Self {
            let dir = tempfile::tempdir().unwrap();
            fs::create_dir_all(dir.path().join("store")).unwrap();
            Self { dir }
        }

        fn path(&self, path: &str) -> PathBuf {
            self.dir.path().join(path)
        }

        fn nix(&self) -> NixAutostart {
            NixAutostart {
                unit_dirs: vec![self.path("config/systemd/user")],
                unit: UNIT.to_owned(),
                agent_dirs: vec![self.path("LaunchAgents")],
                names: vec!["Ensemblr.app".to_owned()],
                store: self.path("store"),
            }
        }

        /// Writes `text` at `path`, making its folders.
        fn write(&self, path: &str, text: &str) -> PathBuf {
            let path = self.path(path);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(&path, text).unwrap();
            path
        }

        /// Links `link` to `target`, making its folders.
        fn link(&self, link: &str, target: &Path) {
            let link = self.path(link);
            fs::create_dir_all(link.parent().unwrap()).unwrap();
            symlink(target, link).unwrap();
        }

        /// home-manager's links: the unit through its generation, and the
        /// `.wants` link while autostart is on.
        fn home_manager(&self, autostart: bool) {
            let unit = self.write("store/abc-ensemblr-ui.service", "[Service]\n");
            self.link("store/gen/systemd/user/ensemblr-ui.service", &unit);
            let generation = self.path("store/gen/systemd/user/ensemblr-ui.service");
            self.link("config/systemd/user/ensemblr-ui.service", &generation);
            if autostart {
                self.link(
                    "config/systemd/user/graphical-session.target.wants/ensemblr-ui.service",
                    &generation,
                );
            }
        }

        fn agent(&self, name: &str, program: &str, flags: &str) {
            self.write(
                &format!("LaunchAgents/{name}.plist"),
                &format!(
                    "<?xml version=\"1.0\"?>\n<plist version=\"1.0\">\n<dict>\n\
                     <key>Label</key><string>{name}</string>\n\
                     <key>ProgramArguments</key><array>\n\
                     <string>{program}</string><string>--hidden</string>\n</array>\n\
                     {flags}\n</dict>\n</plist>\n"
                ),
            );
        }
    }

    #[test]
    fn nothing_from_nix_leaves_it_to_the_app() {
        let home = Home::new();

        assert_eq!(home.nix().read(), None);
    }

    #[test]
    fn home_managers_unit_decides_and_its_wants_link_says_on() {
        let home = Home::new();
        home.home_manager(true);

        assert_eq!(home.nix().read(), Some(true));
    }

    #[test]
    fn home_managers_unit_without_its_wants_link_is_decided_off() {
        let home = Home::new();
        home.home_manager(false);

        assert_eq!(home.nix().read(), Some(false));
    }

    #[test]
    fn a_unit_the_user_wrote_outside_the_store_isnt_nixs() {
        let home = Home::new();
        let unit = home.write("config/systemd/user/ensemblr-ui.service", "[Service]\n");
        home.link(
            "config/systemd/user/default.target.wants/ensemblr-ui.service",
            &unit,
        );

        assert_eq!(home.nix().read(), None);
    }

    #[test]
    fn a_launchd_agent_starting_the_app_from_the_store_decides() {
        let home = Home::new();
        let store = home.path("store");
        let program = format!(
            "{}/abc-ensemblr/Applications/Ensemblr.app/Contents/MacOS/ensemblr-app",
            store.display()
        );
        home.agent(
            "org.nix-community.home.ensemblr",
            &program,
            "<key>RunAtLoad</key><true/>",
        );

        assert_eq!(home.nix().read(), Some(true));
    }

    #[test]
    fn a_disabled_or_load_less_agent_is_decided_off() {
        let home = Home::new();
        let program = format!("{}/abc/Ensemblr.app", home.path("store").display());
        home.agent(
            "a",
            &program,
            "<key>RunAtLoad</key><true/><key>Disabled</key><true/>",
        );

        assert_eq!(home.nix().read(), Some(false));
    }

    #[test]
    fn an_agent_for_another_app_or_outside_the_store_isnt_this_apps() {
        let home = Home::new();
        let other = format!("{}/abc/Concierge.app", home.path("store").display());
        home.agent("a", &other, "<key>RunAtLoad</key><true/>");
        home.agent(
            "b",
            "/Applications/Ensemblr.app/Contents/MacOS/ensemblr-app",
            "<key>RunAtLoad</key><true/>",
        );

        assert_eq!(home.nix().read(), None);
    }

    #[test]
    fn the_app_switch_changes_nothing_where_nix_decides() {
        let home = Home::new();
        home.home_manager(true);
        let items = NixOr::new(home.nix(), Refuses);

        assert_eq!(items.read().unwrap(), decided_by_nix(true));
        assert_eq!(items.set(false).unwrap(), decided_by_nix(true));
    }

    #[test]
    fn without_nix_the_app_switch_decides() {
        let home = Home::new();

        assert!(NixOr::new(home.nix(), Refuses).set(true).is_err());
    }

    /// An app's own login item that fails whatever is asked of it.
    struct Refuses;

    impl LoginItems for Refuses {
        fn read(&self) -> Result<OpenAtLogin, String> {
            Err("asked".to_owned())
        }

        fn set(&self, _: bool) -> Result<OpenAtLogin, String> {
            Err("asked".to_owned())
        }
    }

    #[test]
    fn a_program_is_named_by_its_bundle_else_its_file() {
        assert_eq!(
            program_name(Path::new(
                "/Applications/Ensemblr Next.app/Contents/MacOS/ensemblr-app"
            ))
            .as_deref(),
            Some("Ensemblr Next.app")
        );
        assert_eq!(
            program_name(Path::new("/nix/store/abc-ensemblr/bin/ensemblr-app")).as_deref(),
            Some("ensemblr-app")
        );
    }

    #[test]
    fn a_plist_with_wide_characters_or_cut_short_parses_without_panicking() {
        let agent = Agent::parse(
            "<dict><key>Läbel</key><string>ünïcode — ✓</string>\
             <key>RunAtLoad</key><true/><string/><key>Cut</key><string>half",
        );
        assert_eq!(agent.strings, ["ünïcode — ✓", "", "half"]);
        assert_eq!(agent.flags, [("RunAtLoad".to_owned(), true)]);
        assert_eq!(Agent::parse("<dict><key").strings, Vec::<String>::new());
    }
}
