//! logind's sleep inhibitor over the system bus.

use std::future::Future;
use std::pin::Pin;

use zbus::zvariant::OwnedFd;
use zbus::{Connection, Proxy};

use super::{Bus, Held};

const LOGIND: &str = "org.freedesktop.login1";
const MANAGER_PATH: &str = "/org/freedesktop/login1";
const MANAGER: &str = "org.freedesktop.login1.Manager";
/// What the inhibitor holds back, and how.
const INHIBIT: (&str, &str, &str, &str) =
    ("sleep:idle", "Ensemblr", "An agent is working", "block");

/// logind.
pub(super) struct Logind;

impl Bus for Logind {
    fn inhibit(&self) -> Pin<Box<dyn Future<Output = Result<Held, String>> + Send + '_>> {
        Box::pin(async {
            inhibit()
                .await
                .map(|fd| -> Held { Box::new(fd) })
                .map_err(|error| error.to_string())
        })
    }
}

/// The inhibitor's file descriptor: logind holds it back until it closes.
async fn inhibit() -> zbus::Result<OwnedFd> {
    let connection = Connection::system().await?;
    let manager = Proxy::new(&connection, LOGIND, MANAGER_PATH, MANAGER).await?;
    manager.call("Inhibit", &INHIBIT).await
}
