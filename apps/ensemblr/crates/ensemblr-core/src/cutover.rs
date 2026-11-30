//! Pure facts and decisions for the one-time Release cutover (ADR 0127).
//!
//! The daemon's scanner will build these values in a later Step.  This
//! module only validates names, canonicalizes their order and fingerprints
//! a plan; it performs no I/O.

use std::fmt;
use std::path::{Component, Path};
use std::str::FromStr;

use serde::{Deserialize, Serialize};
use sha2::{Digest as _, Sha256};

use crate::HarnessId;

/// Separates this fingerprint from every other SHA-256 use.
const FINGERPRINT_DOMAIN: &[u8] = b"ensemblr-cutover-plan-v4\0";

/// A UTF-8 absolute path with no lexical parent traversal.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(transparent)]
pub struct CutoverPath(String);

impl CutoverPath {
    /// Validates `path` without reading it or converting it lossily.
    ///
    /// # Errors
    ///
    /// A typed [`CutoverPathProblem`] when the path cannot safely enter a
    /// plan.
    pub fn from_path(path: &Path) -> Result<Self, CutoverPathProblem> {
        if !path.is_absolute() {
            return Err(CutoverPathProblem::Relative);
        }
        if path
            .components()
            .any(|component| component == Component::ParentDir)
        {
            return Err(CutoverPathProblem::ParentTraversal);
        }
        path.to_str()
            .map(|text| Self(text.to_owned()))
            .ok_or(CutoverPathProblem::NonUtf8)
    }

    /// The validated path text.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl<'de> Deserialize<'de> for CutoverPath {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let text = String::deserialize(deserializer)?;
        Self::from_path(Path::new(&text)).map_err(serde::de::Error::custom)
    }
}

/// Why a source path cannot safely enter the cutover plan.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, thiserror::Error,
)]
#[serde(rename_all = "snake_case")]
pub enum CutoverPathProblem {
    /// It is not absolute.
    #[error("the path is relative")]
    Relative,
    /// It includes a lexical `..` component.
    #[error("the path includes parent traversal")]
    ParentTraversal,
    /// Its original bytes are not UTF-8.
    #[error("the path is not UTF-8")]
    NonUtf8,
    /// A required container is a symbolic link.
    #[error("the path is a symbolic link")]
    Symlink,
    /// A required container is not a directory.
    #[error("the path is not a directory")]
    NotDirectory,
    /// A required container resolves outside its root.
    #[error("the path resolves outside its root")]
    EscapesRoot,
}

/// A SHA-256 digest of the legacy config bytes.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ConfigDigest([u8; 32]);

impl ConfigDigest {
    /// Hashes the config bytes exactly as read.
    #[must_use]
    pub fn of(bytes: &[u8]) -> Self {
        Self(Sha256::digest(bytes).into())
    }
}

/// The SHA-256 identity of a complete canonical cutover plan.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct CutoverFingerprint([u8; 32]);

impl CutoverFingerprint {
    /// Its raw bytes.
    #[must_use]
    pub const fn as_bytes(&self) -> &[u8; 32] {
        &self.0
    }
}

/// Text that is not a 32-byte lowercase or uppercase hexadecimal digest.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[error("not a SHA-256 digest: expected 64 hexadecimal digits")]
pub struct InvalidCutoverDigest;

macro_rules! digest_text {
    ($name:ty) => {
        impl fmt::Display for $name {
            fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
                self.0
                    .iter()
                    .try_for_each(|byte| write!(formatter, "{byte:02x}"))
            }
        }

        impl fmt::Debug for $name {
            fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
                write!(formatter, "{}({self})", stringify!($name))
            }
        }

        impl FromStr for $name {
            type Err = InvalidCutoverDigest;

            fn from_str(text: &str) -> Result<Self, Self::Err> {
                let digits = text.as_bytes();
                if digits.len() != 64 {
                    return Err(InvalidCutoverDigest);
                }
                let mut bytes = [0; 32];
                for (index, byte) in bytes.iter_mut().enumerate() {
                    let start = index * 2;
                    let pair = digits.get(start..start + 2).ok_or(InvalidCutoverDigest)?;
                    let pair = std::str::from_utf8(pair).map_err(|_| InvalidCutoverDigest)?;
                    *byte = u8::from_str_radix(pair, 16).map_err(|_| InvalidCutoverDigest)?;
                }
                Ok(Self(bytes))
            }
        }

        impl Serialize for $name {
            fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
                serializer.collect_str(self)
            }
        }

        impl<'de> Deserialize<'de> for $name {
            fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
                String::deserialize(deserializer)?
                    .parse()
                    .map_err(serde::de::Error::custom)
            }
        }
    };
}

