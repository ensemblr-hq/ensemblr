//! Sweeps private extraction directories left by earlier AppImage daemon starts.

use std::fs::{self, Metadata};
use std::io;
use std::os::unix::fs::MetadataExt as _;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

const MIN_AGE: Duration = Duration::from_mins(10);

/// Removes unused, stale extraction directories in this daemon's `cache`.
pub(crate) fn sweep(cache: &Path) {
    let uid = rustix::process::geteuid().as_raw();
    if let Err(error) = sweep_at(cache, Path::new("/proc"), uid, SystemTime::now()) {
        tracing::warn!(%error, "AppImage cleanup stopped; remaining copies kept");
    }
}

/// Sweeps the cache for `uid`, using `proc` for process links and `now` for age.
fn sweep_at(cache: &Path, proc: &Path, uid: u32, now: SystemTime) -> io::Result<()> {
    let root = cache.join("appimage");
    match root.symlink_metadata() {
        Ok(metadata) if private_dir(&metadata, uid) => {}
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(()),
        Err(error) => return Err(error),
        Ok(_) => {
            return Err(io::Error::other(
                "AppImage cache root is not a safe directory",
            ));
        }
    }
    if !private_dir(&cache.symlink_metadata()?, uid) {
        return Err(io::Error::other(
            "AppImage cache parent is not a safe directory",
        ));
    }
    let root = root.canonicalize()?;
    let candidates = candidates(&root, uid, now)?;
    if candidates.is_empty() {
        return Ok(());
    }
    let live = process_paths(proc, uid)?;
    for (path, original) in candidates {
        if live.iter().any(|link| link.starts_with(&path)) {
            tracing::debug!(path = %path.display(), "AppImage copy kept: in use");
        } else if !path.symlink_metadata().is_ok_and(|current| {
            private_dir(&current, uid)
                && current.ino() == original.ino()
                && current.dev() == original.dev()
                && current.modified().ok() == original.modified().ok()
        }) {
            tracing::debug!(path = %path.display(), "AppImage copy kept: directory changed");
        } else {
            match fs::remove_dir_all(&path) {
                Ok(()) => tracing::info!(path = %path.display(), "removed unused AppImage copy"),
                Err(error) => {
                    tracing::warn!(%error, path = %path.display(), "could not remove AppImage copy")
                }
            }
        }
    }
    Ok(())
}

/// Returns eligible extraction directories and their identities under `root`.
fn candidates(root: &Path, uid: u32, now: SystemTime) -> io::Result<Vec<(PathBuf, Metadata)>> {
    let mut candidates = Vec::new();
    for version in root.read_dir()? {
        let version = version?;
        let path = version.path();
        if !version.file_name().to_str().is_some_and(is_version)
            || !private_dir(&path.symlink_metadata()?, uid)
        {
            tracing::debug!(path = %path.display(), "AppImage entry kept: unsafe version directory");
            continue;
        }
        for entry in path.read_dir()? {
            let entry = entry?;
            let path = entry.path();
            let metadata = path.symlink_metadata()?;
            let name = entry.file_name();
            let named = name
                .as_encoded_bytes()
                .strip_prefix(b"daemon-")
                .is_some_and(|suffix| {
                    suffix.len() == 6 && suffix.iter().all(u8::is_ascii_alphanumeric)
                });
            if named
                && private_dir(&metadata, uid)
                && now
                    .duration_since(metadata.modified()?)
                    .is_ok_and(|age| age > MIN_AGE)
            {
                candidates.push((path, metadata));
            } else {
                tracing::debug!(path = %path.display(), "AppImage entry kept: fresh or unexpected directory");
            }
        }
    }
    Ok(candidates)
}

/// Recognizes Cargo's version directory names, including prerelease and build suffixes.
fn is_version(name: &str) -> bool {
    let mut sections = name.splitn(2, ['-', '+']);
    let mut numbers = sections.next().unwrap_or_default().split('.');
    (0..3).all(|_| {
        numbers.next().is_some_and(|number| {
            number.parse::<u64>().is_ok()
                && number.bytes().all(|byte| byte.is_ascii_digit())
                && (number == "0" || !number.starts_with('0'))
        })
    }) && numbers.next().is_none()
        && sections.next().is_none_or(|suffix| {
            !suffix.is_empty()
                && suffix
                    .bytes()
                    .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'.' | b'-' | b'+'))
        })
}

