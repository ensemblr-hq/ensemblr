//! Why the daemon refused to start, carried by its exit status: a client
//! that spawned it has no socket to hear it on, and its standard error
//! goes to its log. A daemon launchd started has no parent to read that
//! status, so the daemon also writes the refusal to a file
//! (`Places::refusal_file`) and removes it once a start succeeds.

use std::io::{self, ErrorKind};
use std::path::Path;
use std::time::SystemTime;

/// A reason the daemon stops as it starts, one exit status each.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StartRefusal {
    /// One of its places is another channel's, Ensemblr 0.2's or
    /// Concierge's.
    ForbiddenPlace,
    /// Something that isn't a socket is where its socket goes.
    SocketOccupied,
    /// It couldn't listen on its socket.
    Listen,
    /// A folder it needs couldn't be made ready.
    Directory,
    /// Its store couldn't be opened.
    Store,
    /// Its file watcher couldn't start.
    Watch,
    /// A variable it reads, such as the fake Harness's, doesn't read.
    Environment,
    /// It couldn't work out where to keep its state.
    Places,
}

impl StartRefusal {
    /// Every refusal, for the tests that hold the codes apart.
    pub const ALL: [Self; 8] = [
        Self::ForbiddenPlace,
        Self::SocketOccupied,
        Self::Listen,
        Self::Directory,
        Self::Store,
        Self::Watch,
        Self::Environment,
        Self::Places,
    ];

    /// The exit status the daemon stops with. Clear of 0 and 1, and of
    /// the 64 to 78 `sysexits` and 126 and up that shells use.
    #[must_use]
    pub const fn code(self) -> u8 {
        match self {
            Self::ForbiddenPlace => 20,
            Self::SocketOccupied => 21,
            Self::Listen => 22,
            Self::Directory => 23,
            Self::Store => 24,
            Self::Watch => 25,
            Self::Environment => 26,
            Self::Places => 27,
        }
    }

    /// The refusal an exit status stands for, if any.
    #[must_use]
    pub fn from_code(code: i32) -> Option<Self> {
        Self::ALL
            .into_iter()
            .find(|refusal| i32::from(refusal.code()) == code)
    }
}

/// Writes `refusal` to `file`, the daemon's last word as it stops.
///
/// # Errors
///
/// When the file can't be written.
pub fn write_refusal(file: &Path, refusal: StartRefusal) -> io::Result<()> {
    std::fs::write(file, format!("{}\n", refusal.code()))
}

/// Removes `file` after a good start; one that isn't there is fine.
///
/// # Errors
///
/// When it is there and can't be removed.
pub fn clear_refusal(file: &Path) -> io::Result<()> {
    match std::fs::remove_file(file) {
        Err(error) if error.kind() != ErrorKind::NotFound => Err(error),
        _ => Ok(()),
    }
}

/// The refusal `file` holds, if it was written at or after `since` (any
/// time when `None`) and reads as one.
#[must_use]
pub fn read_refusal(file: &Path, since: Option<SystemTime>) -> Option<StartRefusal> {
    let written = std::fs::metadata(file)
        .and_then(|meta| meta.modified())
        .ok()?;
    if since.is_some_and(|since| written < since) {
        return None;
    }
    let code = std::fs::read_to_string(file).ok()?.trim().parse().ok()?;
    StartRefusal::from_code(code)
}

#[cfg(test)]
mod tests {
    use std::time::{Duration, SystemTime};

    use super::{StartRefusal, clear_refusal, read_refusal, write_refusal};

    #[test]
    fn a_refusal_written_to_its_file_reads_back_until_a_good_start_clears_it() {
        let dir = std::env::temp_dir().join(format!("ensemblr-refusal-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("daemon-refusal");
        clear_refusal(&file).unwrap();
        assert_eq!(read_refusal(&file, None), None);
        let before = SystemTime::now() - Duration::from_secs(1);
        write_refusal(&file, StartRefusal::ForbiddenPlace).unwrap();
        assert_eq!(
            read_refusal(&file, Some(before)),
            Some(StartRefusal::ForbiddenPlace)
        );
        // A refusal from before the client asked is an old one.
        let later = SystemTime::now() + Duration::from_secs(60);
        assert_eq!(read_refusal(&file, Some(later)), None);
        assert_eq!(
            read_refusal(&file, None),
            Some(StartRefusal::ForbiddenPlace)
        );
        clear_refusal(&file).unwrap();
        clear_refusal(&file).unwrap();
        assert_eq!(read_refusal(&file, None), None);
        std::fs::write(&file, "nonsense").unwrap();
        assert_eq!(read_refusal(&file, None), None);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn every_refusal_reads_back_from_its_own_exit_status() {
        for refusal in StartRefusal::ALL {
            assert_eq!(
                StartRefusal::from_code(refusal.code().into()),
                Some(refusal)
            );
        }
        for other in [0, 1, 2, 64, 101, 255] {
            assert_eq!(StartRefusal::from_code(other), None, "{other}");
        }
    }
}