digest_text!(ConfigDigest);
digest_text!(CutoverFingerprint);

/// What the scanner decided for one discovered item.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(tag = "verdict", rename_all = "snake_case")]
pub enum CutoverVerdict {
    /// Apply will adopt it.
    Adopt,
    /// Release already has the same canonical item.
    AlreadyPresent,
    /// Apply will leave it in the source installation.
    Skip {
        /// The stable reason code and its facts.
        reason: CutoverSkipReason,
    },
}

/// Why a discovered item stays in the source installation.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(tag = "reason", rename_all = "snake_case")]
pub enum CutoverSkipReason {
    /// Its source path cannot safely enter a plan.
    UnsafePath {
        /// What was unsafe, without a lossy copy of the path.
        problem: CutoverPathProblem,
    },
    /// The path vanished during the scan.
    Missing,
    /// A required path is not a directory.
    NotDirectory,
    /// No supported Git repository was found.
    NotRepository,
    /// A linked worktree does not have coherent Git metadata.
    BrokenWorktree,
    /// Release already owns this branch elsewhere.
    BranchCollision,
    /// Release already owns this Harness Session id elsewhere.
    SessionCollision,
    /// The legacy config could not be interpreted safely.
    MalformedConfig,
}

/// The source and destination places involved in this plan.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct CutoverPlaces {
    /// The legacy Release root.
    pub source_root: CutoverPath,
    /// The legacy Release config directory.
    pub source_config: CutoverPath,
    /// The new Release root.
    pub destination_root: CutoverPath,
    /// The new Release config directory.
    pub destination_config: CutoverPath,
    /// The new Release data directory.
    pub destination_data: CutoverPath,
}

/// Canonical facts about one discovered Project.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct CutoverProject {
    /// Stable name used by the legacy config.
    pub name: String,
    /// Current checkout.
    pub source: CutoverPath,
    /// Planned Release checkout.
    pub destination: CutoverPath,
    /// GitHub `owner/name`, when known.
    pub remote: Option<String>,
    /// Checked-out branch, when HEAD names one.
    pub branch: Option<String>,
    /// Current HEAD object id, when the repository has one.
    pub head: Option<String>,
    /// Git common directory, important for linked worktrees.
    pub common_dir: CutoverPath,
    /// What apply will do.
    pub verdict: CutoverVerdict,
}

/// Canonical facts about one discovered Workspace.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct CutoverWorkspace {
    /// Its legacy Project name.
    pub project: String,
    /// Its legacy Workspace name.
    pub name: String,
    /// Current worktree.
    pub source: CutoverPath,
    /// Planned Release worktree.
    pub destination: CutoverPath,
    /// Checked-out branch.
    pub branch: String,
    /// Current HEAD object id.
    pub head: String,
    /// Git common directory shared with its Project.
    pub common_dir: CutoverPath,
    /// What apply will do.
    pub verdict: CutoverVerdict,
}

/// Canonical facts about one discovered Harness Session.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct CutoverSession {
    /// Project name.
    pub project: String,
    /// Workspace name.
    pub workspace: String,
    /// The Harness that owns the conversation.
    pub harness: HarnessId,
    /// The Harness's exact conversation id.
    pub harness_session: String,
    /// What apply will do.
    pub verdict: CutoverVerdict,
}

