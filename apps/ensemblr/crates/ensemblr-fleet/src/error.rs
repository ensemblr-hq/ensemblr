//! What can go wrong on a Fleet connection.

/// Why a Fleet connection didn't open, or ended.
#[derive(Debug, thiserror::Error)]
pub enum FleetError {
    /// The other side speaks another Fleet wire version. The smaller one is
    /// the older side.
    #[error("the other side speaks Fleet version {theirs}, this one {ours}")]
    Version {
        /// This side's wire version.
        ours: u16,
        /// The other side's.
        theirs: u16,
    },
    /// The first bytes aren't the Fleet's preamble.
    #[error("not an Ensemblr Fleet connection")]
    NotFleet,
    /// Closed with nothing written back: the key isn't in the Fleet, was
    /// removed, or another Machine answers there.
    #[error("the connection was closed at the handshake")]
    Closed,
    /// The handshake took longer than [`HANDSHAKE_TIMEOUT`](crate::HANDSHAKE_TIMEOUT).
    #[error("the handshake took too long")]
    Timeout,
    /// A message is longer than the Fleet allows.
    #[error("a message is longer than the Fleet allows")]
    TooLong,
    /// A Machine's secret isn't 32 bytes.
    #[error("a Machine's secret is 32 bytes, not {0}")]
    BadKey(usize),
    /// The handshake failed; snow's text, never key material.
    #[error("the handshake failed: {0}")]
    Noise(String),
    /// The stream failed.
    #[error(transparent)]
    Io(#[from] std::io::Error),
}

impl From<snow::Error> for FleetError {
    fn from(error: snow::Error) -> Self {
        Self::Noise(error.to_string())
    }
}
