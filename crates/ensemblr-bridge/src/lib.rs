//! The Concierge Bridge's wire (ADR 0112, ADR 0124). Both apps build on
//! these types, so the two sides can't drift, and neither learns the
//! other's code: Ensemblr's daemon writes and serves them, Concierge's
//! daemon reads and calls them, and they meet only over loopback HTTP and
//! one file.
//!
//! - [`file`]: `control.json`, written beside Ensemblr's socket, its checks
//!   and the token's spelling.
//! - [`release`]: where Release Ensemblr keeps its control file and its
//!   data, which Concierge looks for.
//! - [`ops`]: the `/invoke` operations only the file's token, the Bridge
//!   token, may call, their limits, and the envelope every answer comes in.
//!
//! Plain types and checks: no I/O, no clock. Whose file is whose, and the
//! file-system checks around it, are each daemon's.

pub mod file;
pub mod ops;
pub mod release;
pub mod updates;

pub use file::{ControlFile, FileProblem, is_token};
pub use ops::{
    Ack, AnswerError, ApproveConciergeSettings, Approved, ConciergeMessage, EnsemblrProject,
    ListConciergeProjects, MintConciergeToken, Minted, Projects, ReleaseConciergeToken, Released,
    RenewConciergeToken, Renewed, Sender, TakeConciergeMessages, Taken, answer, fit_title,
    invoke_body,
};
