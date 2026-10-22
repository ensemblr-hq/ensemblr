//! The daemon's own SQLite database (ADR 0007).
//!
//! Every stream-json event of every Task lands here, with full-text search.
//! The UIs read history, scrollback and search results from this store and
//! never from Claude Code's transcript files. The same append-only log is
//! what Machines replicate through the Sync server (ADR 0065).
//!
//! The daemon turns what `claude` says into `Event`s and appends them to
//! the [`Store`]. The events, their hybrid logical clock and their JSON form
//! live in `concierge-event` (ADR 0011), which the Sync server uses without
//! this store. Tasks, Projects, Automations, Skills, Runs and Outputs are
//! projections of the log, and [`Store::rebuild_projections`] recreates them
//! from it. A [`Reader`] reads them, and history and search, on a connection
//! of its own.
//!
//! Beside the log, the store keeps this Machine's catalog of Connectors
//! ([`CatalogEntry`]): what its Claude Code configuration holds, which
//! never replicates, and the hashes of the files it has read
//! ([`KnownHash`]), which never replicate either.
//!
//! Machines replicate the log through the Sync server (ADR 0073). The
//! daemon reads this Machine's own events with [`Store::own_events_after`],
//! says what it holds with [`Store::holds`] and takes in what the others
//! wrote with [`Store::ingest`], which folds an event that sorts before ones
//! already applied by rebuilding only what it touches.
//!
//! Nothing in the API is SQL or Claude Code's own format, and nothing here
//! reads Claude Code's transcripts.

mod catalog;
mod error;
mod files;
mod hashes;
mod places;
mod projection;
mod query;
mod reader;
mod record;
mod removal;
mod replication;
mod schema;
mod scope;
mod sharing;
mod store;

pub use catalog::{
    CatalogEntry, CatalogKey, CatalogStatus, CatalogTool, CatalogTransport, defaults_meta,
};
pub use error::{DatabaseError, StoreError};
pub use files::{ProjectFileEntry, ScratchEntry, SessionParts};
pub use hashes::KnownHash;
pub use places::FolderPlace;
pub use query::{
    Cursor, DeletedTask, HistoryPage, MAX_PAGE, RecordedOutput, RunSummary, SearchHit, SkillEntry,
    SnippetPart, TaskSummary,
};
pub use reader::Reader;
pub use sharing::{SharedWith, SharingAccount, TaskSharing};
pub use store::{Ingested, SharedEvent, Store};
