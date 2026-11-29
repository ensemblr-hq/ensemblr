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
//! 4. For **Install now**, use [`Updater::begin_install`] to recheck and
//!    reserve the staged copy. Start [`watchdog::spawn`] with the original
//!    installed executable: the `$APPIMAGE` file on Linux or the installed
//!    bundle's daemon binary on macOS. The watchdog opens the marker before
//!    the exchange, which preserves the running executable's inode. Its
//!    hidden subcommand calls [`watchdog::run`] with native OS arguments.
//!    [`PendingInstall::commit`] waits for the watchdog's acknowledgment,
//!    then exchanges the copies atomically and keeps the old one. On a spawn
//!    error, call [`PendingInstall::abort`]. On
//!    [`UpdateError::SwapUnsupported`], show the manual download link.
//! 5. When the app quits, [`Updater::defer_install`] records the requested
//!    update. At the next daemon start, call [`Updater::recover`] first.
//!    Recovery confirms a stale transaction whose candidate is running,
//!    or restores the old copy. After a rollback, exit and start from the
//!    restored copy. If [`Updater::deferred_install`]
//!    returns an update, run the same watchdog-backed install sequence
//!    before serving clients.
//! 6. Call [`Updater::confirm_started`] once the new daemon answers. If
//!    confirmation doesn't arrive within a minute, the watchdog rolls the
//!    exchange back and runs the restart command. Versions that rolled back
//!    are excluded from future updates ([`CheckOutcome::RolledBack`]).
//!
//! The release workflow's `ensemblr-feed` binary writes the feed documents
//! with the same types the daemons read them with.
//!
//! The crate is for macOS and Linux: it uses Unix permissions and renames.

pub mod config;
#[cfg(feature = "daemon")]
pub mod daemon;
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
