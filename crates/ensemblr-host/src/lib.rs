//! What any of our processes does with the machine it runs on, for both
//! apps and the Sync server: what neither `ensemblr-base`, which does no
//! I/O, nor `ensemblr-desktop`, which draws, can hold.
//!
//! - [`awake`]: noticing that the Machine slept.
//! - [`files`]: files and folders only the user may read, and the temporary
//!   files a crash leaves behind.
//! - [`logging`]: the log each process sets up, and the log file it is told
//!   to write.
//! - [`replace`]: replacing a file in one step that lasts through a crash.
//! - `notify` (Linux): the freedesktop notification server's transport.
//! - `test_bus` (Linux, feature `test-support`): a private session bus for
//!   D-Bus tests.

pub mod awake;
pub mod files;
pub mod logging;
#[cfg(target_os = "linux")]
pub mod notify;
pub mod replace;
#[cfg(all(target_os = "linux", feature = "test-support"))]
pub mod test_bus;
