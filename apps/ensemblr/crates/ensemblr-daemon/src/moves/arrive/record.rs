//! The Workspace bundle's record, as the target needs it to apply the bundle:
//! the one `state.json` carries when the source set it, else read back from
//! the bundle's own header (ADR 0194). A bundle says which refs it holds and
//! what it builds on; the Owned branch's tip is the WIP commit's parent,
//! since the WIP commit is made on `head`.

use std::fs::File;
use std::io::{BufRead as _, BufReader, Read as _};
use std::path::Path;

use ensemblr_core::bundle::{BundleRecord, BundledRef, GitOid, REF_ROOT};
use ensemblr_core::{BranchName, WorkspaceId};
use ensemblr_protocol::MoveFailure;

use super::failed;

/// How much of a bundle's start its header may take.
const HEADER_MOST: u64 = 16 * 1024 * 1024;

/// What a bundle's header says.
#[derive(Debug, Default, PartialEq, Eq)]
pub(super) struct Header {
    /// The commits it builds on, which the clone must have.
    pub(super) prerequisites: Vec<GitOid>,
    /// The refs it holds, with their tips.
    pub(super) refs: Vec<(String, GitOid)>,
}

/// Reads the header of the bundle at `path`: its `-<oid>` lines, then its
/// `<oid> <ref>` lines, up to the blank line that starts the pack.
///
/// # Errors
///
/// `Failed` for a file that isn't a bundle or whose header doesn't end.
pub(super) fn read_header(path: &Path) -> Result<Header, MoveFailure> {
    let file = File::open(path).map_err(|error| {
        tracing::warn!(%error, path = %path.display(), "couldn't open a bundle");
        failed("couldn't open the bundle")
    })?;
    let mut reader = BufReader::new(file.take(HEADER_MOST));
    let mut line = String::new();
    let read = |reader: &mut BufReader<_>, line: &mut String| {
        line.clear();
        reader
            .read_line(line)
            .map_err(|_| failed("the bundle's header doesn't read"))
    };
    read(&mut reader, &mut line)?;
    if !matches!(line.as_str(), "# v2 git bundle\n" | "# v3 git bundle\n") {
        return Err(failed("the file isn't a git bundle"));
    }
    let mut header = Header::default();
    loop {
        if read(&mut reader, &mut line)? == 0 {
            return Err(failed("the bundle's header doesn't end"));
        }
        let text = line.trim_end_matches('\n');
        if text.is_empty() {
            return Ok(header);
        }
        if text.starts_with('@') {
            continue;
        }
        let oid_of = |oid: &str| {
            GitOid::parse(oid).map_err(|_| failed("the bundle's header holds an id that isn't one"))
        };
        match text.strip_prefix('-') {
            Some(rest) => header
                .prerequisites
                .push(oid_of(rest.split(' ').next().unwrap_or_default())?),
            None => {
                if let Some((oid, name)) = text.split_once(' ') {
                    header.refs.push((name.to_owned(), oid_of(oid)?));
                }
            }
        }
    }
}

/// Whether `name` is a ref a part of `workspace` carries besides its branch
/// and WIP: its checkpoints, or its archive ref.
fn carried(workspace: WorkspaceId, name: &str) -> bool {
    name.starts_with(&format!("{REF_ROOT}checkpoints/{workspace}/"))
        || name == format!("{REF_ROOT}archived/{workspace}")
}

/// The record for the bundle `header` describes, given the WIP commit's parent
/// `head`, which only git can say once the bundle's objects are in the clone.
/// `workspace` picks the header's refs, `branch` is the record's Owned branch and
/// `size` the bundle's length in bytes. Returns the record, part 0 of its chain.
///
/// # Errors
///
/// `Failed` when the header holds no WIP ref for `workspace`.
pub(super) fn from_header(
    header: Header,
    (workspace, branch): (WorkspaceId, &BranchName),
    head: GitOid,
    size: u64,
) -> Result<BundleRecord, MoveFailure> {
    let wip_name = format!("{REF_ROOT}wip/{workspace}");
    let wip = header
        .refs
        .iter()
        .find(|(name, _)| *name == wip_name)
        .map(|(_, tip)| tip.clone())
        .ok_or_else(|| failed("the bundle holds no WIP commit"))?;
    let refs = header
        .refs
        .into_iter()
        .filter(|(name, _)| carried(workspace, name))
        .map(|(name, tip)| BundledRef { name, tip })
        .collect();
    Ok(BundleRecord {
        part: 0,
        head,
        branch: branch.clone(),
        base: None,
        wip,
        prerequisites: header.prerequisites,
        refs,
        chunks: [],
        size,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const A: &str = "1111111111111111111111111111111111111111";
    const B: &str = "2222222222222222222222222222222222222222";
    const C: &str = "3333333333333333333333333333333333333333";

    #[test]
    fn the_header_gives_what_a_bundle_builds_on_and_holds() {
        let directory = tempfile::tempdir().unwrap();
        let workspace = WorkspaceId::from_uuid(uuid::Uuid::now_v7());
        let path = directory.path().join("bundle");
        std::fs::write(
            &path,
            format!(
                "# v2 git bundle\n-{A} base\n{B} refs/ensemblr/wip/{workspace}\n{C} refs/ensemblr/checkpoints/{workspace}/3\n{B} refs/heads/feature\n\nPACK"
            ),
        )
        .unwrap();
        let header = read_header(&path).unwrap();
        assert_eq!(header.prerequisites.len(), 1);
        assert_eq!(header.refs.len(), 3);
        let branch = BranchName::new("feature").unwrap();
        let record =
            from_header(header, (workspace, &branch), GitOid::parse(A).unwrap(), 9).unwrap();
        assert_eq!(record.wip.as_str(), B);
        assert_eq!(record.head.as_str(), A);
        assert_eq!(record.refs.len(), 1, "only the checkpoint is carried");
        assert_eq!(record.refs[0].tip.as_str(), C);
    }

    #[test]
    fn a_file_that_is_not_a_bundle_and_a_header_without_a_wip_are_refused() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("not");
        std::fs::write(&path, "hello\n").unwrap();
        assert!(read_header(&path).is_err());
        let workspace = WorkspaceId::from_uuid(uuid::Uuid::now_v7());
        let branch = BranchName::new("feature").unwrap();
        let none = from_header(
            Header::default(),
            (workspace, &branch),
            GitOid::parse(A).unwrap(),
            1,
        );
        assert!(none.is_err());
    }
}
