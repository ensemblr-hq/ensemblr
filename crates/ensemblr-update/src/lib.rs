//! What both apps' daemons use to update themselves (ADR 0220).
//!
//! No UI, and no knowledge of either app beyond [`App`]'s name: the caller
//! says which app it is, its version, its platform and architecture, where it
//! is installed and where to stage. [`Updater`] runs the steps in order, each
//! of them blocking:
//!
//! 1. [`Updater::check`] reads GitHub's release list with an `ETag`, picks the
//!    highest published `v*` tag and reads its feed document, Ensemblr 0.2's
//!    Squirrel-shaped JSON ([`FeedDocument`]).
//! 2. [`Updater::preflight`] says whether the copy can be replaced at all
//!    ([`Blocked`]).
//! 3. [`Updater::download`] stages the artifact and trusts it only after its
//!    minisign signature verifies against the key built into the app, the
//!    signature names exactly the asset expected (app, version, target) and,
//!    on macOS, the unpacked bundle meets the running app's designated
//!    requirement and is the release's app and version. The callback can
//!    cancel it.
//! 4. The daemon verifies, exchanges and relaunches its own installation.
//!    Only matching store formats permit automatic rollback.
//!
//! The release workflow's `ensemblr-feed` binary writes the feed documents
//! with the same types the daemons read them with.
//!
//! New work enters through [`daemon::Updates::admit`] and holds its guard until
//! the daemon counts it. An install and an idle restart close this same gate (ADR 0269).
//!
//! The crate is for macOS and Linux: it uses Unix permissions and renames.

pub mod config;
#[cfg(feature = "daemon")]
pub mod daemon;
pub mod download;
pub mod error;
pub mod feed;
pub mod fetch;
mod inspect;
#[cfg(any(feature = "daemon", test))]
mod install;
pub mod layout;
#[cfg(target_os = "macos")]
pub mod mac;
pub mod marker;
pub mod preflight;
pub mod release;
pub mod requirement;
pub mod source;
pub mod swap;
pub mod target;
#[cfg(test)]
mod test_support;
pub mod transaction;
pub mod updater;
pub mod verify;
pub mod version;

pub use config::{Available, CheckOutcome, Config, Staged, Step};
pub use download::Progress;
pub use error::UpdateError;
pub use feed::{FeedDocument, FeedError};
pub use preflight::Blocked;
pub use source::Source;
pub use target::{App, Arch, Platform, Target};
pub use updater::Updater;
pub use verify::RELEASE_PUBLIC_KEY;
