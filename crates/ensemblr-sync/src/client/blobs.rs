//! Files by their hash, streamed between the server and the disk
//! (ADR 0074).

use std::fs::{self, File, OpenOptions};
use std::io::{ErrorKind, Read, Write};
use std::os::unix::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};

use ensemblr_event::{BlobHash, BlobHasher};
use uuid::Uuid;

use super::{
    BLOB_TIMED_OUT, BLOB_TIMEOUT, Method, SyncClient, SyncError, bearer, encode, read_answer,
    succeeded, unreachable_in,
};
use crate::wire::{
    BlobList, MAX_BLOB_BYTES, MISSING_BLOBS_PATH, MachineToken, blob_path, task_blob_path,
};

/// How many bytes one read of a download takes.
const CHUNK: usize = 64 * 1024;

/// How many names a download tries for its temporary file before it gives
/// up on there being a free one.
const NAME_ATTEMPTS: u32 = 8;

impl SyncClient {
    /// Which of `blobs` the Account lacks.
    ///
    /// # Errors
    ///
    /// A [`SyncError`].
    pub async fn missing_blobs(
        &self,
        token: &MachineToken,
        blobs: &BlobList,
    ) -> Result<BlobList, SyncError> {
        self.json(
            Method::Post,
            MISSING_BLOBS_PATH,
            Some(token),
            Some(encode(blobs)),
        )
        .await
    }

    /// Uploads the file at `file`, which the server checks hashes to
    /// `hash`. The file streams from disk. A blob the Account holds
    /// already is a success.
    ///
    /// # Errors
    ///
    /// A [`SyncError`]. A refusal's [`kind`](SyncError::kind) says why:
    /// [`TooLarge`](crate::wire::ErrorKind::TooLarge) when the file is over
    /// the server's limit on one file,
    /// [`AccountFull`](crate::wire::ErrorKind::AccountFull) when storing it
    /// would take the Account over its limit, and
    /// [`InvalidRequest`](crate::wire::ErrorKind::InvalidRequest) when the
    /// file doesn't hash to `hash`. A file that can't be read is
    /// [`SyncError::Local`].
    pub async fn put_blob(
        &self,
        token: &MachineToken,
        hash: &BlobHash,
        file: &Path,
    ) -> Result<(), SyncError> {
        let file = file.to_owned();
        self.on_blob(token, &blob_path(hash), move |agent, url, authorization| {
            upload(agent, url, authorization, &file)
        })
        .await
    }

    /// Downloads the blob `hash` to `destination`: into a temporary file
    /// beside it, which is renamed into place once its bytes hash to
    /// `hash`. Bytes that don't are an error, and nothing is left behind.
    ///
    /// # Errors
    ///
    /// A [`SyncError`]; [`NotFound`](crate::wire::ErrorKind::NotFound) when
    /// the Account doesn't hold the blob. A file that can't be written is
    /// [`SyncError::Local`]. Bytes that don't hash to `hash` count as
    /// unreachable: the server or the network damaged them.
    pub async fn get_blob(
        &self,
        token: &MachineToken,
        hash: &BlobHash,
        destination: &Path,
    ) -> Result<(), SyncError> {
        let (named, destination) = (*hash, destination.to_owned());
        self.on_blob(token, &blob_path(hash), move |agent, url, authorization| {
            download(agent, url, authorization, &named, &destination)
        })
        .await
    }

    /// Downloads the blob `hash` of a file in `task` to `destination`, as
    /// [`get_blob`](Self::get_blob) does. When the Account doesn't hold the
    /// blob, the server answers with the copy of another Account that
    /// shares `task`, as long as one of the Task's `files` events names it
    /// (ADR 0086).
    ///
    /// # Errors
    ///
    /// As [`get_blob`](Self::get_blob).
    pub async fn get_task_blob(
        &self,
        token: &MachineToken,
        hash: &BlobHash,
        task: Uuid,
        destination: &Path,
    ) -> Result<(), SyncError> {
        let (named, destination) = (*hash, destination.to_owned());
        let path = task_blob_path(hash, task);
        self.on_blob(token, &path, move |agent, url, authorization| {
            download(agent, url, authorization, &named, &destination)
        })
        .await
    }

    /// Runs `work` on the blocking pool with the agent, the URL of `path`
    /// and the `Authorization` header for `token`.
    async fn on_blob(
        &self,
        token: &MachineToken,
        path: &str,
        work: impl FnOnce(&ureq::Agent, &str, &str) -> Result<(), SyncError> + Send + 'static,
    ) -> Result<(), SyncError> {
        let agent = self.agent.clone();
        let url = self.address.url(path);
        let authorization = bearer(token.as_str());
        tokio::task::spawn_blocking(move || work(&agent, &url, &authorization))
            .await
            .map_err(|_| stopped())?
    }
}

fn stopped() -> SyncError {
    SyncError::Unreachable {
        reason: "the transfer stopped".to_owned(),
    }
}

/// An error for a file on this computer that couldn't be used.
fn local(action: &str, path: &Path, error: &std::io::Error) -> SyncError {
    SyncError::Local {
        reason: format!("couldn't {action} {}: {error}", path.display()),
    }
}