/// A source entry the scanner could not represent as Project, Workspace or
/// Session facts.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct CutoverSkip {
    /// Stable source-relative label when one can be read safely.
    pub item: Option<String>,
    /// Why it stays behind.
    pub reason: CutoverSkipReason,
}

/// A kind of legacy state this cutover intentionally does not migrate.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum NotMigratedKind {
    /// Board columns and ordering.
    Board,
    /// Pinned Workspace state.
    Pins,
    /// Open chat tabs and their order.
    ChatTabs,
    /// Window and other UI preferences.
    UiPreferences,
}

/// Counted legacy state left behind by design.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct CutoverNotMigrated {
    /// Its stable category.
    pub kind: NotMigratedKind,
    /// How many source entries were observed, or `None` when the legacy
    /// format cannot count this category without reading its database.
    pub count: Option<u64>,
}

/// The disposition of legacy config keys, identified by JSON Pointer.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct CutoverConfig {
    /// Both apps use the same config file, so its settings already apply.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub shared: bool,
    /// Keys copied into the destination.
    pub imported: Vec<CutoverConfigImport>,
    /// Keys already set in the destination.
    pub kept: Vec<String>,
    /// Keys excluded from the transfer, with their reasons.
    pub skipped: Vec<CutoverConfigSkip>,
    /// Destination bytes at review time, when the files differ.
    pub destination_digest: Option<ConfigDigest>,
}

/// One imported value shown during review.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CutoverConfigImport {
    /// JSON Pointer to the inserted value.
    pub pointer: String,
    /// Exact JSON to insert, with secrets redacted for review.
    pub value: serde_json::Value,
}

/// One source entry excluded from the transfer.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct CutoverConfigSkip {
    /// JSON Pointer to the excluded entry.
    pub pointer: String,
    /// Why the entry was excluded.
    pub reason: CutoverConfigSkipReason,
}

/// Why cutover skips a config entry.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CutoverConfigSkipReason {
    /// Managed values and locks require separate setup in Release.
    Managed,
    /// The current config schema rejects the entry.
    Invalid,
    /// The entry would change an explicit or locked destination setting.
    Conflict,
}

/// The device and inode of the reviewed directory.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct CutoverRootIdentity {
    /// Filesystem device number.
    pub device: u64,
    /// Directory inode on that device.
    pub inode: u64,
}

/// Everything observed during one scan, before apply performs any writes.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CutoverFacts {
    /// Source and destination roots.
    pub places: CutoverPlaces,
    /// Identity captured before scanning the confirmed root.
    pub root_identity: CutoverRootIdentity,
    /// Digest of the source config bytes.
    pub config_digest: ConfigDigest,
    /// The reviewed changes to config.json.
    pub config: CutoverConfig,
    /// Discovered Projects.
    pub projects: Vec<CutoverProject>,
    /// Discovered Workspaces.
    pub workspaces: Vec<CutoverWorkspace>,
    /// Discovered Harness Sessions.
    pub sessions: Vec<CutoverSession>,
    /// Entries which cannot be adopted.
    pub skips: Vec<CutoverSkip>,
    /// State intentionally outside cutover's scope.
    pub not_migrated: Vec<CutoverNotMigrated>,
}

/// A canonical plan and the fingerprint apply must present back unchanged.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct CutoverPlan {
    /// Canonically ordered scan facts.
    pub facts: CutoverFacts,
    /// SHA-256 over those facts and the domain separator.
    pub fingerprint: CutoverFingerprint,
}

#[derive(Deserialize)]
struct CutoverPlanWire {
    facts: CutoverFacts,
    fingerprint: CutoverFingerprint,
}

impl<'de> Deserialize<'de> for CutoverPlan {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let wire = CutoverPlanWire::deserialize(deserializer)?;
        let canonical = Self::from_facts(wire.facts.clone()).map_err(serde::de::Error::custom)?;
        if canonical.facts != wire.facts {
            return Err(serde::de::Error::custom(
                "cutover plan facts are not in canonical order",
            ));
        }
        if canonical.fingerprint != wire.fingerprint {
            return Err(serde::de::Error::custom(
                "cutover plan fingerprint does not match its facts",
            ));
        }
        Ok(canonical)
    }
}

