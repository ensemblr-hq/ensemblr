//! Why the daemon refused to start, carried by its exit status: a client
//! that spawned it has no socket to hear it on, and its standard error
//! goes to its log.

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

#[cfg(test)]
mod tests {
    use super::StartRefusal;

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
