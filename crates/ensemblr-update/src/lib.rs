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
//! 4. [`Updater::begin_install`] checks it all again and arms a marker;
//!    [`watchdog::spawn`] starts the watchdog from the running binary;
//!    [`PendingInstall::commit`] swaps atomically where the file system can,
//!    keeping the old copy. A caller whose watchdog won't start calls
//!    [`PendingInstall::abort`]; one that can't wait calls
//!    [`Installed::roll_back`].
//! 5. [`watchdog::run`] is what the daemon's hidden subcommand calls: it
//!    swaps the old copy back and runs the restart command if the new daemon
//!    hasn't cleared the marker ([`Updater::confirm_started`]) within a
//!    minute. [`Updater::recover`] settles an install whose watchdog died.
//!    A rolled-back version is never offered again
//!    ([`CheckOutcome::RolledBack`]).
//!
//! The release workflow's `ensemblr-feed` binary writes the feed documents
//! with the same types the daemons read them with.
//!
//! The crate is for macOS and Linux: it uses Unix permissions and renames.

pub mod config;
pub mod download;
pub mod error;
pub mod feed;
pub mod fetch;
pub mod install;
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
pub mod watchdog;

pub use config::{Available, CheckOutcome, Config, Staged, Step};
pub use download::Progress;
pub use error::UpdateError;
pub use feed::{FeedDocument, FeedError};
pub use install::{Installed, PendingInstall};
pub use preflight::Blocked;
pub use source::Source;
pub use target::{App, Arch, Platform, Target};
pub use transaction::Outcome;
pub use updater::{Recovery, Updater};
pub use verify::RELEASE_PUBLIC_KEY;