/// Why a plan could not be fingerprinted.
#[derive(Debug, thiserror::Error)]
pub enum CutoverPlanError {
    /// Canonical facts unexpectedly failed JSON encoding.
    #[error("couldn't encode the canonical cutover facts")]
    Encoding(#[source] serde_json::Error),
}

impl CutoverPlan {
    /// Canonicalizes and fingerprints `facts`.
    ///
    /// # Errors
    ///
    /// [`CutoverPlanError::Encoding`] if the serializable facts cannot be
    /// encoded.
    pub fn from_facts(mut facts: CutoverFacts) -> Result<Self, CutoverPlanError> {
        for entry in &mut facts.config.imported {
            entry.value.sort_all_objects();
        }
        facts
            .config
            .imported
            .sort_unstable_by(|a, b| a.pointer.cmp(&b.pointer));
        facts.config.kept.sort_unstable();
        facts.config.skipped.sort_unstable();
        facts.projects.sort_unstable();
        facts.workspaces.sort_unstable();
        facts.sessions.sort_unstable();
        facts.skips.sort_unstable();
        facts.not_migrated.sort_unstable();
        let encoded = serde_json::to_vec(&facts).map_err(CutoverPlanError::Encoding)?;
        let mut hash = Sha256::new();
        hash.update(FINGERPRINT_DOMAIN);
        hash.update(encoded);
        Ok(Self {
            facts,
            fingerprint: CutoverFingerprint(hash.finalize().into()),
        })
    }
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use super::{
        ConfigDigest, CutoverFacts, CutoverNotMigrated, CutoverPath, CutoverPathProblem,
        CutoverPlaces, CutoverPlan, CutoverProject, CutoverSession, CutoverSkip, CutoverSkipReason,
        CutoverVerdict, CutoverWorkspace, NotMigratedKind,
    };
    use crate::HarnessId;

    fn path(text: &str) -> CutoverPath {
        CutoverPath::from_path(Path::new(text)).unwrap()
    }

    fn facts() -> CutoverFacts {
        CutoverFacts {
            places: CutoverPlaces {
                source_root: path("/home/u/Ensemblr"),
                source_config: path("/home/u/.config/ensemblr"),
                destination_root: path("/srv/ensemblr"),
                destination_config: path("/etc/ensemblr"),
                destination_data: path("/var/lib/ensemblr"),
            },
            root_identity: super::CutoverRootIdentity::default(),
            config_digest: ConfigDigest::of(b"{}"),
            config: super::CutoverConfig::default(),
            projects: vec![
                CutoverProject {
                    name: "zeta".to_owned(),
                    source: path("/home/u/Ensemblr/repos/zeta"),
                    destination: path("/srv/ensemblr/repos/zeta"),
                    remote: Some("owner/zeta".to_owned()),
                    branch: Some("main".to_owned()),
                    head: Some("aaaaaaaa".to_owned()),
                    common_dir: path("/home/u/Ensemblr/repos/zeta/.git"),
                    verdict: CutoverVerdict::Adopt,
                },
                CutoverProject {
                    name: "alpha".to_owned(),
                    source: path("/home/u/Ensemblr/repos/alpha"),
                    destination: path("/srv/ensemblr/repos/alpha"),
                    remote: None,
                    branch: None,
                    head: Some("bbbbbbbb".to_owned()),
                    common_dir: path("/git/alpha"),
                    verdict: CutoverVerdict::AlreadyPresent,
                },
            ],
            workspaces: vec![
                CutoverWorkspace {
                    project: "zeta".to_owned(),
                    name: "second".to_owned(),
                    source: path("/home/u/Ensemblr/workspaces/zeta/second"),
                    destination: path("/srv/ensemblr/workspaces/zeta/second"),
                    branch: "user/second".to_owned(),
                    head: "cccccccc".to_owned(),
                    common_dir: path("/home/u/Ensemblr/repos/zeta/.git"),
                    verdict: CutoverVerdict::Adopt,
                },
                CutoverWorkspace {
                    project: "alpha".to_owned(),
                    name: "first".to_owned(),
                    source: path("/home/u/Ensemblr/workspaces/alpha/first"),
                    destination: path("/srv/ensemblr/workspaces/alpha/first"),
                    branch: "user/first".to_owned(),
                    head: "dddddddd".to_owned(),
                    common_dir: path("/git/alpha"),
                    verdict: CutoverVerdict::AlreadyPresent,
                },
            ],
            sessions: vec![
                CutoverSession {
                    project: "zeta".to_owned(),
                    workspace: "second".to_owned(),
                    harness: HarnessId::Codex,
                    harness_session: "codex-session".to_owned(),
                    verdict: CutoverVerdict::Adopt,
                },
                CutoverSession {
                    project: "alpha".to_owned(),
                    workspace: "first".to_owned(),
                    harness: HarnessId::ClaudeCode,
                    harness_session: "claude-session".to_owned(),
                    verdict: CutoverVerdict::AlreadyPresent,
                },
            ],
            skips: vec![
                CutoverSkip {
                    item: Some("z".to_owned()),
                    reason: CutoverSkipReason::Missing,
                },
                CutoverSkip {
                    item: Some("a".to_owned()),
                    reason: CutoverSkipReason::NotRepository,
                },
            ],
            not_migrated: vec![
                CutoverNotMigrated {
                    kind: NotMigratedKind::Pins,
                    count: Some(2),
                },
                CutoverNotMigrated {
                    kind: NotMigratedKind::Board,
                    count: Some(1),
                },
            ],
        }
    }

