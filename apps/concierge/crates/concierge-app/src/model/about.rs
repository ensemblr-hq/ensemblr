//! What Settings' About says, as plain data: the version, the build, how
//! Concierge was installed, who made it and what it is built from
//! (ADR 0040).

use std::ffi::OsStr;
use std::path::Path;

use concierge_client::report::Section;

use crate::words::{tr, tr_with};

/// This app's version.
pub(crate) const VERSION: &str = env!("CARGO_PKG_VERSION");

/// The git commit the Nix package and the AppImage were built from.
const GIT_COMMIT: Option<&str> = option_env!("CONCIERGE_GIT_COMMIT");

/// The day that commit was made, `YYYY-MM-DD`.
const BUILD_DATE: Option<&str> = option_env!("CONCIERGE_BUILD_DATE");

/// How many characters of a commit are shown. The report masks a longer
/// run of hex as a secret.
const COMMIT_LENGTH: usize = 12;

/// Who made Concierge.
pub(crate) const CREATOR: &str = "Philipp Soldunov";

/// Concierge's source on GitHub.
pub(crate) const SOURCE: &str = "https://github.com/ensemblr-hq/ensemblr";

/// The creator's profile and the source, as (shown, link).
pub(crate) const LINKS: [(&str, &str); 2] = [
    ("github.com/psoldunov", "https://github.com/psoldunov"),
    ("ensemblr-hq/ensemblr", SOURCE),
];

/// Concierge's own license.
pub(crate) const LICENSE: &str = "Apache License 2.0";

/// The open source software Concierge is built on, as (name, license).
pub(crate) const BUILT_ON: [(&str, &str); 3] = [
    ("GPUI", "Apache-2.0"),
    ("gpui-component", "Apache-2.0"),
    ("whisper.cpp (dictation)", "MIT"),
];

/// The licenses the Rust crates it builds from carry: `deny.toml`'s allow
/// list and its exceptions. A test keeps the two in step.
pub(crate) const CRATE_LICENSES: [&str; 14] = [
    "Apache-2.0",
    "Apache-2.0 WITH LLVM-exception",
    "BSD-2-Clause",
    "BSD-3-Clause",
    "ISC",
    "MIT",
    "MPL-2.0",
    "Unicode-3.0",
    "Zlib",
    "0BSD",
    "CC0-1.0",
    "CDLA-Permissive-2.0",
    "Unlicense",
    "bzip2-1.0.6",
];

/// Which build this is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Build {
    /// Built by the Nix package or the AppImage's build, which say from
    /// which commit, and maybe when.
    Release {
        /// At most [`COMMIT_LENGTH`] characters.
        commit: String,
        date: Option<String>,
    },
    /// A plain `cargo build`.
    Development,
}

impl Build {
    /// This binary's build, from what its build set.
    pub(crate) fn current() -> Self {
        Self::of(GIT_COMMIT, BUILD_DATE)
    }

    /// The build `commit` and `date` describe. Blank ones count as unset.
    pub(crate) fn of(commit: Option<&str>, date: Option<&str>) -> Self {
        let present = |value: Option<&str>| {
            value
                .map(str::trim)
                .filter(|value| !value.is_empty())
                .map(str::to_owned)
        };
        match present(commit) {
            Some(commit) => Self::Release {
                commit: commit.chars().take(COMMIT_LENGTH).collect(),
                date: present(date),
            },
            None => Self::Development,
        }
    }

    /// The build in a line: "3f8ee62a1b2c 2026-10-09", or "Development
    /// build".
    pub(crate) fn text(&self) -> String {
        match self {
            Self::Release { commit, date: None } => commit.clone(),
            Self::Release {
                commit,
                date: Some(date),
            } => format!("{commit} {date}"),
            Self::Development => tr("settings-m-about-development-build").to_owned(),
        }
    }
}

/// How Concierge came to be on this machine.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Install {
    AppImage,
    Nix,
    Source,
}

impl Install {
    /// How this process was installed.
    pub(crate) fn current() -> Self {
        let appimage = std::env::var_os("APPIMAGE");
        let executable = std::env::current_exe().ok();
        Self::of(appimage.as_deref(), executable.as_deref())
    }

    /// How a process was installed that has `appimage` for `$APPIMAGE` and
    /// runs `executable`.
    pub(crate) fn of(appimage: Option<&OsStr>, executable: Option<&Path>) -> Self {
        if appimage.is_some_and(|path| !path.is_empty()) {
            Self::AppImage
        } else if executable.is_some_and(|path| path.starts_with("/nix/store")) {
            Self::Nix
        } else {
            Self::Source
        }
    }

    /// The install in words for the About rows and the copied version info.
    pub(crate) fn text(self) -> &'static str {
        match self {
            Self::AppImage => "AppImage",
            Self::Nix => "Nix",
            Self::Source => tr("settings-m-about-install-source"),
        }
    }
}

/// What "Copy version info" copies, and what the report's App section
/// starts with: one fact a line.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct VersionInfo {
    pub(crate) build: Build,
    pub(crate) install: Install,
    pub(crate) app_id: &'static str,
    /// The daemon's version, while connected.
    pub(crate) daemon: Option<String>,
}

