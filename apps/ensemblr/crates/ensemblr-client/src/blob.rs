//! [`Client`]'s reads of bytes in place of paths (ADR 0193): what the app
//! asks an Environment on another Machine for when it draws a picture or
//! opens a file the daemon answered with a path for.

use ensemblr_core::attachment::STORE_MAX;
use ensemblr_protocol::{
    BLOB_CHUNK_MAX, BlobHash, BlobPlace, BlobRequest, BlobStat, Request, Response,
};

use crate::client::Client;
use crate::error::ClientError;

impl Client {
    /// The size, type and hash of `place`, so a read can be skipped when the
    /// app has the bytes already.
    ///
    /// # Errors
    ///
    /// A [`ClientError`] when the daemon can't be reached or refuses:
    /// `blob` with `not_found`, `outside_reach` or `too_large`.
    pub async fn stat_blob(&self, place: BlobPlace) -> Result<BlobStat, ClientError> {
        match self
            .request(Request::Blob(BlobRequest::Stat { place }))
            .await?
        {
            Response::BlobStat(stat) => Ok(stat),
            _ => Err(ClientError::Unexpected),
        }
    }

    /// Up to `len` bytes of `place` from `offset`; fewer at its end.
    ///
    /// # Errors
    ///
    /// A [`ClientError`] when the daemon can't be reached or refuses: `blob`
    /// with `changed` when the file's hash isn't `hash` any more.
    pub async fn read_blob(
        &self,
        place: BlobPlace,
        hash: BlobHash,
        offset: u64,
        len: u32,
    ) -> Result<Vec<u8>, ClientError> {
        let len = len.min(BLOB_CHUNK_MAX);
        let request = BlobRequest::Read {
            place,
            hash,
            offset,
            len,
        };
        match self.request(Request::Blob(request)).await? {
            Response::BlobChunk(chunk) if chunk.offset == offset => chunk
                .decode()
                .filter(|bytes| bytes.len() as u64 <= u64::from(len))
                .ok_or(ClientError::Unexpected),
            _ => Err(ClientError::Unexpected),
        }
    }

    /// All of `place`, read in chunks of [`BLOB_CHUNK_MAX`], with its stat.
    ///
    /// A daemon refuses anything over [`STORE_MAX`], so a bigger size is a lie
    /// that would have this read grow without end. The app caches by the
    /// stat's hash, so bytes that don't match it, from a file rewritten that
    /// the daemon's hash memory didn't notice, must not land there.
    ///
    /// # Errors
    ///
    /// A [`ClientError`] when the daemon can't be reached or refuses, and
    /// [`ClientError::Unexpected`] when it sends fewer bytes than it said the
    /// file holds, says it holds more than a daemon serves, or sends bytes
    /// whose SHA-256 isn't the stat's hash.
    pub async fn read_blob_all(
        &self,
        place: BlobPlace,
    ) -> Result<(BlobStat, Vec<u8>), ClientError> {
        let stat = self.stat_blob(place.clone()).await?;
        if stat.size > STORE_MAX {
            return Err(ClientError::Unexpected);
        }
        let mut bytes = Vec::with_capacity(usize::try_from(stat.size).unwrap_or(0));
        while (bytes.len() as u64) < stat.size {
            let want = (stat.size - bytes.len() as u64).min(u64::from(BLOB_CHUNK_MAX));
            let len = u32::try_from(want).unwrap_or(BLOB_CHUNK_MAX);
            let chunk = self
                .read_blob(place.clone(), stat.hash.clone(), bytes.len() as u64, len)
                .await?;
            if chunk.is_empty() {
                return Err(ClientError::Unexpected);
            }
            bytes.extend_from_slice(&chunk);
        }
        if BlobHash::of(&bytes) != stat.hash {
            return Err(ClientError::Unexpected);
        }
        Ok((stat, bytes))
    }
}
