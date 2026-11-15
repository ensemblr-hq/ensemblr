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

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicUsize, Ordering};

    use ensemblr_protocol::TunnelFailure;
    use tokio::io::duplex;

    use super::*;
    use crate::dial::{DialError, Reader, Writer};

    /// A route that counts its dials and either connects or fails.
    struct Counted {
        name: &'static str,
        works: bool,
        dials: Arc<AtomicUsize>,
    }

    impl Dial for Counted {
        fn dial(&self) -> Dialing<'_> {
            self.dials.fetch_add(1, Ordering::SeqCst);
            Box::pin(async move {
                if self.works {
                    let (near, _far) = duplex(64);
                    let (reader, writer) = tokio::io::split(near);
                    Ok((Box::new(reader) as Reader, Box::new(writer) as Writer))
                } else {
                    Err(DialError::Fleet {
                        target: self.name.to_owned(),
                        failure: TunnelFailure::Timeout,
                    })
                }
            })
        }

        fn describe(&self) -> String {
            self.name.to_owned()
        }
    }

    fn route(name: &'static str, works: bool) -> (Arc<dyn Dial>, Arc<AtomicUsize>) {
        let dials = Arc::new(AtomicUsize::new(0));
        let dial = Arc::new(Counted {
            name,
            works,
            dials: dials.clone(),
        });
        (dial, dials)
    }

    #[tokio::test]
    async fn the_first_route_that_connects_is_the_only_one_dialed() {
        let (first, first_dials) = route("fleet", true);
        let (then, then_dials) = route("ssh", true);

        let result = FallbackDial {
            first,
            then: Some(then),
        }
        .dial()
        .await;

        assert!(result.is_ok());
        assert_eq!(first_dials.load(Ordering::SeqCst), 1);
        assert_eq!(then_dials.load(Ordering::SeqCst), 0);
    }

    #[tokio::test]
    async fn a_failed_first_route_gives_way_to_the_second() {
        let (first, _) = route("fleet", false);
        let (then, then_dials) = route("ssh", true);

        let result = FallbackDial {
            first,
            then: Some(then),
        }
        .dial()
        .await;

        assert!(result.is_ok());
        assert_eq!(then_dials.load(Ordering::SeqCst), 1);
    }

    #[tokio::test]
    async fn the_last_routes_error_is_the_answer_when_both_fail() {
        let (first, _) = route("fleet", false);
        let (then, _) = route("ssh", false);

        let error = FallbackDial {
            first,
            then: Some(then),
        }
        .dial()
        .await
        .err()
        .unwrap();

        assert!(
            matches!(&error, DialError::Fleet { target, .. } if target == "ssh"),
            "{error:?}"
        );
    }

    #[tokio::test]
    async fn with_no_second_route_the_first_error_stands() {
        let (first, _) = route("fleet", false);

        let dial = FallbackDial { first, then: None };
        let error = dial.dial().await.err().unwrap();

        assert!(matches!(&error, DialError::Fleet { target, .. } if target == "fleet"));
        assert_eq!(dial.describe(), "fleet");
    }

    #[tokio::test]
    async fn it_describes_both_routes() {
        let (first, _) = route("fleet", true);
        let (then, _) = route("ssh", true);

        let dial = FallbackDial {
            first,
            then: Some(then),
        };

        assert_eq!(dial.describe(), "fleet or ssh");
    }
}
