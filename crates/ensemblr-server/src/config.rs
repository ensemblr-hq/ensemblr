//! The server's TOML config file. `config.example.toml`, beside this
//! crate's `Cargo.toml`, documents every key.

mod ip_range;
mod size;

use std::fs;
use std::io;
use std::net::{IpAddr, Ipv4Addr, SocketAddr};
use std::path::{Path, PathBuf};
use std::time::Duration;

use serde::Deserialize;

pub use ip_range::{InvalidIpRange, IpRange};
pub use size::{ByteSize, InvalidByteSize};

/// The port the server listens on unless the config says otherwise.
pub const DEFAULT_PORT: u16 = 8470;
/// Where the config file is when neither `--config` nor
/// `CONCIERGE_SERVER_CONFIG` names one.
pub const DEFAULT_CONFIG_PATH: &str = "/etc/concierge-server/config.toml";
/// Where the database is when the config doesn't say.
pub const DEFAULT_DATABASE: &str = "/var/lib/concierge-server/concierge.db";
/// How often each push socket is pinged and its token checked again.
const DEFAULT_PUSH_INTERVAL: Duration = Duration::from_secs(30);
/// How often the server looks for turn leases that ran out.
const DEFAULT_TURN_SWEEP: Duration = Duration::from_secs(5);
/// How long an upload may go without a byte before it is given up on.
const DEFAULT_UPLOAD_STALL: Duration = Duration::from_secs(60);

/// Everything the config file sets. Every key has a default, so an empty
/// file is a working config apart from `[mail.smtp]`.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Config {
    /// The address and port to listen on: loopback unless the config says
    /// otherwise, for a reverse proxy on the same host to put TLS in front.
    pub listen: SocketAddr,
    /// The SQLite database.
    pub database: PathBuf,
    /// The address people reach the server at through its reverse proxy,
    /// such as `https://sync.example.com`. The emails with codes name it.
    pub address: Option<String>,
    /// The reverse proxies whose `X-Forwarded-For` names the client a request counts against for rate limits. Loopback by
    /// default; empty trusts nobody, so every request counts against its
    /// TCP peer.
    pub trusted_proxies: Vec<IpRange>,
    /// Who can have an Account.
    pub accounts: AccountsConfig,
    /// How codes are mailed.
    pub mail: MailConfig,
    /// Who can open Published copies, and whether publishing is on (ADR
    /// 0095).
    pub published: PublishedConfig,
    /// The size limits on the blobs the server keeps (ADR 0074). The
    /// documents of Published copies count against the Account's total too.
    pub limits: LimitsConfig,
    /// How often each push socket is pinged and its token checked again,
    /// which is how a Machine signed out with the CLI hears of it. Not in
    /// the file: 30 seconds, which tests shorten.
    #[serde(skip)]
    pub push_interval: Duration,
    /// How often the server looks for turn leases that ran out, or `None`
    /// for never, so a test that moves the clock can end them itself with
    /// `RunningServer::sweep_turns`. Not in the file: 5 seconds.
    #[serde(skip)]
    pub turn_sweep: Option<Duration>,
    /// How long an upload may go without sending a byte before the server
    /// gives up on it. Not in the file: a minute, which tests shorten.
    #[serde(skip)]
    pub upload_stall: Duration,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            listen: SocketAddr::from((Ipv4Addr::LOCALHOST, DEFAULT_PORT)),
            database: PathBuf::from(DEFAULT_DATABASE),
            address: None,
            trusted_proxies: IpRange::loopback(),
            accounts: AccountsConfig::default(),
            mail: MailConfig::default(),
            published: PublishedConfig::default(),
            limits: LimitsConfig::default(),
            push_interval: DEFAULT_PUSH_INTERVAL,
            turn_sweep: Some(DEFAULT_TURN_SWEEP),
            upload_stall: DEFAULT_UPLOAD_STALL,
        }
    }
}

/// `[accounts]`: who can have an Account.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct AccountsConfig {
    /// Whether an address with no Account can make one by signing in.
    pub sign_ups: bool,
    /// The domains an address must be in, such as `example.com`, matched
    /// exactly and in any case. Empty allows every domain.
    pub allowed_domains: Vec<String>,
}

impl Default for AccountsConfig {
    fn default() -> Self {
        Self {
            sign_ups: true,
            allowed_domains: Vec::new(),
        }
    }
}

impl AccountsConfig {
    /// Whether an address in `domain` may have an Account.
    #[must_use]
    pub fn allows_domain(&self, domain: &str) -> bool {
        self.allowed_domains.is_empty()
            || self
                .allowed_domains
                .iter()
                .any(|allowed| allowed.trim().eq_ignore_ascii_case(domain))
    }
}

