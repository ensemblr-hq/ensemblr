//! [`Client`]'s upload of a file from the app's disk to an Environment on
//! another Machine (ADR 0193).

use std::fmt::Write;

use ensemblr_core::{UploadId, WorkspaceId};
use ensemblr_protocol::{BLOB_CHUNK_MAX, BlobChunk, BlobHash, Request, Response, UploadRequest};
use sha2::{Digest, Sha256};

use crate::client::Client;
use crate::error::ClientError;

impl Client {
    /// Uploads `bytes` as `name` for `workspace`, in chunks, and finishes;
    /// the answer goes in `AttachmentSource::Uploaded`. An upload that fails
    /// after it started is aborted.
    ///
    /// # Errors
    ///
    /// A [`ClientError`] when the daemon can't be reached or refuses:
    /// `upload` with `too_large`, `out_of_order`, `hash_mismatch` or `disk`.
    pub async fn upload(
        &self,
        workspace: WorkspaceId,
        name: &str,
        bytes: &[u8],
    ) -> Result<UploadId, ClientError> {
        let start = UploadRequest::Start {
            workspace,
            name: name.to_owned(),
            size: bytes.len() as u64,
        };
        let Response::UploadStarted(started) = self.request(Request::Upload(start)).await? else {
            return Err(ClientError::Unexpected);
        };
        let upload = started.upload;
        match self.send_chunks(upload, started.chunk, bytes).await {
            Ok(()) => Ok(upload),
            Err(error) => {
                // The daemon sweeps it after an hour if this fails too.
                let _aborted = self
                    .done(Request::Upload(UploadRequest::Abort { upload }))
                    .await;
                Err(error)
            }
        }
    }

    async fn send_chunks(
        &self,
        upload: UploadId,
        chunk: u32,
        bytes: &[u8],
    ) -> Result<(), ClientError> {
        let size = usize::try_from(chunk.clamp(1, BLOB_CHUNK_MAX)).unwrap_or(1);
        let mut offset = 0_u64;
        for part in bytes.chunks(size) {
            let request = UploadRequest::Chunk {
                upload,
                offset,
                bytes: BlobChunk::new(offset, part).bytes,
            };
            self.done(Request::Upload(request)).await?;
            offset += part.len() as u64;
        }
        let finish = UploadRequest::Finish {
            upload,
            hash: hash_of(bytes),
        };
        self.done(Request::Upload(finish)).await
    }
}

/// The SHA-256 of `bytes`, in lowercase hex.
pub(crate) fn hash_of(bytes: &[u8]) -> BlobHash {
    let digest = Sha256::digest(bytes);
    let mut hex = String::with_capacity(64);
    for byte in digest {
        let _written = write!(hex, "{byte:02x}");
    }
    BlobHash(hex)
}

#[cfg(test)]
mod tests {
    use super::hash_of;

    #[test]
    fn the_hash_is_sha256_in_lowercase_hex() {
        assert_eq!(
            hash_of(b"test").0,
            "9f86d081884c7d659a2feaa0c55ad015a3bf4f1b2b0b822cd15d6c15b0f00a08"
        );
    }
}