    #[test]
    fn unsafe_paths_are_typed_and_never_lossily_copied() {
        assert_eq!(
            CutoverPath::from_path(Path::new("relative")),
            Err(CutoverPathProblem::Relative)
        );
        assert_eq!(
            CutoverPath::from_path(Path::new("/safe/../escape")),
            Err(CutoverPathProblem::ParentTraversal)
        );
        #[cfg(unix)]
        {
            use std::ffi::OsString;
            use std::os::unix::ffi::OsStringExt as _;
            use std::path::PathBuf;

            let non_utf8 = PathBuf::from(OsString::from_vec(b"/source/\xff".to_vec()));
            assert_eq!(
                CutoverPath::from_path(&non_utf8),
                Err(CutoverPathProblem::NonUtf8)
            );
        }
    }

    /// The canonical v4 fingerprint is stable across scan ordering.
    #[test]
    fn fingerprint_is_stable_independent_of_enumeration_order() {
        let one = CutoverPlan::from_facts(facts()).unwrap();
        let mut reordered = facts();
        reordered.projects.reverse();
        reordered.workspaces.reverse();
        reordered.sessions.reverse();
        reordered.skips.reverse();
        reordered.not_migrated.reverse();
        let two = CutoverPlan::from_facts(reordered).unwrap();

        assert_eq!(one, two);
        assert_eq!(
            one.fingerprint.to_string(),
            "786182be2a355fb49512fc14b75f4fc89fa498b2af8d10956ee202499df35505"
        );
    }

