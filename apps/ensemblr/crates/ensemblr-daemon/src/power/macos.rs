//! macOS's idle-sleep inhibitor, an `IOPMAssertion` released by its RAII
//! guard when the state machine lets go or the daemon exits.

use std::future::Future;
use std::pin::Pin;

use keepawake::Builder;

use super::{Bus, Held};

/// `IOKit`'s power assertion service.
pub(super) struct IoPm;

impl Bus for IoPm {
    fn inhibit(&self) -> Pin<Box<dyn Future<Output = Result<Held, String>> + Send + '_>> {
        Box::pin(std::future::ready(
            Builder::default()
                .idle(true)
                .reason("An agent is working")
                .app_name("Ensemblr")
                .app_reverse_domain("dev.ensemblr.ensemblr")
                .create()
                .map(|assertion| -> Held { Box::new(assertion) })
                .map_err(|error| error.to_string()),
        ))
    }
}

#[cfg(test)]
mod tests {
    use std::process::Command;

    use super::IoPm;
    use crate::power::Bus as _;

    const REASON: &str = "An agent is working";

    fn assertions() -> String {
        let output = Command::new("/usr/bin/pmset")
            .args(["-g", "assertions"])
            .output()
            .unwrap();
        assert!(output.status.success());
        String::from_utf8_lossy(&output.stdout).into_owned()
    }

    #[tokio::test]
    #[ignore = "isolated integration smoke: reads the Mac's live IOPM assertions"]
    async fn iopm_assertion_exists_exactly_while_held() {
        let held = IoPm.inhibit().await.unwrap();
        assert!(assertions().contains(REASON));
        drop(held);
        assert!(!assertions().contains(REASON));
    }
}
