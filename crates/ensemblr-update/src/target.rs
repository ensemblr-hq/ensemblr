//! Which app, platform and architecture an update is for, and the names the
//! release gives that combination's assets (ADR 0220).

use std::fmt;
use std::str::FromStr;

/// One of the two apps the crate updates.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum App {
    /// Ensemblr, whose feed documents keep Ensemblr 0.2's names.
    Ensemblr,
    /// Concierge, whose feed documents carry a `concierge-` prefix.
    Concierge,
}

/// The operating system a build is for, spelled as the feed names it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Platform {
    /// macOS, shipped as a zipped `.app`.
    Darwin,
    /// Linux, shipped as an AppImage.
    Linux,
}

/// The processor architecture a build is for, spelled as the feed names it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Arch {
    /// Apple silicon, or 64-bit ARM.
    Arm64,
    /// Intel, or 64-bit x86.
    X64,
}

/// A platform and architecture the release ships.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Target {
    platform: Platform,
    arch: Arch,
}

/// What a name or a combination that isn't shipped fails with.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum TargetError {
    /// A word that names no app, platform or architecture.
    #[error("`{0}` is not a known app, platform or architecture")]
    Unknown(String),
    /// A platform and architecture the release has no build for.
    #[error("there is no {platform} build for {arch}")]
    Unsupported {
        /// The platform asked for.
        platform: Platform,
        /// The architecture asked for.
        arch: Arch,
    },
}

impl App {
    /// The app's lowercase name, as the feed writer's `--app` spells it.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Ensemblr => "ensemblr",
            Self::Concierge => "concierge",
        }
    }

    /// The app's display name, also used for its macOS bundle.
    #[must_use]
    pub const fn product(self) -> &'static str {
        match self {
            Self::Ensemblr => "Ensemblr",
            Self::Concierge => "Concierge",
        }
    }

    /// The release filename prefix. Ensemblr sorts first for older installers
    /// that pick the first matching asset in a case-insensitive list.
    const fn asset_prefix(self) -> &'static str {
        match self {
            Self::Ensemblr => "Ensemblr",
            Self::Concierge => "EnsemblrConcierge",
        }
    }

    /// The folder a macOS release holds the app in, `Ensemblr.app` or
    /// `Concierge.app`.
    #[must_use]
    pub fn bundle_name(self) -> String {
        format!("{}.app", self.product())
    }

    /// The name of the feed document for `target`, a release asset whose name
    /// Ensemblr 0.2 froze for itself and Concierge copies with a prefix.
    #[must_use]
    pub fn feed_document_name(self, target: Target) -> String {
        let prefix = match self {
            Self::Ensemblr => "",
            Self::Concierge => "concierge-",
        };
        format!("{prefix}update-{target}.json")
    }

    /// The name of the asset an update installs for `target` at `version`: the
    /// zipped bundle on macOS, the AppImage on Linux.
    #[must_use]
    pub fn artifact_name(self, version: &str, target: Target) -> String {
        let prefix = self.asset_prefix();
        match target.platform {
            Platform::Darwin => format!("{prefix}-{version}-darwin-{}.zip", target.arch),
            Platform::Linux => format!("{prefix}-{version}-x86_64.AppImage"),
        }
    }

    /// The name of the minisign signature that sits beside `artifact`.
    #[must_use]
    pub fn signature_name(artifact: &str) -> String {
        format!("{artifact}.minisig")
    }

    /// The name of the disk image a person downloads by hand for `target`, for
    /// the link shown when an update can't be installed in place.
    #[must_use]
    pub fn dmg_name(self, version: &str, target: Target) -> String {
        format!("{}-{version}-{}.dmg", self.asset_prefix(), target.arch)
    }
}

impl Target {
    /// A target, if the release ships it: macOS on either architecture, Linux
    /// on x64 only.
    ///
    /// # Errors
    ///
    /// [`TargetError::Unsupported`] for Linux on arm64.
    pub const fn new(platform: Platform, arch: Arch) -> Result<Self, TargetError> {
        match (platform, arch) {
            (Platform::Linux, Arch::Arm64) => Err(TargetError::Unsupported { platform, arch }),
            _ => Ok(Self { platform, arch }),
        }
    }

    /// The target this build runs on, or `None` when the release ships none
    /// for it.
    #[must_use]
    pub fn current() -> Option<Self> {
        let platform = if cfg!(target_os = "macos") {
            Platform::Darwin
        } else if cfg!(target_os = "linux") {
            Platform::Linux
        } else {
            return None;
        };
        let arch = if cfg!(target_arch = "aarch64") {
            Arch::Arm64
        } else if cfg!(target_arch = "x86_64") {
            Arch::X64
        } else {
            return None;
        };
        Self::new(platform, arch).ok()
    }