/// `[mail]`: how codes are mailed.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct MailConfig {
    /// SMTP, or the server's own log for trying it out.
    pub transport: MailTransport,
    /// The most codes the whole server mails in an hour, whoever asks, so
    /// a flood of requests from many IPs can't turn it into a spam source
    /// or burn the SMTP account's quota. A request over it is rate-limited.
    pub max_codes_per_hour: u32,
    /// `[mail.smtp]`, which the `smtp` transport needs.
    pub smtp: Option<SmtpConfig>,
}

/// How many codes the server mails in an hour unless `[mail]` says.
pub const DEFAULT_MAX_CODES_PER_HOUR: u32 = 200;

impl Default for MailConfig {
    fn default() -> Self {
        Self {
            transport: MailTransport::default(),
            max_codes_per_hour: DEFAULT_MAX_CODES_PER_HOUR,
            smtp: None,
        }
    }
}

/// Where codes go.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum MailTransport {
    /// To the address, over SMTP.
    #[default]
    Smtp,
    /// To the server's log, at warn level, and nowhere else. For trying
    /// the server out.
    Log,
}

/// `[mail.smtp]`: the SMTP server codes go out through.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SmtpConfig {
    /// Its host name.
    pub host: String,
    /// Its port. By default 465 for `tls`, 587 for `starttls` and 25 for
    /// `none`.
    pub port: Option<u16>,
    /// How the connection is encrypted.
    #[serde(default)]
    pub security: SmtpSecurity,
    /// The user to sign in to it as. None sends without signing in.
    pub username: Option<String>,
    /// A file holding the password. `CONCIERGE_SERVER_SMTP_PASSWORD`
    /// overrides it.
    pub password_file: Option<PathBuf>,
    /// The sender, such as `Concierge <concierge@example.com>`.
    pub from: String,
}

impl SmtpConfig {
    /// The port to connect to.
    #[must_use]
    pub fn port(&self) -> u16 {
        self.port.unwrap_or(match self.security {
            SmtpSecurity::Tls => 465,
            SmtpSecurity::Starttls => 587,
            SmtpSecurity::None => 25,
        })
    }
}

/// How the connection to the SMTP server is encrypted.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum SmtpSecurity {
    /// TLS from the first byte.
    Tls,
    /// Plain at first, then STARTTLS, which the server must offer.
    #[default]
    Starttls,
    /// No encryption, for a relay on the same host.
    None,
}

/// `[published]`: who can open Published copies.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct PublishedConfig {
    /// Who.
    pub open_to: PublishedAudience,
}

/// Who can open a Published copy.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum PublishedAudience {
    /// Anyone with its address.
    #[default]
    Anyone,
    /// Only people signed in to an Account on this server.
    Accounts,
    /// Nobody: publishing is off.
    Nobody,
}

/// `[limits]`: how much the server stores.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct LimitsConfig {
    /// The largest file it keeps, at most 4 GiB
    /// (`ensemblr_sync::wire::MAX_BLOB_BYTES`). A bigger one stays on its
    /// Machine.
    pub file: ByteSize,
    /// The most it keeps for one Account.
    pub account: ByteSize,
}

impl Default for LimitsConfig {
    fn default() -> Self {
        Self {
            file: ByteSize::mebibytes(100),
            account: ByteSize::gibibytes(10),
        }
    }
}

/// A config file that couldn't be used.
#[derive(Debug, thiserror::Error)]
pub enum ConfigError {
    /// The file couldn't be read.
    #[error("couldn't read the config file {}: {source}", path.display())]
    Read {
        /// The file.
        path: PathBuf,
        /// Why.
        source: io::Error,
    },
    /// The file isn't the TOML the server takes.
    #[error("the config file {} isn't valid: {message}", path.display())]
    Parse {
        /// The file.
        path: PathBuf,
        /// What's wrong, with the line and the key.
        message: String,
    },
    /// A value doesn't make sense.
    #[error("{0}")]
    Invalid(String),
}

impl Config {
    /// Whether `address` is one of the trusted reverse proxies.
    #[must_use]
    pub fn trusts_proxy(&self, address: IpAddr) -> bool {
        self.trusted_proxies
            .iter()
            .any(|range| range.contains(address))
    }

    /// Reads and checks the config file at `path`.
    ///
    /// # Errors
    ///
    /// [`ConfigError`] when the file can't be read, isn't TOML, has a key
    /// the server doesn't know, or has a value that doesn't make sense.
    pub fn load(path: &Path) -> Result<Self, ConfigError> {
        let text = fs::read_to_string(path).map_err(|source| ConfigError::Read {
            path: path.to_owned(),
            source,
        })?;
        Self::parse(&text).map_err(|error| match error {
            ConfigError::Parse { message, .. } => ConfigError::Parse {
                path: path.to_owned(),
                message,
            },
            other => other,
        })
    }

