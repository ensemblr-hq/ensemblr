//! macOS has no sleep inhibitor until phase 18.

use std::future::Future;
use std::pin::Pin;

use super::{Bus, Held};

/// Answers unsupported.
pub(super) struct Unsupported;

impl Bus for Unsupported {
    fn inhibit(&self) -> Pin<Box<dyn Future<Output = Result<Held, String>> + Send + '_>> {
        Box::pin(std::future::ready(Err(
            "the sleep inhibitor isn't built on macOS yet".to_owned(),
        )))
    }
}
