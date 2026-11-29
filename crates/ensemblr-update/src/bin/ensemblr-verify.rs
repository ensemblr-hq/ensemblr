//! Verifies a release artifact with the same minisign check as the updater.

use std::fs;
use std::ops::ControlFlow;
use std::path::PathBuf;

use clap::Parser;
use ensemblr_update::verify::{RELEASE_PUBLIC_KEY, verify_file};

/// Check that a minisign signature is valid for an artifact and its release name.
#[derive(Parser)]
struct Args {
    /// Path to the artifact.
    artifact: PathBuf,
    /// Path to its minisign signature.
    signature: PathBuf,
    /// Exact asset name required in the signature's trusted comment.
    expected_name: String,
    /// Base64 public key for a secret-free dry run.
    #[arg(long, default_value = RELEASE_PUBLIC_KEY)]
    public_key: String,
}

/// Reads the CLI inputs and signature, then returns the updater's verification result.
///
/// # Errors
/// Returns an error when the signature file cannot be read or verification fails.
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args = Args::parse();
    let signature = fs::read_to_string(args.signature)?;
    verify_file(
        &args.artifact,
        &signature,
        &args.public_key,
        &args.expected_name,
        &mut || ControlFlow::Continue(()),
    )?;
    Ok(())
}