    /// Reads and checks a config from its TOML text.
    ///
    /// # Errors
    ///
    /// As [`Config::load`], apart from reading.
    pub fn parse(text: &str) -> Result<Self, ConfigError> {
        let config: Self = toml::from_str(text).map_err(|error| ConfigError::Parse {
            path: PathBuf::new(),
            message: error.to_string().trim_end().to_owned(),
        })?;
        config.validate()?;
        config.validate_mail()?;
        Ok(config)
    }

    /// Checks the values that a type alone can't, apart from `[mail]`:
    /// [`crate::start`] takes its mailer ready-made, and
    /// [`crate::mailer_from_config`] checks `[mail]` when it makes one.
    ///
    /// # Errors
    ///
    /// [`ConfigError::Invalid`] naming the first value that doesn't make
    /// sense.
    pub fn validate(&self) -> Result<(), ConfigError> {
        let invalid = |message: String| Err(ConfigError::Invalid(message));
        if let Some(blank) = self.accounts.allowed_domains.iter().find(|domain| {
            let domain = domain.trim();
            domain.is_empty() || domain.contains('@')
        }) {
            return invalid(format!(
                "accounts.allowed_domains has \"{blank}\", which isn't a domain such as \"example.com\""
            ));
        }
        if self
            .address
            .as_deref()
            .is_some_and(|address| address.trim().is_empty())
        {
            return invalid("address is blank: remove it or name the server's address".to_owned());
        }
        if self.limits.file.as_u64() == 0 || self.limits.account.as_u64() == 0 {
            return invalid("limits.file and limits.account must be more than nothing".to_owned());
        }
        // A client stops a download there, so a bigger file could never come down.
        if self.limits.file.as_u64() > ensemblr_sync::wire::MAX_BLOB_BYTES {
            return invalid(format!(
                "limits.file can be at most {} bytes (4 GiB)",
                ensemblr_sync::wire::MAX_BLOB_BYTES
            ));
        }
        if self.mail.max_codes_per_hour == 0 {
            return invalid(
                "mail.max_codes_per_hour is 0, so nobody could sign in; make it 1 or more"
                    .to_owned(),
            );
        }
        Ok(())
    }

