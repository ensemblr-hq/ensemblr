//! `concierge-server`: the Sync server an Account's Machines sign in to
//! (ADR 0065).
//!
//! One binary, with its data in SQLite. It speaks plain HTTP for a reverse
//! proxy to put TLS in front of, and listens on loopback unless its config
//! says otherwise. The API is the one `concierge_sync::wire` describes:
//! an address gets a six-digit code by email, and a Machine trades the
//! code for a long-lived token, making the Account on its first sign-in.
//! Each Machine keeps one WebSocket open for what the server pushes.
//!
//! This phase holds Accounts and their Machines. The config's
//! `[published]` and `[limits]` are read and checked, but nothing uses them
//! until syncing and Published copies arrive (phases 19 and 20).
//!
//! [`start`] runs the server in the calling process, which is how the
//! binary runs it and how tests start one: with a [`Config`] built in code,
//! a [`RecordingMailer`] to read the codes from, and, through
//! [`start_with_clock`], a [`ManualClock`] to expire them. [`Admin`] is what
//! the binary's commands for the server's host do.

mod admin;
mod api;
mod clock;
mod config;
mod hub;
mod mail;
mod rate;
mod secret;
mod server;
mod store;

pub use admin::Admin;
pub use clock::{Clock, ManualClock, SystemClock};
pub use config::{
    AccountsConfig, ByteSize, Config, ConfigError, DEFAULT_CONFIG_PATH, DEFAULT_DATABASE,
    DEFAULT_MAX_CODES_PER_HOUR, DEFAULT_PORT, InvalidByteSize, InvalidIpRange, IpRange,
    LimitsConfig, MailConfig, MailTransport, PublishedAudience, PublishedConfig, SmtpConfig,
    SmtpSecurity,
};
pub use mail::{
    CodeMail, LogMailer, MailError, Mailer, RecordingMailer, SMTP_PASSWORD_VARIABLE, SendFuture,
    SmtpMailer, mailer_from_config,
};
pub use server::{RunningServer, ServeError, StartError, start, start_with_clock};
pub use store::{AccountSummary, MachineSummary, RemovedAccount, StoreError};
