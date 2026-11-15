//! A route with a second choice: the Fleet first, then SSH (ADR 0195).

use std::fmt;
use std::sync::Arc;

use super::{Dial, Dialing};

/// Tries `first`, then `then` when `first` can't reach the daemon at all.
/// That is a [`super::DialError`], never a protocol error: a daemon that
/// answers and refuses isn't asked twice.
pub struct FallbackDial {
    /// The route tried first.
    pub first: Arc<dyn Dial>,
    /// The route tried when `first` fails to connect; none means `first`'s
    /// error is the answer.
    pub then: Option<Arc<dyn Dial>>,
}

impl fmt::Debug for FallbackDial {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("FallbackDial")
            .field("first", &self.first.describe())
            .field("then", &self.then.as_ref().map(|then| then.describe()))
            .finish()
    }
}

impl Dial for FallbackDial {
    fn dial(&self) -> Dialing<'_> {
        Box::pin(async move {
            match (self.first.dial().await, &self.then) {
                (Err(error), Some(then)) => {
                    tracing::debug!(%error, then = %then.describe(), "route failed, trying the next");
                    then.dial().await
                }
                (result, _) => result,
            }
        })
    }

    fn describe(&self) -> String {
        match &self.then {
            Some(then) => format!("{} or {}", self.first.describe(), then.describe()),
            None => self.first.describe(),
        }
    }
}
