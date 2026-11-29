//! What one build of an app knows about itself (ADR 0127, ADR 0218): who may
//! replace it. Both apps read it from here, so they share one definition.
//!
//! The answer is a build input, never a runtime guess. The release scripts,
//! Nix and Homebrew set `ENSEMBLR_BUILD_CHANNEL=release` while compiling, and
//! a package manager adds `ENSEMBLR_BUILD_PACKAGE_MANAGER`. A build that sets
//! neither is a developer build.

/// The one value `ENSEMBLR_BUILD_CHANNEL` may hold.
const RELEASE_CHANNEL: &str = "release";

/// Variables the AppImage launcher uses for extracted installs.
pub const APPIMAGE_LAUNCH_MODE: [&str; 2] = ["APPIMAGE_EXTRACT_AND_RUN", "NO_CLEANUP"];

/// The package manager that owns updates for a packaged build.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "snake_case"))]
pub enum PackageManager {
    /// A Nix derivation, profile or system generation.
    Nix,
    /// A Homebrew cask or formula.
    Homebrew,
}

/// Who is allowed to replace this build.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(
    feature = "serde",
    serde(tag = "owner", content = "package_manager", rename_all = "snake_case")
)]
pub enum UpdatePolicy {
    /// A developer owns the binary directly, and it never updates itself.
    Developer,
    /// The package manager owns the binary and all updates.
    ManagedExternally(PackageManager),
    /// A release build that replaces itself from the project's feed.
    SelfUpdating,
}

impl UpdatePolicy {
    /// The policy fixed into this crate by the build, from
    /// `ENSEMBLR_BUILD_CHANNEL` and `ENSEMBLR_BUILD_PACKAGE_MANAGER`:
    /// `release` alone is [`UpdatePolicy::SelfUpdating`], `release` with a
    /// package manager is [`UpdatePolicy::ManagedExternally`], and no channel
    /// is [`UpdatePolicy::Developer`].
    #[must_use]
    pub const fn built() -> Self {
        BUILT
    }

    /// The policy for a channel and package manager as the build variables
    /// spell them, or `None` for a value the build doesn't know or a package
    /// manager without the `release` channel.
    #[must_use]
    pub const fn from_build(channel: Option<&str>, package_manager: Option<&str>) -> Option<Self> {
        match (channel, package_manager) {
            (None, None) => Some(Self::Developer),
            (Some(channel), package_manager) if const_eq(channel, RELEASE_CHANNEL) => {
                match package_manager {
                    None => Some(Self::SelfUpdating),
                    Some(value) if const_eq(value, "nix") => {
                        Some(Self::ManagedExternally(PackageManager::Nix))
                    }
                    Some(value) if const_eq(value, "homebrew") => {
                        Some(Self::ManagedExternally(PackageManager::Homebrew))
                    }
                    Some(_) => None,
                }
            }
            (None, Some(_)) | (Some(_), _) => None,
        }
    }
}

const BUILT_POLICY: Option<UpdatePolicy> = UpdatePolicy::from_build(
    option_env!("ENSEMBLR_BUILD_CHANNEL"),
    option_env!("ENSEMBLR_BUILD_PACKAGE_MANAGER"),
);

const _: () = assert!(
    BUILT_POLICY.is_some(),
    "ENSEMBLR_BUILD_CHANNEL must be unset or `release`, ENSEMBLR_BUILD_PACKAGE_MANAGER must be \
     unset, `nix` or `homebrew`, and a package manager needs the `release` channel"
);

const BUILT: UpdatePolicy = match BUILT_POLICY {
    Some(policy) => policy,
    None => UpdatePolicy::Developer,
};

/// Whether two strings are equal, in a `const` context.
#[expect(
    clippy::indexing_slicing,
    reason = "equal lengths and the loop bound prove both byte indexes are in range"
)]
const fn const_eq(left: &str, right: &str) -> bool {
    let left = left.as_bytes();
    let right = right.as_bytes();
    if left.len() != right.len() {
        return false;
    }
    let mut index = 0;
    while index < left.len() {
        if left[index] != right[index] {
            return false;
        }
        index += 1;
    }
    true
}

#[cfg(test)]
mod tests {
    use super::{PackageManager, UpdatePolicy};

    #[test]
    fn no_channel_is_a_developer_build() {
        assert_eq!(
            UpdatePolicy::from_build(None, None),
            Some(UpdatePolicy::Developer)
        );
    }

    #[test]
    fn release_alone_updates_itself() {
        assert_eq!(
            UpdatePolicy::from_build(Some("release"), None),
            Some(UpdatePolicy::SelfUpdating)
        );
    }

    #[test]
    fn release_with_a_package_manager_is_managed_by_it() {
        assert_eq!(
            UpdatePolicy::from_build(Some("release"), Some("nix")),
            Some(UpdatePolicy::ManagedExternally(PackageManager::Nix))
        );
        assert_eq!(
            UpdatePolicy::from_build(Some("release"), Some("homebrew")),
            Some(UpdatePolicy::ManagedExternally(PackageManager::Homebrew))
        );
    }

    #[test]
    fn anything_else_is_refused() {
        for (channel, package_manager) in [
            (Some("dev"), None),
            (Some("Release"), None),
            (Some(""), None),
            (Some("release"), Some("apt")),
            (None, Some("nix")),
            (Some("dev"), Some("nix")),
        ] {
            assert_eq!(
                UpdatePolicy::from_build(channel, package_manager),
                None,
                "{channel:?} {package_manager:?}"
            );
        }
    }

    #[test]
    fn this_build_follows_its_variables() {
        let expected = UpdatePolicy::from_build(
            option_env!("ENSEMBLR_BUILD_CHANNEL"),
            option_env!("ENSEMBLR_BUILD_PACKAGE_MANAGER"),
        );
        assert_eq!(Some(UpdatePolicy::built()), expected);
    }
}