    /// Config object key order cannot change the fingerprint across builds.
    #[test]
    fn imported_objects_have_canonical_key_order() {
        let fingerprint = |json| {
            let mut facts = facts();
            facts.config.imported.push(super::CutoverConfigImport {
                pointer: "/repositoryRules".to_owned(),
                value: serde_json::from_str(json).unwrap(),
            });
            CutoverPlan::from_facts(facts).unwrap().fingerprint
        };
        assert_eq!(
            fingerprint(r#"[{"match":{"remote":"origin","name":"example"},"settings":{}}]"#),
            fingerprint(r#"[{"settings":{},"match":{"name":"example","remote":"origin"}}]"#),
        );
    }

    /// A reviewed root, config decision or Git fact changes the fingerprint.
    #[test]
    fn every_cutover_fact_category_changes_the_fingerprint() {
        let original = CutoverPlan::from_facts(facts()).unwrap().fingerprint;
        let fingerprint = |facts| CutoverPlan::from_facts(facts).unwrap().fingerprint;

        let mut changed = facts();
        changed.config_digest = ConfigDigest::of(b"changed");
        assert_ne!(fingerprint(changed), original);

        let mut changed = facts();
        changed.config.imported.push(super::CutoverConfigImport {
            pointer: "/app/general/language".to_owned(),
            value: serde_json::json!("en"),
        });
        assert_ne!(fingerprint(changed), original);

        let mut changed = facts();
        changed.config.kept.push("/app/general/language".to_owned());
        assert_ne!(fingerprint(changed), original);

        let mut changed = facts();
        changed.config.skipped.push(super::CutoverConfigSkip {
            pointer: "/app/general/language".to_owned(),
            reason: super::CutoverConfigSkipReason::Invalid,
        });
        assert_ne!(fingerprint(changed), original);

        let mut changed = facts();
        changed.config.destination_digest = Some(ConfigDigest::of(b"existing Rust settings"));
        assert_ne!(fingerprint(changed), original);

        let mut changed = facts();
        changed.config.shared = true;
        assert_ne!(fingerprint(changed), original);

        let mut changed = facts();
        changed.places.source_root = path("/different/confirmed/root");
        assert_ne!(fingerprint(changed), original);

        let mut changed = facts();
        changed.projects[0].branch = Some("changed-branch".to_owned());
        assert_ne!(fingerprint(changed), original);

        let mut changed = facts();
        changed.projects[0].head = Some("changed-head".to_owned());
        assert_ne!(fingerprint(changed), original);

        let mut changed = facts();
        changed.projects[0].common_dir = path("/git/changed-project");
        assert_ne!(fingerprint(changed), original);

        let mut changed = facts();
        changed.workspaces[0].branch = "changed-workspace-branch".to_owned();
        assert_ne!(fingerprint(changed), original);

        let mut changed = facts();
        changed.workspaces[0].head = "changed-workspace-head".to_owned();
        assert_ne!(fingerprint(changed), original);

        let mut changed = facts();
        changed.workspaces[0].common_dir = path("/git/changed-workspace");
        assert_ne!(fingerprint(changed), original);

        let mut changed = facts();
        changed.sessions[0].harness_session = "changed-session".to_owned();
        assert_ne!(fingerprint(changed), original);

        let mut changed = facts();
        changed.skips[0].reason = CutoverSkipReason::MalformedConfig;
        assert_ne!(fingerprint(changed), original);

        let mut changed = facts();
        changed.not_migrated[0].count = Some(
            changed.not_migrated[0]
                .count
                .unwrap_or_default()
                .saturating_add(1),
        );
        assert_ne!(fingerprint(changed), original);
    }

    #[test]
    fn deserialization_cannot_bypass_path_or_plan_invariants() {
        assert!(serde_json::from_str::<CutoverPath>(r#""relative""#).is_err());
        assert!(serde_json::from_str::<CutoverPath>(r#""/safe/../escape""#).is_err());

        let plan = CutoverPlan::from_facts(facts()).unwrap();
        let mut unsorted = serde_json::to_value(&plan).unwrap();
        for field in [
            "projects",
            "workspaces",
            "sessions",
            "skips",
            "not_migrated",
        ] {
            unsorted["facts"][field].as_array_mut().unwrap().reverse();
        }
        assert!(serde_json::from_value::<CutoverPlan>(unsorted).is_err());

        let mut unrelated = serde_json::to_value(&plan).unwrap();
        unrelated["fingerprint"] = serde_json::Value::String("0".repeat(64));
        assert!(serde_json::from_value::<CutoverPlan>(unrelated).is_err());
    }

    #[test]
    fn fingerprints_round_trip_as_exact_hex() {
        let fingerprint = CutoverPlan::from_facts(facts()).unwrap().fingerprint;
        assert_eq!(fingerprint.to_string().parse(), Ok(fingerprint));
        assert!("not-a-digest".parse::<super::CutoverFingerprint>().is_err());
    }
}