/// Accepts real directories with the expected owner and without group or other write access.
fn private_dir(metadata: &Metadata, uid: u32) -> bool {
    metadata.is_dir() && metadata.uid() == uid && metadata.mode() & 0o022 == 0
}

/// Reads executable and working-directory links for each of `uid`'s live
/// processes in `proc`. Any incomplete read aborts the sweep.
fn process_paths(proc: &Path, uid: u32) -> io::Result<Vec<PathBuf>> {
    let mut paths = Vec::new();
    for entry in proc.read_dir()? {
        let entry = entry?;
        if !entry
            .file_name()
            .as_encoded_bytes()
            .iter()
            .all(u8::is_ascii_digit)
        {
            continue;
        }
        let path = entry.path();
        match process_links(&path, uid) {
            Ok(Some(links)) => paths.extend(links),
            Ok(None) => {}
            Err(error) if error.kind() == io::ErrorKind::NotFound && !path.try_exists()? => {}
            Err(error) => return Err(io::Error::other(format!("{}: {error}", path.display()))),
        }
    }
    Ok(paths)
}

/// Reads the two directory-use links for a live process of `uid` at `path`.
/// Procfs can report a different directory owner for a non-dumpable process,
/// so use the IDs in its status file.
fn process_links(path: &Path, uid: u32) -> io::Result<Option<[PathBuf; 2]>> {
    let status = fs::read(path.join("status"))?;
    let status = String::from_utf8_lossy(&status);
    let ids = status
        .lines()
        .find_map(|line| line.strip_prefix("Uid:"))
        .ok_or_else(|| io::Error::other("missing Uid in process status"))?;
    let own = ids
        .split_whitespace()
        .any(|id| id.parse::<u32>() == Ok(uid));
    let state = status
        .lines()
        .find_map(|line| line.strip_prefix("State:"))
        .ok_or_else(|| io::Error::other("missing State in process status"))?;
    if !own || state.trim_start().starts_with(['Z', 'X']) {
        return Ok(None);
    }
    Ok(Some([
        fs::read_link(path.join("exe"))?,
        fs::read_link(path.join("cwd"))?,
    ]))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs::{File, FileTimes};
    use std::os::unix::fs::symlink;

    /// Creates an empty extraction directory aged one minute past the cleanup cutoff.
    fn create_stale_copy(path: &Path, now: SystemTime) {
        fs::create_dir(path).unwrap();
        File::open(path)
            .unwrap()
            .set_times(FileTimes::new().set_modified(now - Duration::from_mins(11)))
            .unwrap();
    }

    /// Deletes only a stale unused copy and keeps all copies when a live process is unreadable.
    #[test]
    fn sweep_keeps_fresh_live_unexpected_and_unverifiable_copies() {
        let scratch = tempfile::tempdir().unwrap();
        let uid = rustix::process::geteuid().as_raw();
        let now = SystemTime::now();
        let cache = scratch.path().join("app-cache");
        let version = cache.join("appimage/0.2.0");
        fs::create_dir_all(&version).unwrap();
        let backup = cache.join("appimage/backup");
        fs::create_dir(&backup).unwrap();
        let unrelated = backup.join("daemon-other1");
        create_stale_copy(&unrelated, now);
        let stale = version.join("daemon-stale1");
        let live = version.join("daemon-lived1");
        let fresh = version.join("daemon-fresh1");
        let other = version.join("daemon-too-long");
        let alias = version.join("daemon-alias1");
        create_stale_copy(&stale, now);
        create_stale_copy(&live, now);
        create_stale_copy(&other, now);
        fs::create_dir(&fresh).unwrap();
        symlink(&other, &alias).unwrap();
        let proc = scratch.path().join("proc");
        let pid = proc.join("123");
        fs::create_dir_all(&pid).unwrap();
        fs::write(
            pid.join("status"),
            format!("State:\tS (sleeping)\nUid:\t{uid}\t{uid}\t{uid}\t{uid}\n"),
        )
        .unwrap();
        symlink("/usr/bin/bash", pid.join("exe")).unwrap();
        assert!(sweep_at(&cache, &proc, uid, now).is_err());
        assert!(stale.is_dir());
        symlink(live.join("work"), pid.join("cwd")).unwrap();
        sweep_at(&cache, &proc, uid, now).unwrap();
        assert!(!stale.exists());
        assert!(live.is_dir());
        assert!(fresh.is_dir());
        assert!(other.is_dir());
        assert!(alias.is_symlink());
        assert!(unrelated.is_dir());
    }
}
