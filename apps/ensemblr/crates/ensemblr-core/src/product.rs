//! The identity compiled into one Ensemblr build (ADR 0127, ADR 0218).
//!
//! Ensemblr has one set of names, `dev.ensemblr.app` and `~/Ensemblr` among
//! them. What a build knows about itself is who may replace it, and
//! `ensemblr_base::build` computes that from the two `ENSEMBLR_BUILD_*`
//! variables the release scripts and package managers set while compiling;
//! an ordinary developer build leaves both unset.

use std::sync::OnceLock;

use serde::{Deserialize, Serialize};

pub use ensemblr_base::build::{PackageManager, UpdatePolicy};

/// Which independently installable Ensemblr a build belongs to. Ensemblr has
/// one, the product users install; a checkout's own build runs under the same
/// names, in a scratch root chosen by the build (ADR 0218).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Channel {
    /// The product.
    Release,
}

impl std::fmt::Display for Channel {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::Release => "release",
        })
    }
}

/// The product identity attached to the daemon and every client.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct Product {
    /// Its install channel.
    pub channel: Channel,
    /// Who updates it.
    pub update_policy: UpdatePolicy,
}

/// Exact variable names a client may pass to the daemon.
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
    /// Replace the keyring service name that scopes every stored secret.
    pub keyring_service: &'static str,
    /// Override the daemon log filter.
    pub log: &'static str,
    /// Override the daemon log file.
    pub log_file: &'static str,
    /// Disable discovery of installed Harnesses when set to `0`.
    pub harnesses: &'static str,
    /// Move the ports new Workspaces get, as `FROM-TO` (ADR 0196).
    pub port_range: &'static str,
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
    /// Every variable a client may pass to the daemon, exactly. None of them
    /// is a Workspace variable (`crate::env::workspace_variables`), and the
    /// daemon never exports one to a process it starts.
    #[must_use]
    pub const fn variables(self) -> [&'static str; 20] {
        [
            self.dirs,
            self.root,
            self.config_dir,
            self.data_dir,
            self.socket,
            self.keyring_service,
            self.log,
            self.log_file,
            self.harnesses,
            self.port_range,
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

/// All names and default path components of the product.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ChannelSpec {
    /// Desktop application identifier.
    pub app_id: &'static str,
    /// Default directory directly under the home directory.
    pub root_dir: &'static str,
    /// XDG config and runtime directory name.
    pub xdg_dir: &'static str,
    /// XDG data directory name, separate from the 0.2 installer directory.
    pub xdg_data_dir: &'static str,
    /// macOS Application Support directory name.
    pub mac_support_dir: &'static str,
    /// Prefix used by the runtime variables.
    pub env_prefix: &'static str,
    /// systemd unit name base and default keyring service name.
    pub service_name: &'static str,
    /// Exact runtime variables.
    pub environment: ProductEnvironment,
}

impl Channel {
    /// The installed channel's default TCP port in a Fleet (ADR 0192).
    #[must_use]
    pub const fn fleet_port(self) -> u16 {
        match self {
            Self::Release => 7362,
        }
    }

    /// The complete identity table.
    #[must_use]
    pub const fn spec(self) -> ChannelSpec {
        match self {
            Self::Release => ChannelSpec {
                app_id: "dev.ensemblr.app",
                root_dir: "Ensemblr",
                xdg_dir: "ensemblr",
                xdg_data_dir: "dev.ensemblr.app",
                mac_support_dir: "Ensemblr",
                env_prefix: "ENSEMBLR_",
                service_name: "ensemblr",
                environment: environment(),
            },
        }
    }
}

impl Product {
    /// The identity of an ordinary build from a checkout: never updates
    /// itself.
    #[must_use]
    pub const fn development() -> Self {
        Self {
            channel: Channel::Release,
            update_policy: UpdatePolicy::Developer,
        }
    }

    /// Whether the release scripts or a package manager made this build: the
    /// only kind that may move an Ensemblr 0.2 installation, since a
    /// developer build runs in a scratch root and must never touch the real
    /// one (ADR 0218).
    #[must_use]
    pub const fn is_release_build(self) -> bool {
        !matches!(self.update_policy, UpdatePolicy::Developer)
    }

    /// The default TCP port for this product's Fleet listener (ADR 0192, ADR 0218).
    #[must_use]
    pub const fn fleet_port(self) -> u16 {
        if self.is_release_build() {
            self.channel.fleet_port()
        } else {
            7363
        }
    }

    /// The identity fixed into this crate by the build.
    #[must_use]
    pub const fn built() -> Self {
        Self {
            channel: Channel::Release,
            update_policy: UpdatePolicy::built(),
        }
    }
}

/// A developer build cannot use the installed app's keyring service.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[error("the keyring service belongs to the installed Ensemblr app")]
pub struct InstalledKeyring;

/// The keyring service for `product`, taking the process's explicit
/// override when set. The override is read once per process.
///
/// # Errors
///
/// [`InstalledKeyring`] when a developer build selects the installed service.
pub fn keyring_service(product: Product) -> Result<&'static str, InstalledKeyring> {
    static OVERRIDE: OnceLock<Option<String>> = OnceLock::new();
    let named = OVERRIDE
        .get_or_init(|| std::env::var(product.channel.spec().environment.keyring_service).ok());
    service_named(product, named.as_deref())
}

