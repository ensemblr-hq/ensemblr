//! A bundle's bytes as blobs (plan §2.5.1, §9 Q11): cut into chunks of at
//! most `min(SyncPort::max_file, 64 MiB)`, each one blob the engine seals
//! and uploads, and put together again on the Machine that applies it. A
//! bundle over 2 GiB doesn't move, and says why.

use std::fs::File;
use std::io::{self, Write as _};
use std::path::{Path, PathBuf};

use ensemblr_event::BlobRef;
use ensemblr_sync::files::disk;
use ensemblr_sync::files::parts::Staged;

use super::{HandoverError, PREFIX, blocking, disk_failed};
use crate::sync::port::SyncPort;

/// The largest chunk, whatever the server takes.
pub(super) const CHUNK_MOST: u64 = 64 * 1024 * 1024;

/// The largest bundle that moves.
pub(super) const MOVE_MOST: u64 = 2 * 1024 * 1024 * 1024;

/// How large each chunk of a bundle is for `port`.
fn chunk_size(port: &impl SyncPort) -> u64 {
    match port.max_file() {
        0 => CHUNK_MOST,
        most => most.min(CHUNK_MOST),
    }
}

/// Uploads the bundle at `file`, `size` bytes long, as chunks: their refs,
/// in order.
///
/// # Errors
///
/// [`HandoverError::TooLarge`] over [`MOVE_MOST`]; the engine's problem.
pub(super) async fn upload(
    port: &impl SyncPort,
    (file, size): (&Path, u64),
    (staging, staged): (&Path, &mut Staged),
) -> Result<Vec<BlobRef>, HandoverError> {
    if size > MOVE_MOST {
        return Err(HandoverError::TooLarge {
            size,
            limit: MOVE_MOST,
        });
    }
    let chunk = chunk_size(port);
    if size <= chunk {
        return Ok(port.upload(&[file]).await?);
    }
    let mut pieces = Vec::new();
    let mut from = 0;
    while from < size {
        let to = from.saturating_add(chunk).min(size);
        let piece = staged.add(disk::temporary_in(staging, PREFIX));
        let (source, copy) = (file.to_owned(), piece.clone());
        blocking(move || disk::copy_range(&source, from, to, &copy))
            .await?
            .map_err(|error| disk_failed(&error, file))?;
        pieces.push(piece);
        from = to;
    }
    let paths: Vec<&Path> = pieces.iter().map(PathBuf::as_path).collect();
    Ok(port.upload(&paths).await?)
}

/// Downloads `chunks` and puts them together, in order, into a new file in
/// the staging directory, which must come to `size` bytes: its path.
pub(super) async fn download(
    port: &impl SyncPort,
    (chunks, size): (&[BlobRef], u64),
    (staging, staged): (&Path, &mut Staged),
) -> Result<PathBuf, HandoverError> {
    let bundle = staged.add(disk::temporary_in(staging, PREFIX));
    let mut pieces = Vec::new();
    for chunk in chunks {
        let piece = staged.add(disk::temporary_in(staging, PREFIX));
        port.download(chunk, &piece).await?;
        pieces.push(piece);
    }
    let joined = bundle.clone();
    let written = blocking(move || join(&pieces, &joined))
        .await?
        .map_err(|error| disk_failed(&error, &bundle))?;
    if written == size {
        Ok(bundle)
    } else {
        tracing::warn!(written, size, "a bundle's chunks don't add up to it");
        Err(HandoverError::Failed(
            "a bundle's chunks don't add up to it".to_owned(),
        ))
    }
}

/// Copies `pieces`, in order, into a new file at `destination`: how many
/// bytes.
fn join(pieces: &[PathBuf], destination: &Path) -> io::Result<u64> {
    let mut out = disk::create_private(destination)?;
    let mut written = 0;
    for piece in pieces {
        written += io::copy(&mut File::open(piece)?, &mut out)?;
    }
    out.flush()?;
    Ok(written)
}
