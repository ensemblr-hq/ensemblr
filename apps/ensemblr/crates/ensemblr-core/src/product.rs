//! The identity compiled into one Ensemblr build (ADR 0127).
//!
//! Product identity is a build input, never a runtime guess.  A package
//! manager sets the two `ENSEMBLR_BUILD_*` variables while compiling; an
//! ordinary developer build leaves both unset.

use serde::{Deserialize, Serialize};

/// Which independently installable Ensemblr a build belongs to.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Channel {
    /// The stable product.
    Release,
    /// The pre-release product, kept beside Release.
    Canary,
    /// A checkout's developer build.
    Dev,
}

/// The package manager that owns updates for a packaged build.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PackageManager {
    /// A Nix derivation, profile or system generation.
    Nix,
    /// A Homebrew cask or formula.
    Homebrew,
}

/// Who is allowed to replace this build.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(tag = "owner", content = "package_manager", rename_all = "snake_case")]
pub enum UpdatePolicy {
    /// A developer owns the binary directly.
    Developer,
    /// The package manager owns the binary and all updates.
    ManagedExternally(PackageManager),
}

/// The product identity attached to the daemon and every client.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct Product {
    /// Its install channel.
    pub channel: Channel,
    /// Who updates it.
    pub update_policy: UpdatePolicy,
}

/// Exact variable names owned by one channel.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ProductEnvironment {
    /// Move every place under this directory.
    pub dirs: &'static str,
    /// Replace the root directory.
    pub root: &'static str,
    /// Replace the config directory.
    pub config_dir: &'static str,
    /// Replace the data directory.
    pub data_dir: &'static str,
    /// Replace the daemon socket.
    pub socket: &'static str,
    /// Override the daemon log filter.
    pub log: &'static str,
    /// Override the daemon log file.
    pub log_file: &'static str,
    /// Disable discovery of installed Harnesses when set to `0`.
    pub harnesses: &'static str,
    /// Enable the fake Harness.
    pub fake_harness: &'static str,
    /// Locate fake Harness scripts.
    pub fake_scripts: &'static str,
    /// Set fake Harness playback rate.
    pub fake_rate: &'static str,
    /// Set the fake Harness seed.
    pub fake_seed: &'static str,
    /// Set fake Harness stamp frequency.
    pub fake_stamp_every: &'static str,
    /// Set fake Harness stall duration.
    pub fake_stall_ms: &'static str,
    /// Let the fake Harness execute scripted Bash calls.
    pub fake_exec_bash: &'static str,
    /// Route scripted control calls through the control server.
    pub fake_control: &'static str,
    /// Enable the fake Linear service.
    pub fake_linear: &'static str,
    /// Tell clients that the fake Linear service is enabled.
    pub fake_linear_client: &'static str,
}

impl ProductEnvironment {
    /// Every variable a client may pass to the daemon, exactly.
    #[must_use]
    pub const fn variables(self) -> [&'static str; 18] {
        [
            self.dirs,
            self.root,
            self.config_dir,
            self.data_dir,
            self.socket,
            self.log,
            self.log_file,
            self.harnesses,
            self.fake_harness,
            self.fake_scripts,
            self.fake_rate,
            self.fake_seed,
            self.fake_stamp_every,
            self.fake_stall_ms,
            self.fake_exec_bash,
            self.fake_control,
            self.fake_linear,
            self.fake_linear_client,
        ]
    }
}

/// All names and default path components owned by one channel.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ChannelSpec {
    /// Desktop application identifier.
    pub app_id: &'static str,
    /// Default directory directly under the home directory.
    pub root_dir: &'static str,
    /// XDG config, data and runtime directory name.
    pub xdg_dir: &'static str,
    /// macOS Application Support directory name.
    pub mac_support_dir: &'static str,
    /// Prefix used by the channel's private runtime variables.
    pub env_prefix: &'static str,
    /// systemd unit and keyring service base name.
    pub service_name: &'static str,
    /// Exact runtime variables.
    pub environment: ProductEnvironment,
}

impl Channel {
    /// The complete identity table for this channel.
    #[must_use]
    pub const fn spec(self) -> ChannelSpec {
        match self {
            Self::Release => ChannelSpec {
                app_id: "dev.soldunov.ensemblr",
                root_dir: "Ensemblr",
                xdg_dir: "ensemblr",
                mac_support_dir: "Ensemblr",
                env_prefix: "ENSEMBLR_",
                service_name: "ensemblr",
                environment: release_environment(),
            },
            Self::Canary => ChannelSpec {
                app_id: "dev.soldunov.ensemblr-canary",
                root_dir: "Ensemblr-canary",
                xdg_dir: "ensemblr-canary",
                mac_support_dir: "Ensemblr Canary",
                env_prefix: "ENSEMBLR_CANARY_",
                service_name: "ensemblr-canary",
                environment: canary_environment(),
            },
            Self::Dev => ChannelSpec {
                app_id: "dev.soldunov.ensemblr-next",
                root_dir: "Ensemblr-next",
                xdg_dir: "ensemblr-next",
                mac_support_dir: "Ensemblr Next",
                env_prefix: "ENSEMBLR_NEXT_",
                service_name: "ensemblr-next",
                environment: dev_environment(),
            },
        }
    }
}

