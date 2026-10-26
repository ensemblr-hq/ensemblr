//! A replicated event log in SQLite, shared by every app built on it
//! (ADR 0102, 0113). The events are `ensemblr-event`'s; this crate stores
//! them, payloads exactly as they were written (ADR 0011, 0073):
//!
//! - [`migrate`] brings a database up to date with the app's ordered,
//!   append-only list of migrations, whose first entry for a new app is
//!   [`LOG_V1`], the log's own tables, beside the app's in the same file.
//!   [`machine_id`] is the database's Machine id, made up once.
//! - A [`Table`] writes and reads an app's `events` table, which keeps
//!   subjects as [`Subjects`] says: this Machine's own events in sequence,
//!   other Machines' idempotently on their id ([`is_new`]), a stream's
//!   events after a number, a subject's or a kind's in log order.
//! - [`holds`] says how far the log holds each Machine's events.
//! - [`Rebuilds`] is the late-event rule: an app's [`Projection`] folds each
//!   event on top, and only the scopes a late event touches are folded
//!   again.
//! - [`Log`] owns a database and does all of it, and [`Log::subscribe`]
//!   tells subscribers of new events.
//! - [`compact`] gives a database's free pages back to the file system.
//!
//! It never parses a payload, and never updates or deletes an event.

mod compact;
mod error;
mod log;
mod rows;
mod schema;
mod scopes;
mod table;

pub use compact::{Compacted, compact};
pub use error::LogError;
pub use log::{Batch, Log, Write};
pub use rows::{holds, is_new, last_sequence, latest};
pub use schema::{LOG_V1, machine_id, migrate};
pub use scopes::{Projection, Rebuilds, Rebuilt, ScopeKey, fold_local, is_late, rebuild, record};
pub use table::{Continuity, Entry, Inserted, Subjects, Table};