    /// The operating system.
    #[must_use]
    pub const fn platform(self) -> Platform {
        self.platform
    }

    /// The architecture.
    #[must_use]
    pub const fn arch(self) -> Arch {
        self.arch
    }
}

impl fmt::Display for App {
    /// Writes the app's lowercase name.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

impl fmt::Display for Platform {
    /// Writes `darwin` or `linux`.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Darwin => "darwin",
            Self::Linux => "linux",
        })
    }
}

impl fmt::Display for Arch {
    /// Writes `arm64` or `x64`.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Arm64 => "arm64",
            Self::X64 => "x64",
        })
    }
}

impl fmt::Display for Target {
    /// Writes `<platform>-<arch>`, as the feed documents' names do.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}-{}", self.platform, self.arch)
    }
}

impl FromStr for App {
    type Err = TargetError;

    /// Reads `ensemblr` or `concierge`.
    fn from_str(text: &str) -> Result<Self, Self::Err> {
        match text {
            "ensemblr" => Ok(Self::Ensemblr),
            "concierge" => Ok(Self::Concierge),
            other => Err(TargetError::Unknown(other.to_owned())),
        }
    }
}

impl FromStr for Platform {
    type Err = TargetError;

    /// Reads `darwin` or `linux`.
    fn from_str(text: &str) -> Result<Self, Self::Err> {
        match text {
            "darwin" => Ok(Self::Darwin),
            "linux" => Ok(Self::Linux),
            other => Err(TargetError::Unknown(other.to_owned())),
        }
    }
}

impl FromStr for Arch {
    type Err = TargetError;

    /// Reads `arm64` or `x64`.
    fn from_str(text: &str) -> Result<Self, Self::Err> {
        match text {
            "arm64" => Ok(Self::Arm64),
            "x64" => Ok(Self::X64),
            other => Err(TargetError::Unknown(other.to_owned())),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A target the release ships, which a test knows `platform` and `arch`
    /// make.
    fn target(platform: Platform, arch: Arch) -> Target {
        Target::new(platform, arch).expect("shipped target")
    }

    #[test]
    fn ensemblr_feed_documents_keep_electron_zero_two_names() {
        let names: Vec<_> = [
            target(Platform::Darwin, Arch::Arm64),
            target(Platform::Darwin, Arch::X64),
            target(Platform::Linux, Arch::X64),
        ]
        .map(|t| App::Ensemblr.feed_document_name(t))
        .into();
        assert_eq!(
            names,
            [
                "update-darwin-arm64.json",
                "update-darwin-x64.json",
                "update-linux-x64.json"
            ]
        );
    }

    #[test]
    fn concierge_feed_documents_carry_a_prefix() {
        let name = App::Concierge.feed_document_name(target(Platform::Darwin, Arch::X64));
        assert_eq!(name, "concierge-update-darwin-x64.json");
    }

    /// Checks the download names and the Concierge bundle name.
    #[test]
    fn artifacts_are_named_as_the_release_contract_says() {
        let mac = target(Platform::Darwin, Arch::Arm64);
        let intel = target(Platform::Darwin, Arch::X64);
        let linux = target(Platform::Linux, Arch::X64);
        let cases = [
            (
                App::Ensemblr.artifact_name("0.3.0", mac),
                "Ensemblr-0.3.0-darwin-arm64.zip",
            ),
            (
                App::Concierge.artifact_name("0.3.0", linux),
                "EnsemblrConcierge-0.3.0-x86_64.AppImage",
            ),
            (
                App::signature_name("Ensemblr-0.3.0-darwin-arm64.zip"),
                "Ensemblr-0.3.0-darwin-arm64.zip.minisig",
            ),
            (
                App::Concierge.dmg_name("0.3.0", intel),
                "EnsemblrConcierge-0.3.0-x64.dmg",
            ),
            (App::Concierge.bundle_name(), "Concierge.app"),
        ];
        for (found, expected) in cases {
            assert_eq!(found, expected);
        }
    }

    #[test]
    fn linux_on_arm64_is_not_shipped() {
        assert_eq!(
            Target::new(Platform::Linux, Arch::Arm64),
            Err(TargetError::Unsupported {
                platform: Platform::Linux,
                arch: Arch::Arm64
            })
        );
    }

    #[test]
    fn names_parse_and_unknown_words_are_typed_errors() {
        assert_eq!("concierge".parse::<App>(), Ok(App::Concierge));
        assert_eq!("darwin".parse::<Platform>(), Ok(Platform::Darwin));
        assert_eq!("x64".parse::<Arch>(), Ok(Arch::X64));
        assert_eq!(
            "windows".parse::<Platform>(),
            Err(TargetError::Unknown("windows".to_owned()))
        );
    }
}
