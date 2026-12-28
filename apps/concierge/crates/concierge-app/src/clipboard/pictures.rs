//! Pasted pictures, kept as files in the user's cache directory until their
//! message takes them. The daemon copies an Attachment into the Task's
//! Scratch when the message goes, so the file here is only needed until
//! then; ones older than [`KEPT_FOR`] go when the app starts and at each
//! paste after, unless a draft holds one. On macOS the Share extension puts
//! what it was given without a lasting file here too, and each Share clears
//! old ones as a paste does (ADR 0292).

use std::fs::{self, DirBuilder, OpenOptions};
use std::io::{self, Write as _};
use std::os::unix::fs::{DirBuilderExt as _, OpenOptionsExt as _};
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

use chrono::{DateTime, Local};
use gpui::Image;

/// The directory under the user's cache directory that holds pasted
/// pictures.
const PASTED: &str = "concierge/pasted";

/// How long a pasted picture is kept.
const KEPT_FOR: Duration = Duration::from_hours(24);

/// How many pictures pasted within one second get names of their own.
const MAX_SAME_SECOND: u32 = 100;

/// `$XDG_CACHE_HOME/concierge/pasted`, or `~/.cache/concierge/pasted`.
/// `None` when there is no cache directory to be found.
pub(super) fn directory() -> Option<PathBuf> {
    Some(dirs::cache_dir()?.join(PASTED))
}

/// Writes `image` into `directory` as a file of its own, named for `now`, when
/// it was pasted, readable by the user alone, and returns its path.
///
/// # Errors
///
/// What making the folder or writing the file failed with.
pub(super) fn keep(directory: &Path, image: &Image, now: DateTime<Local>) -> io::Result<PathBuf> {
    DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(directory)?;
    let stem = format!("pasted-image-{}", now.format("%Y-%m-%d-%H%M%S"));
    let extension = image.format.extension();
    for count in 1..=MAX_SAME_SECOND {
        let path = directory.join(if count == 1 {
            format!("{stem}.{extension}")
        } else {
            format!("{stem}-{count}.{extension}")
        });
        let mut file = match OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(0o600)
            .open(&path)
        {
            Ok(file) => file,
            Err(error) if error.kind() == io::ErrorKind::AlreadyExists => continue,
            Err(error) => return Err(error),
        };
        return match file.write_all(image.bytes()) {
            Ok(()) => Ok(path),
            Err(error) => {
                remove(&path);
                Err(error)
            }
        };
    }
    Err(io::Error::new(
        io::ErrorKind::AlreadyExists,
        "too many pictures were pasted at once",
    ))
}

/// Removes the pictures pasted more than [`KEPT_FOR`] before `now`, but
/// not one in `held`, the files the drafts hold.
pub(super) fn prune(directory: &Path, now: SystemTime, held: &[PathBuf]) {
    let Ok(entries) = fs::read_dir(directory) else {
        return;
    };
    for entry in entries.flatten() {
        // Not following a link: only files of the directory's own go.
        let Ok(metadata) = entry.metadata() else {
            continue;
        };
        let old = metadata
            .modified()
            .ok()
            .and_then(|modified| now.duration_since(modified).ok())
            .is_some_and(|age| age > KEPT_FOR);
        let path = entry.path();
        if metadata.is_file() && old && !held.contains(&path) {
            remove(&path);
        }
    }
}

fn remove(path: &Path) {
    if let Err(error) = fs::remove_file(path) {
        tracing::debug!(%error, path = %path.display(), "couldn't remove a pasted picture");
    }
}

#[cfg(test)]
mod tests {
    use std::fs::File;
    use std::os::unix::fs::PermissionsExt as _;

    use chrono::TimeZone as _;
    use gpui::ImageFormat;

    use super::*;

    fn pasted_at_noon() -> DateTime<Local> {
        Local.with_ymd_and_hms(2026, 10, 10, 12, 0, 5).unwrap()
    }

    #[test]
    fn a_picture_is_kept_for_the_user_alone_under_the_time_it_was_pasted() {
        let cache = tempfile::tempdir().unwrap();
        let pasted = cache.path().join("concierge/pasted");
        let image = Image::from_bytes(ImageFormat::Png, b"png bytes".to_vec());

        let path = keep(&pasted, &image, pasted_at_noon()).unwrap();

        assert_eq!(path, pasted.join("pasted-image-2026-10-10-120005.png"));
        assert_eq!(fs::read(&path).unwrap(), b"png bytes");
        let mode = |path: &Path| fs::metadata(path).unwrap().permissions().mode() & 0o777;
        assert_eq!(mode(&path), 0o600);
        assert_eq!(mode(&pasted), 0o700);
    }

    #[test]
    fn pictures_pasted_in_the_same_second_get_names_of_their_own() {
        let cache = tempfile::tempdir().unwrap();
        let jpeg = Image::from_bytes(ImageFormat::Jpeg, b"first".to_vec());
        let again = Image::from_bytes(ImageFormat::Jpeg, b"second".to_vec());

        let first = keep(cache.path(), &jpeg, pasted_at_noon()).unwrap();
        let second = keep(cache.path(), &again, pasted_at_noon()).unwrap();

        assert_eq!(
            first,
            cache.path().join("pasted-image-2026-10-10-120005.jpg")
        );
        assert_eq!(
            second,
            cache.path().join("pasted-image-2026-10-10-120005-2.jpg")
        );
        assert_eq!(fs::read(&first).unwrap(), b"first");
    }

    #[test]
    fn pictures_older_than_a_day_go_when_pruned_and_the_recent_ones_stay() {
        let cache = tempfile::tempdir().unwrap();
        let now: SystemTime = pasted_at_noon().into();
        let old = cache.path().join("pasted-image-old.png");
        let recent = cache.path().join("pasted-image-recent.png");
        for (path, age) in [(&old, KEPT_FOR * 2), (&recent, KEPT_FOR / 2)] {
            File::create(path).unwrap().set_modified(now - age).unwrap();
        }

        prune(cache.path(), now, &[]);

        assert!(!old.exists());
        assert!(recent.exists());
    }

    #[test]
    fn an_old_picture_a_draft_holds_isnt_pruned() {
        let cache = tempfile::tempdir().unwrap();
        let now: SystemTime = pasted_at_noon().into();
        let held = cache.path().join("pasted-image-held.png");
        let loose = cache.path().join("pasted-image-loose.png");
        for path in [&held, &loose] {
            File::create(path)
                .unwrap()
                .set_modified(now - KEPT_FOR * 2)
                .unwrap();
        }

        prune(cache.path(), now, std::slice::from_ref(&held));

        assert!(held.exists());
        assert!(!loose.exists());
    }

    #[test]
    fn a_picture_a_draft_still_holds_survives_a_later_paste() {
        let cache = tempfile::tempdir().unwrap();
        let now: SystemTime = pasted_at_noon().into();
        let held = cache.path().join("pasted-image-yesterday.png");
        File::create(&held)
            .unwrap()
            .set_modified(now - KEPT_FOR * 2)
            .unwrap();
        let image = Image::from_bytes(ImageFormat::Png, Vec::new());

        keep(cache.path(), &image, pasted_at_noon()).unwrap();

        assert!(held.exists());
    }
}
