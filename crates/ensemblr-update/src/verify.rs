//! The minisign check every downloaded artifact passes before anything is
//! unpacked or swapped (ADR 0220).
//!
//! Minisign proves that the release key signed some file. The signature's
//! trusted comment names that file (`timestamp:…\tfile:<name>\thashed`), and
//! [`verify_file`] requires the name to be the asset it expects: without that,
//! an older signed artifact, or the other app's, could be published under a
//! new version's name and would verify.

use std::fs::File;
use std::io::Read;
use std::ops::ControlFlow;
use std::path::Path;

use minisign_verify::{PublicKey, Signature};

/// The public key every release's artifacts are signed against, built into
/// both apps. Its key id is `7C7D8A0D1BA8941A`. The private key lives in
/// Infisical and the GitHub environment `release`.
pub const RELEASE_PUBLIC_KEY: &str = "RWQalKgbDYp9fCHt7c5ZcZm4NMOLhRG6raaFvYcBIkcaPKCTtRUtD814";

/// The size of each read while hashing an artifact.
const CHUNK: usize = 64 * 1024;

/// How many bytes are hashed between two calls of the cancellation check.
const CANCEL_STEP: u64 = 1024 * 1024;

/// The trusted comment's field that names the signed file.
const FILE_FIELD: &str = "file:";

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
    /// The signature is this key's, and valid, but for another asset: an
    /// older release's, the other app's or another platform's.
    #[error("the signature is for `{}`, not `{expected}`", found.as_deref().unwrap_or("no file"))]
    WrongFile {
        /// The asset's name the signature has to be for.
        expected: String,
        /// The `file:` field of the signature's trusted comment, when it has
        /// one.
        found: Option<String>,
    },
    /// The caller cancelled while the file was being hashed.
    #[error("the check was cancelled")]
    Cancelled,
    /// The artifact couldn't be read.
    #[error("couldn't read the artifact: {0}")]
    Io(#[from] std::io::Error),
}

/// Checks that `signature` is `public_key`'s minisign signature of the file at
/// `artifact`, made for the asset called `expected_name`, reading the file in
/// chunks. The signature has to be the pre-hashed kind `minisign -S` makes by
/// default, and its trusted comment is checked with it.
///
/// `cancelled` is called about once per mebibyte hashed; `Break` stops the
/// check with [`VerifyError::Cancelled`].
///
/// # Errors
///
/// [`VerifyError::PublicKey`] or [`VerifyError::SignatureMalformed`] when
/// either won't decode, [`VerifyError::Mismatch`] when the signature isn't
/// for this key and file, [`VerifyError::WrongFile`] when it is valid but
/// names another asset, [`VerifyError::Cancelled`], and [`VerifyError::Io`]
/// when the file can't be read.
pub fn verify_file(
    artifact: &Path,
    signature: &str,
    public_key: &str,
    expected_name: &str,
    cancelled: &mut dyn FnMut() -> ControlFlow<()>,
) -> Result<(), VerifyError> {
    verify_reader(
        File::open(artifact)?,
        signature,
        public_key,
        expected_name,
        cancelled,
    )
}

/// Verifies an open artifact against its signature, trusted name and key.
pub(crate) fn verify_reader(
    mut file: impl Read,
    signature: &str,
    public_key: &str,
    expected_name: &str,
    cancelled: &mut dyn FnMut() -> ControlFlow<()>,
) -> Result<(), VerifyError> {
    let key = PublicKey::from_base64(public_key)
        .map_err(|error| VerifyError::PublicKey(error.to_string()))?;
    let signature = Signature::decode(signature)
        .map_err(|error| VerifyError::SignatureMalformed(error.to_string()))?;
    let mut verifier = key
        .verify_stream(&signature)
        .map_err(|error| VerifyError::Mismatch(error.to_string()))?;
    let mut buffer = vec![0; CHUNK];
    let mut since_check: u64 = 0;
    loop {
        let read = file.read(&mut buffer)?;
        if read == 0 {
            break;
        }
        verifier.update(buffer.get(..read).unwrap_or_default());
        since_check += read as u64;
        if since_check >= CANCEL_STEP {
            since_check = 0;
            if cancelled().is_break() {
                return Err(VerifyError::Cancelled);
            }
        }
    }
    verifier
        .finalize()
        .map_err(|error| VerifyError::Mismatch(error.to_string()))?;
    let found = signed_file_name(signature.trusted_comment());
    if found.as_deref() == Some(expected_name) {
        Ok(())
    } else {
        Err(VerifyError::WrongFile {
            expected: expected_name.to_owned(),
            found,
        })
    }
}

/// The `file:` field of a trusted comment, whose fields are separated by
/// tabs.
fn signed_file_name(trusted_comment: &str) -> Option<String> {
    trusted_comment
        .split('\t')
        .find_map(|field| field.strip_prefix(FILE_FIELD))
        .map(str::to_owned)
}

#[cfg(test)]
mod tests {
    use super::*;

    const OTHER_KEY: &str = include_str!("../tests/fixtures/minisign/other.pub");
    const GOOD_KEY: &str = include_str!("../tests/fixtures/minisign/good.pub");
    const PAYLOAD: &[u8] = include_bytes!("../tests/fixtures/minisign/payload.bin");
    const NAME: &str = "Ensemblr-0.3.0-x86_64.AppImage";
    const SIGNATURE: &str = include_str!("../tests/fixtures/minisign/ensemblr-0.3.0.minisig");
    const OLD_VERSIONS_SIGNATURE: &str =
        include_str!("../tests/fixtures/minisign/ensemblr-0.2.6.minisig");
    const OLD_CONCIERGE_PREFIX_SIGNATURE: &str =
        include_str!("../tests/fixtures/minisign/concierge-0.3.0.minisig");
    const OTHER_KEYS_SIGNATURE: &str =
        include_str!("../tests/fixtures/minisign/ensemblr-0.3.0.other-key.minisig");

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

