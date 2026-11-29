//! The process identity the rollback supervisor reads from the socket lock.

use std::fs::File;
use std::io::{self, Write as _};
use std::os::unix::fs::MetadataExt;

/// Records the version and PID of the daemon holding a just-acquired instance lock.
///
/// # Errors
///
/// The lock file could not be written.
pub fn record_instance(mut lock: &File, version: &str) -> io::Result<()> {
    let metadata = lock.metadata()?;
    if !metadata.is_file()
        || metadata.nlink() != 1
        || metadata.uid() != rustix::process::getuid().as_raw()
    {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "instance lock is not a private regular file",
        ));
    }
    lock.set_len(0)?;
    writeln!(lock, "{} {version}", std::process::id())
}
