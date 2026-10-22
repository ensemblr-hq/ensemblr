//! What can go wrong.

/// Why a cryptographic operation failed.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum CryptoError {
    /// The Recovery key doesn't open this wrapped Account key.
    #[error("that Recovery key does not open this Account key")]
    WrongRecoveryKey,
    /// The data failed authentication: it was changed, or it was sealed
    /// under another key, another Machine or sequence number, or other
    /// associated data.
    #[error("the data cannot be read: it was changed, or sealed under another key")]
    Unreadable,
    /// Bytes or text that aren't the shape the operation takes.
    #[error("malformed {what}")]
    Malformed {
        /// What was being read.
        what: &'static str,
    },
    /// Text that isn't a Recovery key.
    #[error("not a Recovery key: {reason}")]
    BadRecoveryKey {
        /// What is wrong with it, for the person who typed it.
        reason: String,
    },
    /// The operating system gave no random bytes.
    #[error("the operating system has no random bytes to give")]
    Randomness,
}
