//! The minisign check every downloaded artifact passes before anything is
//! unpacked or swapped (ADR 0220).

use std::fs::File;
use std::io::Read;
use std::path::Path;

use minisign_verify::{PublicKey, Signature};

/// The public key every release's artifacts are signed against, built into
/// both apps. Its key id is `7C7D8A0D1BA8941A`. The private key lives in
/// Infisical and the GitHub environment `release`.
pub const RELEASE_PUBLIC_KEY: &str = "RWQalKgbDYp9fCHt7c5ZcZm4NMOLhRG6raaFvYcBIkcaPKCTtRUtD814";

/// The size of each read while hashing an artifact.
const CHUNK: usize = 64 * 1024;

/// Why an artifact isn't trusted.
#[derive(Debug, thiserror::Error)]
pub enum VerifyError {
    /// The release has no signature beside the artifact.
    #[error("the release has no signature for `{artifact}`")]
    SignatureMissing {
        /// The artifact's name.
        artifact: String,
    },
    /// The public key isn't a minisign key.
    #[error("the built-in public key is unusable: {0}")]
    PublicKey(String),
    /// The signature file isn't a minisign signature, or is the legacy
    /// kind that can't be checked as a stream.
    #[error("the signature is malformed: {0}")]
    SignatureMalformed(String),
    /// The signature is well formed but isn't this key's signature of this
    /// file: another key, another file, or a file that changed.
    #[error("the signature does not match the artifact: {0}")]
    Mismatch(String),
    /// The artifact couldn't be read.
    #[error("couldn't read the artifact: {0}")]
    Io(#[from] std::io::Error),
}

/// Checks that `signature` is `public_key`'s minisign signature of the file at
/// `artifact`, reading the file in chunks. The signature has to be the
/// pre-hashed kind `minisign -S` makes by default, and its trusted comment is
/// checked with it.
///
/// # Errors
///
/// [`VerifyError::PublicKey`] or [`VerifyError::SignatureMalformed`] when
/// either won't decode, [`VerifyError::Mismatch`] when the signature isn't
/// for this key and file, and [`VerifyError::Io`] when the file can't be read.
pub fn verify_file(artifact: &Path, signature: &str, public_key: &str) -> Result<(), VerifyError> {
    let key = PublicKey::from_base64(public_key)
        .map_err(|error| VerifyError::PublicKey(error.to_string()))?;
    let signature = Signature::decode(signature)
        .map_err(|error| VerifyError::SignatureMalformed(error.to_string()))?;
    let mut verifier = key
        .verify_stream(&signature)
        .map_err(|error| VerifyError::Mismatch(error.to_string()))?;
    let mut file = File::open(artifact)?;
    let mut buffer = vec![0; CHUNK];
    loop {
        let read = file.read(&mut buffer)?;
        if read == 0 {
            break;
        }
        verifier.update(buffer.get(..read).unwrap_or_default());
    }
    verifier
        .finalize()
        .map_err(|error| VerifyError::Mismatch(error.to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;

    const GOOD_KEY: &str = "RWRU43gPV+KovkPLzvFi8ZKq+dX4+Ah2mSLdASkRuBts2ZQ7arYtV5Kn";
    const OTHER_KEY: &str = include_str!("../tests/fixtures/minisign/other.pub");
    const PAYLOAD: &[u8] = include_bytes!("../tests/fixtures/minisign/payload.bin");
    const SIGNATURE: &str = include_str!("../tests/fixtures/minisign/payload.bin.minisig");
    const OTHER_KEYS_SIGNATURE: &str =
        include_str!("../tests/fixtures/minisign/payload.other.minisig");

    /// The public key on the last line of a `.pub` fixture.
    fn key_of(pub_file: &str) -> &str {
        pub_file.lines().last().unwrap_or_default()
    }

    /// Writes `bytes` to a file in a scratch folder and returns both, the
    /// folder to keep it alive.
    fn artifact(bytes: &[u8]) -> (tempfile::TempDir, std::path::PathBuf) {
        let folder = tempfile::tempdir().expect("scratch folder");
        let path = folder.path().join("artifact");
        std::fs::write(&path, bytes).expect("artifact written");
        (folder, path)
    }

    #[test]
    fn the_key_that_signed_it_verifies_it() {
        let (_folder, path) = artifact(PAYLOAD);
        verify_file(&path, SIGNATURE, GOOD_KEY).expect("verifies");
    }

    #[test]
    fn a_changed_file_is_refused() {
        let (_folder, path) = artifact(b"update payload for tests, tampered\n");
        assert!(matches!(
            verify_file(&path, SIGNATURE, GOOD_KEY),
            Err(VerifyError::Mismatch(_))
        ));
    }

    #[test]
    fn a_signature_by_another_key_is_refused() {
        let (_folder, path) = artifact(PAYLOAD);
        assert!(matches!(
            verify_file(&path, OTHER_KEYS_SIGNATURE, GOOD_KEY),
            Err(VerifyError::Mismatch(_))
        ));
    }

    #[test]
    fn the_wrong_public_key_is_refused() {
        let (_folder, path) = artifact(PAYLOAD);
        assert!(matches!(
            verify_file(&path, SIGNATURE, key_of(OTHER_KEY)),
            Err(VerifyError::Mismatch(_))
        ));
    }

    #[test]
    fn the_built_in_key_does_not_accept_a_foreign_signature() {
        let (_folder, path) = artifact(PAYLOAD);
        assert!(matches!(
            verify_file(&path, SIGNATURE, RELEASE_PUBLIC_KEY),
            Err(VerifyError::Mismatch(_))
        ));
    }

    #[test]
    fn a_signature_that_is_not_one_is_malformed() {
        let (_folder, path) = artifact(PAYLOAD);
        for text in ["", "not a signature", "<html>404</html>"] {
            assert!(
                matches!(
                    verify_file(&path, text, GOOD_KEY),
                    Err(VerifyError::SignatureMalformed(_))
                ),
                "{text:?}"
            );
        }
    }

    #[test]
    fn a_missing_artifact_is_an_io_error() {
        let folder = tempfile::tempdir().expect("scratch folder");
        assert!(matches!(
            verify_file(&folder.path().join("none"), SIGNATURE, GOOD_KEY),
            Err(VerifyError::Io(_))
        ));
    }

    #[test]
    fn the_built_in_key_decodes() {
        assert!(PublicKey::from_base64(RELEASE_PUBLIC_KEY).is_ok());
    }
}
