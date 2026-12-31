//! The user's `muse` CLI: where it is, its version and its sign-in.

use std::io;
use std::ops::RangeInclusive;
use std::path::{Path, PathBuf};
use std::time::Duration;

use ensemblr_harness::{CliError, CliVersion, LocateError};

/// The program's name, as searched for on the `PATH`.
const PROGRAM: &str = "muse";

/// The oldest release both hooks were proven on; older ones are refused.
pub const OLDEST_SUPPORTED: CliVersion = CliVersion::new(1, 5, 5);

/// The releases the driver was checked against.
pub const TESTED_VERSIONS: RangeInclusive<CliVersion> =
    OLDEST_SUPPORTED..=CliVersion::new(1, 5, u32::MAX);

/// The device code a sign-in shows and the page it is entered on.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SignInCode {
    /// The code to type.
    pub code: String,
    /// The page that takes it.
    pub url: String,
}

/// The user's own `muse` CLI.
#[derive(Debug, Clone)]
pub struct Muse {
    program: PathBuf,
}

impl Muse {
    /// A `muse` at a known path.
    ///
    /// Takes the program's path and returns the handle on it.
    #[must_use]
    pub const fn new(program: PathBuf) -> Self {
        Self { program }
    }

    /// Finds the user's `muse`. Not built yet, so it always finds none.
    ///
    /// # Errors
    ///
    /// [`LocateError::NotFound`].
    pub async fn locate() -> Result<Self, LocateError> {
        Err(LocateError::NotFound {
            program: PROGRAM.to_owned(),
            searched: Vec::new(),
        })
    }

    /// The program's path.
    #[must_use]
    pub fn program(&self) -> &Path {
        &self.program
    }

    /// The version the CLI reports.
    ///
    /// # Errors
    ///
    /// [`CliError::Run`] until this is built.
    pub async fn version(&self) -> Result<CliVersion, CliError> {
        Err(self.unsupported())
    }

    /// Whether `account/read` says the user is signed in. Spends no prompt.
    ///
    /// # Errors
    ///
    /// [`CliError::Run`] until this is built.
    pub async fn signed_in(&self) -> Result<bool, CliError> {
        Err(self.unsupported())
    }

    /// Signs in by device code over MSP, giving up after `limit`. `on_code`
    /// gets the code and the page.
    ///
    /// # Errors
    ///
    /// [`CliError::Run`] until this is built.
    pub async fn sign_in(
        &self,
        limit: Duration,
        on_code: impl Fn(SignInCode) + Send,
    ) -> Result<(), CliError> {
        let _ = (limit, on_code);
        Err(self.unsupported())
    }

    /// The error every operation on the CLI answers with for now.
    fn unsupported(&self) -> CliError {
        CliError::Run {
            program: self.program.clone(),
            source: io::Error::from(io::ErrorKind::Unsupported),
        }
    }
}

#[cfg(test)]
mod tests {
    use ensemblr_harness::LocateError;

    use super::Muse;

    #[tokio::test]
    async fn muse_reads_as_not_installed() {
        assert!(matches!(
            Muse::locate().await,
            Err(LocateError::NotFound { .. })
        ));
    }
}
