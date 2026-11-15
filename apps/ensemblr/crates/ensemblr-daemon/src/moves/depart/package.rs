//! The package the source writes (ADR 0194): what goes in it, how big the
//! parts are, and the file itself.

use std::fs::File;
use std::io::{self, BufWriter};
use std::path::{Path, PathBuf};

use ensemblr_core::MoveId;

use crate::moves::pack::{Digest, Kind, PackError, Writer};
use crate::shared::Shared;
use crate::workspace_bundle::{self, Found};

/// What the dialog is told about the biggest parts.
const LARGEST: usize = 5;

/// What goes in one package.
pub(super) struct Parts {
    /// The Workspace bundle.
    pub(super) bundle: workspace_bundle::MoveBundle,
    /// The files of `.context/`.
    pub(super) context: Vec<Found>,
    /// The Sessions' transcripts.
    pub(super) transcripts: Vec<Found>,
    /// `state.json`.
    pub(super) state: Vec<u8>,
}

impl Parts {
    /// What the package will hold, in bytes, before its own framing.
    pub(super) fn size(&self) -> u64 {
        self.bundle.record.size
            + self.state.len() as u64
            + sum(&self.context)
            + sum(&self.transcripts)
    }

    /// The five biggest parts, by name and size: the bundle, each top
    /// folder of `.context/` and each Session's transcripts.
    pub(super) fn largest(&self) -> Vec<(String, u64)> {
        let mut parts = vec![("bundle".to_owned(), self.bundle.record.size)];
        parts.extend(grouped(&self.context, |name| {
            let top = name.split('/').next().unwrap_or(name);
            if top == name {
                ".context".to_owned()
            } else {
                format!(".context/{top}")
            }
        }));
        parts.extend(grouped(&self.transcripts, |name| {
            format!("transcripts/{}", name.split('/').next().unwrap_or(name))
        }));
        parts.sort_by(|one, two| two.1.cmp(&one.1).then_with(|| one.0.cmp(&two.0)));
        parts.truncate(LARGEST);
        parts
    }
}

/// The sizes of `files`, added up.
pub(super) fn sum(files: &[Found]) -> u64 {
    files.iter().map(|found| found.len).sum()
}

/// `files`' sizes added up by the group `group` names for each.
fn grouped(files: &[Found], group: impl Fn(&str) -> String) -> Vec<(String, u64)> {
    let mut groups: std::collections::BTreeMap<String, u64> = std::collections::BTreeMap::new();
    for found in files {
        *groups.entry(group(&found.name)).or_default() += found.len;
    }
    groups.into_iter().collect()
}

/// Where `mv`'s package is, in the data directory.
pub(super) fn path_of(shared: &Shared, mv: MoveId) -> PathBuf {
    directory(shared).join(format!("{mv}.pack"))
}

/// The directory the source's packages are in.
pub(super) fn directory(shared: &Shared) -> PathBuf {
    shared.config.places.data_dir.join("moves").join("out")
}

/// Makes the directory, readable by the user alone, and deletes the
/// packages in it that none of `keep` names: leftovers of a daemon that
/// stopped in the middle of a Move.
pub(super) fn tidy(shared: &Shared, keep: &[PathBuf]) -> io::Result<()> {
    let directory = directory(shared);
    workspace_bundle::private_directory(&directory)?;
    for entry in std::fs::read_dir(&directory)?.flatten() {
        let path = entry.path();
        if path
            .extension()
            .is_some_and(|extension| extension == "pack")
            && !keep.contains(&path)
            && let Err(error) = std::fs::remove_file(&path)
        {
            tracing::warn!(%error, path = %path.display(), "couldn't delete an old Move package");
        }
    }
    Ok(())
}

/// Writes `parts` as a package at `path`, a new file: the bundle, `.context/`'s
/// files, the transcripts and `state.json`. Answers its size and hash; the
/// file is deleted when it can't be written whole. Blocks.
pub(super) fn write(path: &Path, parts: &Parts) -> Result<Digest, PackError> {
    let result = write_into(path, parts);
    if result.is_err() {
        // Gone already, or a leftover the next Prepare deletes.
        let _ = std::fs::remove_file(path);
    }
    result
}

fn write_into(path: &Path, parts: &Parts) -> Result<Digest, PackError> {
    let file = workspace_bundle::create_private(path)?;
    let mut writer = Writer::new(BufWriter::new(file))?;
    let bundle = &parts.bundle;
    writer.add(
        Kind::Bundle,
        "bundle",
        0o600,
        bundle.record.size,
        &mut File::open(&bundle.file)?,
    )?;
    for (kind, files) in [
        (Kind::Context, &parts.context),
        (Kind::Transcript, &parts.transcripts),
    ] {
        for found in files {
            writer.add(
                kind,
                &found.name,
                found.mode,
                found.len,
                &mut File::open(&found.path)?,
            )?;
        }
    }
    writer.add_bytes(Kind::State, "state.json", 0o600, &parts.state)?;
    let (out, digest) = writer.finish()?;
    out.into_inner()
        .map_err(io::IntoInnerError::into_error)?
        .sync_all()?;
    Ok(digest)
}