impl VersionInfo {
    /// The lines "Copy version info" puts on the clipboard.
    pub(crate) fn text(&self) -> String {
        let build = match &self.build {
            Build::Development => self.build.text(),
            Build::Release { .. } => tr_with(
                "settings-m-about-build-line",
                &[("build", self.build.text().into())],
            ),
        };
        let mut lines = vec![
            format!("Concierge {VERSION}"),
            build,
            tr_with(
                "settings-m-about-installed-line",
                &[("install", self.install.text().into())],
            ),
            tr_with(
                "settings-m-about-app-id-line",
                &[("id", self.app_id.into())],
            ),
        ];
        lines.extend(self.daemon.as_ref().map(|daemon| {
            tr_with(
                "settings-m-about-service-line",
                &[("version", daemon.as_str().into())],
            )
        }));
        lines.join("\n")
    }

    /// The same facts as rows of the report's App section.
    pub(crate) fn section(&self, title: &str) -> Section {
        Section::new(title)
            .row(tr("settings-m-about-row-version"), VERSION)
            .row(tr("settings-m-about-row-build"), self.build.text())
            .row(tr("settings-m-about-row-installed"), self.install.text())
            .row(tr("settings-m-about-row-app-id"), self.app_id)
    }
}

#[cfg(test)]
mod tests {
    use std::ffi::OsStr;
    use std::path::Path;

    use super::{Build, CRATE_LICENSES, Install, VERSION, VersionInfo};

    #[test]
    fn the_appimage_variable_wins_then_the_nix_store_then_source() {
        let store = Path::new("/nix/store/abc-concierge/bin/concierge-app");
        let home = Path::new("/home/me/src/concierge/target/debug/concierge-app");

        assert_eq!(
            Install::of(Some(OsStr::new("/home/me/Concierge.AppImage")), Some(store)),
            Install::AppImage
        );
        assert_eq!(Install::of(None, Some(store)), Install::Nix);
        assert_eq!(
            Install::of(Some(OsStr::new("")), Some(home)),
            Install::Source
        );
        assert_eq!(Install::of(None, None), Install::Source);
    }

    #[test]
    fn a_build_shows_twelve_characters_of_its_commit() {
        let build = Build::of(
            Some("3f8ee62a1b2c3d4e5f60718293a4b5c6d7e8f901"),
            Some("2026-10-09"),
        );

        assert_eq!(build.text(), "3f8ee62a1b2c 2026-10-09");
        assert_eq!(Build::of(Some(" "), Some("2026-10-09")), Build::Development);
        assert_eq!(Build::of(None, None).text(), "Development build");
        assert_eq!(Build::of(Some("unknown"), None).text(), "unknown");
    }

    #[test]
    fn version_info_is_one_fact_a_line() {
        let info = VersionInfo {
            build: Build::Development,
            install: Install::Nix,
            app_id: "dev.ensemblr.concierge",
            daemon: Some("0.1.0".to_owned()),
        };

        assert_eq!(
            info.text(),
            format!(
                "Concierge {VERSION}\nDevelopment build\nInstalled: Nix\n\
                 App id: dev.ensemblr.concierge\nBackground service: 0.1.0"
            )
        );
    }

    /// The licenses `deny.toml` lets the crates carry: every quoted string
    /// in a list in its `[licenses]` table, its allow list and its
    /// exceptions'.
    fn deny_licenses() -> Vec<String> {
        let deny = include_str!("../../../../../../deny.toml");
        let table = deny
            .split("\n[licenses]\n")
            .nth(1)
            .and_then(|rest| rest.split("\n[").next())
            .unwrap();
        table
            .lines()
            .map(|line| line.split('#').next().unwrap_or_default())
            .flat_map(|line| {
                line.split('"')
                    .collect::<Vec<_>>()
                    .chunks(2)
                    .filter_map(|pair| match pair {
                        // A key's own value, such as a crate's name, isn't
                        // a license; the lists' items are.
                        [before, quoted] if !before.trim_end().ends_with('=') => {
                            Some((*quoted).to_owned())
                        }
                        _ => None,
                    })
                    .collect::<Vec<_>>()
            })
            .collect()
    }

    #[test]
    fn deny_toml_is_read_as_its_licenses() {
        let licenses = deny_licenses();

        assert!(licenses.contains(&"MIT".to_owned()));
        assert!(licenses.contains(&"CC0-1.0".to_owned()));
        assert!(!licenses.contains(&"ksni".to_owned()));
    }

    #[test]
    fn about_says_concierge_is_apache_licensed() {
        assert_eq!(super::LICENSE, "Apache License 2.0");
    }

    #[test]
    fn about_names_every_license_deny_toml_allows() {
        let missing: Vec<String> = deny_licenses()
            .into_iter()
            .filter(|license| !CRATE_LICENSES.contains(&license.as_str()))
            .collect();

        assert_eq!(missing, Vec::<String>::new(), "add these to CRATE_LICENSES");
    }
}
