//! Verifies release signatures and feed documents using the updater's checks.

use std::fs;
use std::ops::ControlFlow;
use std::path::PathBuf;

use clap::{Parser, Subcommand};
use ensemblr_update::FeedDocument;
use ensemblr_update::verify::{RELEASE_PUBLIC_KEY, verify_file};

/// Verify a release asset using the updater's checks.
#[derive(Parser)]
struct Args {
    #[command(subcommand)]
    check: Check,
}

/// The updater check to apply to the supplied file.
#[derive(Subcommand)]
enum Check {
    /// Check a signed artifact and the asset name in its signature.
    Signature {
        /// Path to the artifact.
        artifact: PathBuf,
        /// Path to its minisign signature.
        signature: PathBuf,
        /// Exact asset name required in the signature's trusted comment.
        expected_name: String,
        /// Base64 public key for a secret-free dry run.
        #[arg(long, default_value = RELEASE_PUBLIC_KEY)]
        public_key: String,
    },
    /// Check that the updater can parse a feed document.
    Feed {
        /// Path to the feed document.
        document: PathBuf,
    },
}

/// Reads the CLI inputs and returns the updater's verification result.
///
/// # Errors
/// Returns an error when a file cannot be read or verification fails.
fn main() -> Result<(), Box<dyn std::error::Error>> {
    match Args::parse().check {
        Check::Signature {
            artifact,
            signature,
            expected_name,
            public_key,
        } => {
            let signature = fs::read_to_string(signature)?;
            verify_file(
                &artifact,
                &signature,
                &public_key,
                &expected_name,
                &mut || ControlFlow::Continue(()),
            )?;
        }
        Check::Feed { document } => {
            FeedDocument::parse(&fs::read(document)?)?;
        }
    }
    Ok(())
}