impl Product {
    /// The identity of an ordinary build from a checkout.
    #[must_use]
    pub const fn development() -> Self {
        Self {
            channel: Channel::Dev,
            update_policy: UpdatePolicy::Developer,
        }
    }

    /// The identity fixed into this crate by the build.
    #[must_use]
    pub const fn built() -> Self {
        BUILT_PRODUCT
    }
}

const BUILT_CHANNEL: Option<Channel> = parse_channel(option_env!("ENSEMBLR_BUILD_CHANNEL"));
const BUILT_PACKAGE_MANAGER: Option<UpdatePolicy> =
    parse_package_manager(option_env!("ENSEMBLR_BUILD_PACKAGE_MANAGER"));

const _: () = assert!(BUILT_CHANNEL.is_some(), "unknown ENSEMBLR_BUILD_CHANNEL");
const _: () = assert!(
    BUILT_PACKAGE_MANAGER.is_some(),
    "unknown ENSEMBLR_BUILD_PACKAGE_MANAGER"
);
const _: () = assert!(
    option_env!("ENSEMBLR_BUILD_PACKAGE_MANAGER").is_none()
        || option_env!("ENSEMBLR_BUILD_CHANNEL").is_some(),
    "ENSEMBLR_BUILD_CHANNEL must be set for a packaged build"
);

const BUILT_PRODUCT: Product = Product {
    channel: match BUILT_CHANNEL {
        Some(channel) => channel,
        None => Channel::Dev,
    },
    update_policy: match BUILT_PACKAGE_MANAGER {
        Some(update_policy) => update_policy,
        None => UpdatePolicy::Developer,
    },
};

const fn parse_channel(value: Option<&str>) -> Option<Channel> {
    match value {
        None => Some(Channel::Dev),
        Some(value) if const_eq(value, "release") => Some(Channel::Release),
        Some(value) if const_eq(value, "canary") => Some(Channel::Canary),
        Some(value) if const_eq(value, "dev") => Some(Channel::Dev),
        Some(_) => None,
    }
}

const fn parse_package_manager(value: Option<&str>) -> Option<UpdatePolicy> {
    match value {
        None => Some(UpdatePolicy::Developer),
        Some(value) if const_eq(value, "nix") => {
            Some(UpdatePolicy::ManagedExternally(PackageManager::Nix))
        }
        Some(value) if const_eq(value, "homebrew") => {
            Some(UpdatePolicy::ManagedExternally(PackageManager::Homebrew))
        }
        Some(_) => None,
    }
}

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

const fn release_environment() -> ProductEnvironment {
    ProductEnvironment {
        dirs: "ENSEMBLR_DIRS",
        root: "ENSEMBLR_ROOT",
        config_dir: "ENSEMBLR_CONFIG_DIR",
        data_dir: "ENSEMBLR_DATA_DIR",
        socket: "ENSEMBLR_SOCKET",
        log: "ENSEMBLR_LOG",
        log_file: "ENSEMBLR_LOG_FILE",
        harnesses: "ENSEMBLR_HARNESSES",
        fake_harness: "ENSEMBLR_FAKE_HARNESS",
        fake_scripts: "ENSEMBLR_FAKE_SCRIPTS",
        fake_rate: "ENSEMBLR_FAKE_RATE",
        fake_seed: "ENSEMBLR_FAKE_SEED",
        fake_stamp_every: "ENSEMBLR_FAKE_STAMP_EVERY",
        fake_stall_ms: "ENSEMBLR_FAKE_STALL_MS",
        fake_exec_bash: "ENSEMBLR_FAKE_EXEC_BASH",
        fake_control: "ENSEMBLR_FAKE_CONTROL",
        fake_linear: "ENSEMBLR_FAKE_LINEAR",
        fake_linear_client: "ENSEMBLR_FAKE_LINEAR_CLIENT",
    }
}