    /// Checks that `[mail]` can make a mailer.
    fn validate_mail(&self) -> Result<(), ConfigError> {
        let invalid = |message: String| Err(ConfigError::Invalid(message));
        if self.mail.transport == MailTransport::Smtp {
            let Some(smtp) = &self.mail.smtp else {
                return invalid(
                    "mail.transport is \"smtp\" but there is no [mail.smtp] section".to_owned(),
                );
            };
            if smtp.host.trim().is_empty() {
                return invalid("mail.smtp.host is blank".to_owned());
            }
            if smtp.from.parse::<lettre::message::Mailbox>().is_err() {
                return invalid(format!(
                    "mail.smtp.from is \"{}\", which isn't a sender such as \"Concierge <concierge@example.com>\"",
                    smtp.from
                ));
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use std::net::SocketAddr;

    use super::{ByteSize, Config, ConfigError, MailTransport, PublishedAudience, SmtpSecurity};

    const EXAMPLE: &str = include_str!("../config.example.toml");

    #[test]
    fn the_example_config_parses() {
        let config = Config::parse(EXAMPLE).unwrap();
        assert_eq!(
            config.listen,
            "127.0.0.1:8470".parse::<SocketAddr>().unwrap()
        );
        assert_eq!(config.mail.max_codes_per_hour, 200);
        let smtp = config.mail.smtp.unwrap();
        assert_eq!(smtp.security, SmtpSecurity::Starttls);
        assert_eq!(smtp.port(), 587);
        assert_eq!(config.limits.file, ByteSize::mebibytes(100));
    }

    #[test]
    fn an_empty_config_needs_only_smtp() {
        let error = Config::parse("").unwrap_err();
        assert!(error.to_string().contains("[mail.smtp]"), "{error}");
        let config = Config::parse("[mail]\ntransport = \"log\"\n").unwrap();
        assert_eq!(
            config,
            Config {
                mail: super::MailConfig {
                    transport: MailTransport::Log,
                    ..super::MailConfig::default()
                },
                ..Config::default()
            }
        );
        assert!(config.listen.ip().is_loopback());
        assert!(config.accounts.sign_ups);
        assert_eq!(config.published.open_to, PublishedAudience::Anyone);
        assert_eq!(config.limits.account, ByteSize::gibibytes(10));
    }

    #[test]
    fn an_unknown_key_is_refused_by_name() {
        let error = Config::parse("[accounts]\nsign_up = false\n").unwrap_err();
        assert!(matches!(error, ConfigError::Parse { .. }));
        assert!(error.to_string().contains("sign_up"), "{error}");
    }

    #[test]
    fn sizes_are_read_with_their_units() {
        let config = Config::parse(
            "[mail]\ntransport = \"log\"\n[limits]\nfile = \"5 MB\"\naccount = \"1 GiB\"\n",
        )
        .unwrap();
        assert_eq!(config.limits.file, ByteSize::bytes(5_000_000));
        assert_eq!(config.limits.account, ByteSize::gibibytes(1));
        let error =
            Config::parse("[mail]\ntransport = \"log\"\n[limits]\nfile = \"lots\"\n").unwrap_err();
        assert!(
            error.to_string().contains("\"lots\" isn't a size"),
            "{error}"
        );
    }

    #[test]
    fn a_file_limit_over_what_a_client_downloads_is_refused() {
        let error =
            Config::parse("[mail]\ntransport = \"log\"\n[limits]\nfile = \"5 GiB\"\n").unwrap_err();
        assert!(error.to_string().contains("limits.file"), "{error}");
        Config::parse("[mail]\ntransport = \"log\"\n[limits]\nfile = \"4 GiB\"\n").unwrap();
    }

    #[test]
    fn a_sender_that_isnt_one_is_refused() {
        let error = Config::parse("[mail.smtp]\nhost = \"mail.example.com\"\nfrom = \"nobody\"\n")
            .unwrap_err();
        assert!(error.to_string().contains("mail.smtp.from"), "{error}");
    }

    #[test]
    fn allowed_domains_match_exactly_in_any_case() {
        let config = Config::parse(
            "[mail]\ntransport = \"log\"\n[accounts]\nallowed_domains = [\"Example.com\"]\n",
        )
        .unwrap();
        assert!(config.accounts.allows_domain("example.com"));
        assert!(!config.accounts.allows_domain("mail.example.com"));
        assert!(!config.accounts.allows_domain("example.org"));
        assert!(Config::default().accounts.allows_domain("anything.org"));
    }

    #[test]
    fn trusted_proxies_default_to_loopback_and_read_ranges() {
        let default = Config::default();
        assert!(default.trusts_proxy("127.0.0.1".parse().unwrap()));
        assert!(default.trusts_proxy("::1".parse().unwrap()));
        assert!(!default.trusts_proxy("172.18.0.2".parse().unwrap()));

        let docker = Config::parse(
            "trusted_proxies = [\"172.16.0.0/12\", \"10.0.0.1\"]\n[mail]\ntransport = \"log\"\n",
        )
        .unwrap();
        assert!(docker.trusts_proxy("172.18.0.2".parse().unwrap()));
        assert!(docker.trusts_proxy("10.0.0.1".parse().unwrap()));
        assert!(!docker.trusts_proxy("127.0.0.1".parse().unwrap()));

        let nobody = Config::parse("trusted_proxies = []\n[mail]\ntransport = \"log\"\n").unwrap();
        assert!(!nobody.trusts_proxy("127.0.0.1".parse().unwrap()));
    }

    #[test]
    fn the_hourly_code_cap_is_set_in_mail_and_must_be_more_than_nothing() {
        assert_eq!(Config::default().mail.max_codes_per_hour, 200);
        let raised =
            Config::parse("[mail]\ntransport = \"log\"\nmax_codes_per_hour = 1000\n").unwrap();
        assert_eq!(raised.mail.max_codes_per_hour, 1000);
        let error =
            Config::parse("[mail]\ntransport = \"log\"\nmax_codes_per_hour = 0\n").unwrap_err();
        assert!(
            error.to_string().contains("mail.max_codes_per_hour"),
            "{error}"
        );
        assert!(Config::parse("[mail]\ntransport = \"log\"\nmax_codes_per_hour = -1\n").is_err());
    }

    #[test]
    fn a_malformed_proxy_is_refused_by_name() {
        let error = Config::parse(
            "trusted_proxies = [\"::1\", \"172.16.0.0/40\"]\n[mail]\ntransport = \"log\"\n",
        )
        .unwrap_err();
        assert!(error.to_string().contains("\"172.16.0.0/40\""), "{error}");
        let old_key =
            Config::parse("trust_forwarded_for = true\n[mail]\ntransport = \"log\"\n").unwrap_err();
        assert!(
            old_key.to_string().contains("trust_forwarded_for"),
            "{old_key}"
        );
    }

    #[test]
    fn the_smtp_port_follows_its_security() {
        let config = Config::parse(
            "[mail.smtp]\nhost = \"mail.example.com\"\nsecurity = \"tls\"\nfrom = \"c@example.com\"\n",
        )
        .unwrap();
        assert_eq!(config.mail.smtp.unwrap().port(), 465);
    }
}