    /// Verifies `bytes` against `signature` and `key`, for the asset `NAME`.
    fn check(bytes: &[u8], signature: &str, key: &str) -> Result<(), VerifyError> {
        let (_folder, path) = artifact(bytes);
        verify_file(&path, signature, key_of(key), NAME, &mut || {
            ControlFlow::Continue(())
        })
    }

    #[test]
    fn the_key_that_signed_it_verifies_it_under_its_name() {
        check(PAYLOAD, SIGNATURE, GOOD_KEY).expect("verifies");
    }

    #[test]
    fn a_changed_file_is_refused() {
        let result = check(b"update payload for tests, tampered\n", SIGNATURE, GOOD_KEY);
        assert!(matches!(result, Err(VerifyError::Mismatch(_))));
    }

    #[test]
    fn a_signature_by_another_key_is_refused() {
        let result = check(PAYLOAD, OTHER_KEYS_SIGNATURE, GOOD_KEY);
        assert!(matches!(result, Err(VerifyError::Mismatch(_))));
    }

    #[test]
    fn the_wrong_public_key_is_refused() {
        let result = check(PAYLOAD, SIGNATURE, OTHER_KEY);
        assert!(matches!(result, Err(VerifyError::Mismatch(_))));
    }

    #[test]
    fn an_older_versions_signed_artifact_under_a_newer_name_is_refused() {
        let result = check(PAYLOAD, OLD_VERSIONS_SIGNATURE, GOOD_KEY);
        match result {
            Err(VerifyError::WrongFile { expected, found }) => {
                assert_eq!(expected, NAME);
                assert_eq!(found.as_deref(), Some("Ensemblr-0.2.6-x86_64.AppImage"));
            }
            other => panic!("expected WrongFile, got {other:?}"),
        }
    }

    /// A Concierge download requires a valid signature naming its current filename.
    #[test]
    fn a_concierge_download_rejects_other_signed_filenames() {
        let target =
            crate::Target::new(crate::Platform::Linux, crate::Arch::X64).expect("Linux x64");
        let concierge = crate::App::Concierge.artifact_name("0.3.0", target);
        let (_folder, path) = artifact(PAYLOAD);
        for (signature, wrong_name) in [
            (SIGNATURE, NAME),
            (
                OLD_CONCIERGE_PREFIX_SIGNATURE,
                "Concierge-0.3.0-x86_64.AppImage",
            ),
        ] {
            let result = verify_file(&path, signature, key_of(GOOD_KEY), &concierge, &mut || {
                ControlFlow::Continue(())
            });
            match result {
                Err(VerifyError::WrongFile { expected, found }) => {
                    assert_eq!(expected, "EnsemblrConcierge-0.3.0-x86_64.AppImage");
                    assert_eq!(found.as_deref(), Some(wrong_name));
                }
                other => panic!("expected WrongFile, got {other:?}"),
            }
        }
    }

    #[test]
    fn the_built_in_key_does_not_accept_a_foreign_signature() {
        let (_folder, path) = artifact(PAYLOAD);
        let result = verify_file(&path, SIGNATURE, RELEASE_PUBLIC_KEY, NAME, &mut || {
            ControlFlow::Continue(())
        });
        assert!(matches!(result, Err(VerifyError::Mismatch(_))));
    }

    #[test]
    fn a_signature_that_is_not_one_is_malformed() {
        for text in ["", "not a signature", "<html>404</html>"] {
            let result = check(PAYLOAD, text, GOOD_KEY);
            assert!(
                matches!(result, Err(VerifyError::SignatureMalformed(_))),
                "{text:?}"
            );
        }
    }

    #[test]
    fn a_missing_artifact_is_an_io_error() {
        let folder = tempfile::tempdir().expect("scratch folder");
        let result = verify_file(
            &folder.path().join("none"),
            SIGNATURE,
            key_of(GOOD_KEY),
            NAME,
            &mut || ControlFlow::Continue(()),
        );
        assert!(matches!(result, Err(VerifyError::Io(_))));
    }

    #[test]
    fn a_cancelled_check_stops_with_a_typed_error() {
        let big = vec![0u8; 3 * 1024 * 1024];
        let (_folder, path) = artifact(&big);
        let mut calls = 0;
        let result = verify_file(&path, SIGNATURE, key_of(GOOD_KEY), NAME, &mut || {
            calls += 1;
            ControlFlow::Break(())
        });
        assert!(matches!(result, Err(VerifyError::Cancelled)));
        assert_eq!(calls, 1);
    }

    #[test]
    fn the_trusted_comments_file_field_is_found_among_the_others() {
        assert_eq!(
            signed_file_name("timestamp:1\tfile:A.zip\thashed").as_deref(),
            Some("A.zip")
        );
        assert_eq!(signed_file_name("timestamp:1\thashed"), None);
        assert_eq!(signed_file_name("file:A.zip").as_deref(), Some("A.zip"));
    }

    #[test]
    fn the_built_in_key_decodes() {
        assert!(PublicKey::from_base64(RELEASE_PUBLIC_KEY).is_ok());
    }
}