/// The service for `product` with an optional override `value`.
fn service_named(product: Product, value: Option<&str>) -> Result<&str, InstalledKeyring> {
    let installed = product.channel.spec().service_name;
    let default = if product.is_release_build() {
        installed
    } else {
        "ensemblr-local"
    };
    let service = value.filter(|value| !value.is_empty()).unwrap_or(default);
    if !product.is_release_build() && service.eq_ignore_ascii_case(installed) {
        return Err(InstalledKeyring);
    }
    Ok(service)
}

/// Environment names the product accepts.
const fn environment() -> ProductEnvironment {
    ProductEnvironment {
        dirs: "ENSEMBLR_DIRS",
        root: "ENSEMBLR_ROOT",
        config_dir: "ENSEMBLR_CONFIG_DIR",
        data_dir: "ENSEMBLR_DATA_DIR",
        socket: "ENSEMBLR_SOCKET",
        keyring_service: "ENSEMBLR_KEYRING_SERVICE",
        log: "ENSEMBLR_LOG",
        log_file: "ENSEMBLR_LOG_FILE",
        harnesses: "ENSEMBLR_HARNESSES",
        port_range: "ENSEMBLR_PORT_RANGE",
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

#[cfg(test)]
mod tests {
    use super::{Channel, PackageManager, Product, UpdatePolicy, service_named};

    /// Developer Fleet listeners can coexist with installed listeners.
    #[test]
    fn the_developer_fleet_port_is_7363() {
        assert_eq!(Product::development().fleet_port(), 7363);
    }

    /// Installed Fleet listeners keep the Release port.
    #[test]
    fn the_release_fleet_port_is_7362() {
        assert_eq!(
            Product {
                channel: Channel::Release,
                update_policy: UpdatePolicy::SelfUpdating,
            }
            .fleet_port(),
            7362
        );
    }

    /// Checks the names and paths used by the sole installed channel.
    #[test]
    fn the_product_has_one_identity() {
        let release = Channel::Release.spec();
        assert_eq!(release.app_id, "dev.ensemblr.app");
        assert_eq!(release.root_dir, "Ensemblr");
        assert_eq!(release.xdg_dir, "ensemblr");
        assert_eq!(release.xdg_data_dir, "dev.ensemblr.app");
        assert_eq!(release.mac_support_dir, "Ensemblr");
        assert_eq!(release.env_prefix, "ENSEMBLR_");
        assert_eq!(release.service_name, "ensemblr");
        assert_eq!(release.environment.root, "ENSEMBLR_ROOT");
        assert_eq!(
            release.environment.keyring_service,
            "ENSEMBLR_KEYRING_SERVICE"
        );
    }

    /// Developer builds default to their own service and refuse the installed one.
    #[test]
    fn developer_secrets_stay_off_the_installed_keyring_service() {
        let installed = Product {
            channel: Channel::Release,
            update_policy: UpdatePolicy::SelfUpdating,
        };
        let developer = Product::development();
        assert_eq!(service_named(installed, None), Ok("ensemblr"));
        assert_eq!(service_named(developer, None), Ok("ensemblr-local"));
        assert_eq!(service_named(developer, Some("")), Ok("ensemblr-local"));
        assert_eq!(service_named(developer, Some("scratch")), Ok("scratch"));
        assert!(service_named(developer, Some("ENSEMBLR")).is_err());
    }

    #[test]
    fn a_client_passes_the_port_range_and_the_keyring_service_on() {
        let variables = Channel::Release.spec().environment.variables();

        assert!(variables.contains(&"ENSEMBLR_PORT_RANGE"));
        assert!(variables.contains(&"ENSEMBLR_KEYRING_SERVICE"));
    }

    #[test]
    fn every_override_name_is_distinct_and_has_the_one_prefix() {
        let variables = Channel::Release.spec().environment.variables();

        for (index, name) in variables.iter().enumerate() {
            assert!(name.starts_with("ENSEMBLR_"), "{name}");
            assert!(!name.contains("NEXT"), "{name}");
            assert!(!variables[..index].contains(name), "{name} is listed twice");
        }
    }

    #[test]
    fn an_unowned_build_is_the_development_product() {
        assert_eq!(
            Product::development(),
            Product {
                channel: Channel::Release,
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
    fn only_a_build_the_release_scripts_or_a_package_manager_made_is_a_release_build() {
        let with = |update_policy| Product {
            channel: Channel::Release,
            update_policy,
        };

        assert!(!with(UpdatePolicy::Developer).is_release_build());
        assert!(with(UpdatePolicy::SelfUpdating).is_release_build());
        assert!(with(UpdatePolicy::ManagedExternally(PackageManager::Nix)).is_release_build());
    }

    #[test]
    fn the_update_policy_is_a_serializable_fact() {
        assert_eq!(
            serde_json::to_string(&UpdatePolicy::ManagedExternally(PackageManager::Nix)).unwrap(),
            r#"{"owner":"managed_externally","package_manager":"nix"}"#
        );
        assert_eq!(
            serde_json::to_string(&UpdatePolicy::SelfUpdating).unwrap(),
            r#"{"owner":"self_updating"}"#
        );
    }
}
