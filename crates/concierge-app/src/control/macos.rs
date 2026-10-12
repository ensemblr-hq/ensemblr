//! The single instance on macOS: the Unix socket in `socket`, in the app's
//! data directory, `~/Library/Application Support/Concierge`, where the
//! daemon keeps its own (ADR 0063).

use super::socket::{self, FORWARD_PATIENCE};
use super::{Claim, Forward};

/// What the owner keeps open to serve requests: its socket and its lock.
pub(crate) type Connection = socket::Listening;

/// The app's data directory, under Application Support.
const DATA_DIRECTORY: &str = "Concierge";

/// Takes the single instance, or hands `forward` to whoever has it. Run it
/// on the tokio runtime.
pub(crate) async fn claim(forward: Option<Forward>) -> Claim {
    match dirs::data_dir() {
        Some(support) => {
            socket::claim_in(&support.join(DATA_DIRECTORY), forward, FORWARD_PATIENCE).await
        }
        None => Claim::Alone("there's no Application Support folder to listen in".to_owned()),
    }
}