const fn canary_environment() -> ProductEnvironment {
    ProductEnvironment {
        dirs: "ENSEMBLR_CANARY_DIRS",
        root: "ENSEMBLR_CANARY_ROOT",
        config_dir: "ENSEMBLR_CANARY_CONFIG_DIR",
        data_dir: "ENSEMBLR_CANARY_DATA_DIR",
        socket: "ENSEMBLR_CANARY_SOCKET",
        log: "ENSEMBLR_CANARY_LOG",
        log_file: "ENSEMBLR_CANARY_LOG_FILE",
        harnesses: "ENSEMBLR_CANARY_HARNESSES",
        fake_harness: "ENSEMBLR_CANARY_FAKE_HARNESS",
        fake_scripts: "ENSEMBLR_CANARY_FAKE_SCRIPTS",
        fake_rate: "ENSEMBLR_CANARY_FAKE_RATE",
        fake_seed: "ENSEMBLR_CANARY_FAKE_SEED",
        fake_stamp_every: "ENSEMBLR_CANARY_FAKE_STAMP_EVERY",
        fake_stall_ms: "ENSEMBLR_CANARY_FAKE_STALL_MS",
        fake_exec_bash: "ENSEMBLR_CANARY_FAKE_EXEC_BASH",
        fake_control: "ENSEMBLR_CANARY_FAKE_CONTROL",
        fake_linear: "ENSEMBLR_CANARY_FAKE_LINEAR",
        fake_linear_client: "ENSEMBLR_CANARY_FAKE_LINEAR_CLIENT",
    }
}

const fn dev_environment() -> ProductEnvironment {
    ProductEnvironment {
        dirs: "ENSEMBLR_NEXT_DIRS",
        root: "ENSEMBLR_NEXT_ROOT",
        config_dir: "ENSEMBLR_NEXT_CONFIG_DIR",
        data_dir: "ENSEMBLR_NEXT_DATA_DIR",
        socket: "ENSEMBLR_NEXT_SOCKET",
        log: "ENSEMBLR_NEXT_LOG",
        log_file: "ENSEMBLR_NEXT_LOG_FILE",
        harnesses: "ENSEMBLR_NEXT_HARNESSES",
        fake_harness: "ENSEMBLR_NEXT_FAKE_HARNESS",
        fake_scripts: "ENSEMBLR_NEXT_FAKE_SCRIPTS",
        fake_rate: "ENSEMBLR_NEXT_FAKE_RATE",
        fake_seed: "ENSEMBLR_NEXT_FAKE_SEED",
        fake_stamp_every: "ENSEMBLR_NEXT_FAKE_STAMP_EVERY",
        fake_stall_ms: "ENSEMBLR_NEXT_FAKE_STALL_MS",
        fake_exec_bash: "ENSEMBLR_NEXT_FAKE_EXEC_BASH",
        fake_control: "ENSEMBLR_NEXT_FAKE_CONTROL",
        fake_linear: "ENSEMBLR_NEXT_FAKE_LINEAR",
        fake_linear_client: "ENSEMBLR_NEXT_FAKE_LINEAR_CLIENT",
    }
}

#[cfg(test)]
mod tests {
    use super::{Channel, PackageManager, Product, UpdatePolicy};

    #[test]
    fn the_channel_table_has_every_independent_identity() {
        let release = Channel::Release.spec();
        assert_eq!(release.app_id, "dev.soldunov.ensemblr");
        assert_eq!(release.root_dir, "Ensemblr");
        assert_eq!(release.xdg_dir, "ensemblr");
        assert_eq!(release.env_prefix, "ENSEMBLR_");
        assert_eq!(release.service_name, "ensemblr");

        let canary = Channel::Canary.spec();
        assert_eq!(canary.app_id, "dev.soldunov.ensemblr-canary");
        assert_eq!(canary.environment.root, "ENSEMBLR_CANARY_ROOT");

        let dev = Channel::Dev.spec();
        assert_eq!(dev.app_id, "dev.soldunov.ensemblr-next");
        assert_eq!(dev.environment.root, "ENSEMBLR_NEXT_ROOT");
    }

    #[test]
    fn an_unowned_build_is_the_development_product() {
        assert_eq!(
            Product::development(),
            Product {
                channel: Channel::Dev,
                update_policy: UpdatePolicy::Developer,
            }
        );
        if option_env!("ENSEMBLR_BUILD_CHANNEL").is_none()
            && option_env!("ENSEMBLR_BUILD_PACKAGE_MANAGER").is_none()
        {
            assert_eq!(Product::built(), Product::development());
        }
    }

    #[test]
    fn package_manager_is_a_serializable_fact() {
        assert_eq!(
            serde_json::to_string(&UpdatePolicy::ManagedExternally(PackageManager::Nix)).unwrap(),
            r#"{"owner":"managed_externally","package_manager":"nix"}"#
        );
    }
}
