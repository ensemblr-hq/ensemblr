//! The address a run script listens on, read from its output, for the
//! dock's Open :PORT: `localhost`, `127.0.0.1`, `0.0.0.0`, `[::1]` or
//! `[::]` then a colon and a port, with or without `http://`. Phase 9,
//! Builder B.

/// Reads a run's output as it comes, a chunk at a time, keeping the end of
/// the last chunk so an address split across two is still found.
#[derive(Debug, Clone, Default)]
pub struct Scanner {
    /// The end of the last chunk, at most 96 bytes.
    carry: Vec<u8>,
}

impl Scanner {
    /// The first port from 1 to 65535 an address in `bytes` names, if one
    /// does. The caller stops feeding it after the first.
    #[must_use]
    #[expect(clippy::unimplemented, reason = "phase 9 step 0: Builder B implements")]
    pub fn feed(&mut self, bytes: &[u8]) -> Option<u16> {
        let _ = (&mut self.carry, bytes);
        unimplemented!("phase 9, Builder B")
    }
}
