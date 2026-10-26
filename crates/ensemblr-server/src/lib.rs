//! The Sync server an Account's Machines sign in to (ADR 0065), Concierge's
//! and Ensemblr's alike. The crate moved from Concierge's side in phase 16;
//! its binary is still `concierge-server`, and keeps that name until the
//! cutover.
//!
//! One binary, with its data in SQLite. It speaks plain HTTP for a reverse
//! proxy to put TLS in front of, and listens on loopback unless its config
//! says otherwise. The API is the one `ensemblr_sync::wire` describes:
//! an address gets a six-digit code by email, and a Machine trades the
//! code for a long-lived token, making the Account on its first sign-in.
//! Each Machine keeps one WebSocket open for what the server pushes.
//!
//! Besides Accounts and their Machines, the server holds what syncing needs
//! (phase 19). The replicated log: each Machine pushes its own events in
//! order and pulls the others' (ADR 0073). Blobs, files by their hash, in
//! a `blobs` directory beside the database, held to the config's `[limits]`
//! (ADR 0074). The lease on each Task's turn, which a sweep ends when its
//! Machine stops answering (ADR 0077). And the requests to run an Automation
//! on one of its Run machines (ADR 0078, 0092).
//!
//! Phase 20 adds Published copies: the Machine renders and encrypts a copy,
//! and the server keeps the ciphertext and serves it at `/p/<id>`, with a
//! fixed page that decrypts it in the browser, to whoever the config's
//! `[published]` allows (ADR 0095, 0098). A Task can be removed from the
//! server for good, its events replaced by tombstones that every Machine
//! hears of in a pull (ADR 0079).
//!
//! [`start`] runs the server in the calling process, which is how the
//! binary runs it and how tests start one: with a [`Config`] built in code,
//! a [`RecordingMailer`] to read the codes from, and, through
//! [`start_with_clock`], a [`ManualClock`] to expire them. [`Admin`] is what
//! the binary's commands for the server's host do. With the `testing`
//! feature, `testing` starts one in a temporary directory for other
//! crates' tests.

mod admin;
mod api;
mod blobs;
mod clock;
mod config;
mod hub;
mod mail;
mod rate;
mod secret;
mod server;
mod store;
#[cfg(feature = "testing")]
pub mod testing;
mod uploads;
mod web;

pub use admin::{Admin, SignedOutMachine};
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
pub use store::{AccountSummary, CopySummary, MachineSummary, RemovedAccount, StoreError};