fn upload(
    agent: &ureq::Agent,
    url: &str,
    authorization: &str,
    path: &Path,
) -> Result<(), SyncError> {
    let file = File::open(path).map_err(|error| local("read", path, &error))?;
    let mut answer = agent
        .put(url)
        .header("Accept", "application/json")
        .header("Content-Type", "application/octet-stream")
        .header("Authorization", authorization)
        .config()
        .timeout_global(Some(BLOB_TIMEOUT))
        .build()
        .send(file)
        .map_err(|error| unreachable_in(&error, BLOB_TIMED_OUT))?;
    let answer =
        read_answer(&mut answer).map_err(|error| unreachable_in(&error, BLOB_TIMED_OUT))?;
    succeeded(answer).map(drop)
}

/// A file being downloaded, removed again unless it was kept.
struct Partial {
    path: PathBuf,
    kept: bool,
}

impl Partial {
    /// Makes a new file beside `destination`, which only the user may read.
    /// Its name has random digits and the file must not exist: the folder is
    /// often one a sandboxed `claude` writes in, so a link planted under a
    /// name this makes can't have the download follow it. `O_EXCL` fails on a
    /// link whatever it points at.
    fn create(destination: &Path, hash: &BlobHash) -> Result<(Self, File), SyncError> {
        let directory = destination
            .parent()
            .filter(|parent| !parent.as_os_str().is_empty())
            .unwrap_or_else(|| Path::new("."));
        for _ in 0..NAME_ATTEMPTS {
            let path = directory.join(format!(".{hash}.{}.part", random_digits()?));
            match OpenOptions::new()
                .write(true)
                .create_new(true)
                .mode(0o600)
                .open(&path)
            {
                Ok(file) => return Ok((Self { path, kept: false }, file)),
                Err(error) if error.kind() == ErrorKind::AlreadyExists => {}
                Err(error) => return Err(local("write", &path, &error)),
            }
        }
        Err(SyncError::Local {
            reason: format!(
                "couldn't find a free name for a temporary file beside {}",
                destination.display()
            ),
        })
    }
}

impl Drop for Partial {
    fn drop(&mut self) {
        if !self.kept {
            // It may never have been made.
            let _ = fs::remove_file(&self.path);
        }
    }
}

/// Sixteen random hex digits, for a name nobody can guess.
fn random_digits() -> Result<String, SyncError> {
    let mut bytes = [0_u8; 8];
    getrandom::fill(&mut bytes).map_err(|error| SyncError::Local {
        reason: format!("couldn't get random bytes for a temporary file's name: {error}"),
    })?;
    Ok(format!("{:016x}", u64::from_le_bytes(bytes)))
}

/// Fetches the blob `hash` from `url` with `agent`, signed in by `authorization`,
/// into the file `destination`.
///
/// At most the length the server announced is read, and never past the largest
/// blob there is: bytes beyond it can't hash to `hash`, so they are never
/// written. A hash that differs blames the server or the network, since the
/// file on this computer is fine.
///
/// # Errors
///
/// [`SyncError`] when the server refuses, the download breaks off, its bytes
/// differ from `hash` or the file can't be written.
fn download(
    agent: &ureq::Agent,
    url: &str,
    authorization: &str,
    hash: &BlobHash,
    destination: &Path,
) -> Result<(), SyncError> {
    let mut answer = agent
        .get(url)
        .header("Authorization", authorization)
        .config()
        .timeout_global(Some(BLOB_TIMEOUT))
        .build()
        .call()
        .map_err(|error| unreachable_in(&error, BLOB_TIMED_OUT))?;
    let status = answer.status().as_u16();
    if !(200..300).contains(&status) {
        let answer =
            read_answer(&mut answer).map_err(|error| unreachable_in(&error, BLOB_TIMED_OUT))?;
        return succeeded(answer).map(drop);
    }
    let announced = answer
        .headers()
        .get("content-length")
        .and_then(|value| value.to_str().ok())
        .and_then(|value| value.parse::<u64>().ok());
    let limit = announced.unwrap_or(MAX_BLOB_BYTES);
    if limit > MAX_BLOB_BYTES {
        return Err(SyncError::Unreachable {
            reason: format!(
                "the server is sending {limit} bytes, more than the {MAX_BLOB_BYTES} any blob holds"
            ),
        });
    }
    let (mut partial, mut file) = Partial::create(destination, hash)?;
    let mut hasher = BlobHasher::new();
    let mut reader = answer.body_mut().as_reader().take(limit);
    let mut chunk = vec![0; CHUNK];
    loop {
        let read = reader
            .read(&mut chunk)
            .map_err(|error| SyncError::Unreachable {
                reason: format!("the download broke off: {error}"),
            })?;
        if read == 0 {
            break;
        }
        let piece = chunk.get(..read).unwrap_or_default();
        hasher.update(piece);
        file.write_all(piece)
            .map_err(|error| local("write", &partial.path, &error))?;
    }
    file.sync_all()
        .map_err(|error| local("write", &partial.path, &error))?;
    drop(file);
    let got = hasher.finish();
    if got != *hash {
        return Err(SyncError::Unreachable {
            reason: format!(
                "the bytes that came down hash to {got}, not to {hash}: the server or the \
                 network damaged them"
            ),
        });
    }
    fs::rename(&partial.path, destination).map_err(|error| local("write", destination, &error))?;
    partial.kept = true;
    Ok(())
}
