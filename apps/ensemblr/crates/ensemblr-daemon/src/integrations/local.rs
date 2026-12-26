//! Phase 14's local tables (frozen in step 0): what this Machine keeps
//! about its integrations and never syncs (ADR 0113). No column holds a
//! token or a secret's value: those are in `ensemblr-secrets`, under the
//! keys [`keys`] spells. [`LOCAL`] is the store's `LOCAL_V11`.
//!
//! - `linear_accounts`: one row per organization, its identity and when its
//!   access token expires (B).
//! - `linear_metadata`: each account's teams with their states, users,
//!   projects and labels, as JSON (B).
//! - `linear_issues`: the cache, one row per account and issue; `scopes` is
//!   a mask of [`SCOPE_UNSTARTED`] and its siblings, and a row whose mask
//!   reaches 0 is deleted; `detail_json` holds the description and
//!   comments once the issue was opened (B).
//! - `github_issues`: each Project's repository's unassigned open issues
//!   (C).
//! - `tracker_sources`: when each source last answered and how it last
//!   failed, by `linear:<account>` (B) or `github:<project>` (C).
//! - `tracker_dismissals`: issues dismissed from this Machine's Backlog,
//!   by `linear:<organization>` and issue id or `github:<owner/name>` and
//!   number (C).
//! - `infisical_accounts`: the Machine Identities, without their client
//!   secrets (A).
//! - `infisical_choices`: which Machine Identity resolves a Project's link
//!   on this Machine (A).
//! - `infisical_dismissed`: the Projects whose detected `.infisical.json`
//!   was removed here, with the project id it named (A).
//! - `infisical_approved` (the store's `LOCAL_V14`): the projects the user
//!   linked through Ensemblr, which a Workspace's worktree may name
//!   (ADR 0175).
//! - `secret_rows`: each Secret row's name, scope and length (A). A scope of
//!   `fleet_app` or `fleet_origin` holds rows the Fleet shares, filed under
//!   the app or a Project's normalised `origin`; `only_here` marks a row
//!   "Only on this Machine" (ADR 0259).
//! - `fleet_items` (ADR 0259): each shared account's and row's name and
//!   stamp, a tombstone's too, and each shared choice of Issue links', with the
//!   account's id on this Machine.
//! - `issue_links` (ADR 0278): the Linear teams and projects and the Kaneo
//!   projects picked for a repository, or that it follows its settings file;
//!   one row per repository and tracker.
//! - `integrations_meta`: by key; `secret_store = weak` once the user
//!   accepted the weaker file store (A).

/// The cache's scopes: a row's `scopes` is a mask of these.
pub(crate) const SCOPE_UNSTARTED: i64 = 1;
/// Started issues, synced while the picker searches.
pub(crate) const SCOPE_STARTED: i64 = 2;
/// The most recently updated in every state: the Issues view.
pub(crate) const SCOPE_WINDOW: i64 = 4;
/// A search's hits.
pub(crate) const SCOPE_SEARCH: i64 = 8;

/// The keys secrets are stored under in `ensemblr-secrets`.
pub(crate) mod keys {
    use ensemblr_core::integrations::{InfisicalAccountId, LinearAccountId, SecretScope};
    use ensemblr_secrets::Key;

    /// A Linear `account`'s access and refresh token, in one entry.
    pub(crate) fn linear_tokens(account: LinearAccountId) -> Key {
        Key::new(format!("linear:{account}:tokens"))
    }

    /// Where a Linear `account` had its access and its refresh token before
    /// they shared an entry.
    pub(crate) fn linear_apart(account: LinearAccountId) -> [Key; 2] {
        ["access", "refresh"].map(|token| Key::new(format!("linear:{account}:{token}")))
    }

    /// Every secret of a Linear account.
    pub(crate) fn linear_all(account: LinearAccountId) -> Key {
        Key::new(format!("linear:{account}:"))
    }

    /// A Machine Identity's client secret.
    pub(crate) fn infisical_client_secret(account: InfisicalAccountId) -> Key {
        Key::new(format!("infisical:{account}:client-secret"))
    }

    /// A Machine Identity's last good values for one scope: `scope` is the
    /// hex SHA-256 of `project_id\0environment\0path\0recursive`.
    pub(crate) fn infisical_fallback(account: InfisicalAccountId, scope: &str) -> Key {
        Key::new(format!("infisical:{account}:fallback:{scope}"))
    }

    /// Every secret of a Machine Identity.
    pub(crate) fn infisical_all(account: InfisicalAccountId) -> Key {
        Key::new(format!("infisical:{account}:"))
    }

    /// The value of a row the Fleet shares for the app.
    pub(crate) fn shared_app_row(name: &str) -> Key {
        Key::new(format!("env:fleet:app::{name}"))
    }

    /// The value of a row the Fleet shares for the Projects of `origin`.
    /// No variable's name holds a `:`, so the key splits one way.
    pub(crate) fn shared_origin_row(origin: &str, name: &str) -> Key {
        Key::new(format!("env:fleet:origin:{origin}:{name}"))
    }

    /// A Secret row's value.
    pub(crate) fn secret_row(scope: SecretScope, name: &str) -> Key {
        Key::new(match scope {
            SecretScope::App => format!("env:app::{name}"),
            SecretScope::Repository(project) => format!("env:repository:{project}:{name}"),
            SecretScope::Workspace(workspace) => format!("env:workspace:{workspace}:{name}"),
        })
    }
}

/// The tables, in one migration.
pub(crate) const LOCAL: &str = r"
CREATE TABLE linear_accounts (
    id TEXT PRIMARY KEY,
    organization_id TEXT NOT NULL UNIQUE,
    organization_name TEXT NOT NULL,
    url_key TEXT NOT NULL,
    viewer_id TEXT NOT NULL,
    viewer_name TEXT NOT NULL,
    access_expires_at INTEGER NOT NULL,
    state TEXT NOT NULL,
    added_at INTEGER NOT NULL
) STRICT;

CREATE TABLE linear_metadata (
    account TEXT PRIMARY KEY,
    json TEXT NOT NULL,
    fetched_at INTEGER NOT NULL
) STRICT;

CREATE TABLE linear_issues (
    account TEXT NOT NULL,
    id TEXT NOT NULL,
    identifier TEXT NOT NULL,
    team_id TEXT NOT NULL,
    team_key TEXT NOT NULL,
    title TEXT NOT NULL,
    state_id TEXT NOT NULL,
    state_type TEXT NOT NULL,
    priority INTEGER NOT NULL,
    assignee_id TEXT,
    assignee_name TEXT,
    project_name TEXT,
    url TEXT NOT NULL,
    branch_name TEXT,
    updated_at TEXT NOT NULL,
    scopes INTEGER NOT NULL,
    detail_json TEXT,
    detail_fetched_at INTEGER,
    PRIMARY KEY (account, id)
) STRICT;

CREATE INDEX linear_issues_identifier ON linear_issues (identifier);

CREATE TABLE github_issues (
    project TEXT NOT NULL,
    repo TEXT NOT NULL,
    number INTEGER NOT NULL,
    title TEXT NOT NULL,
    url TEXT NOT NULL,
    labels_json TEXT NOT NULL,
    author TEXT,
    updated_at TEXT NOT NULL,
    PRIMARY KEY (project, number)
) STRICT;

CREATE TABLE tracker_sources (
    source TEXT PRIMARY KEY,
    fetched_at INTEGER,
    failure TEXT,
    failure_since INTEGER
) STRICT;

CREATE TABLE tracker_dismissals (
    source TEXT NOT NULL,
    key TEXT NOT NULL,
    dismissed_at INTEGER NOT NULL,
    PRIMARY KEY (source, key)
) STRICT;

CREATE TABLE infisical_accounts (
    id TEXT PRIMARY KEY,
    label TEXT NOT NULL,
    site_url TEXT NOT NULL,
    client_id TEXT NOT NULL,
    checked_at INTEGER,
    check_failure TEXT,
    added_at INTEGER NOT NULL
) STRICT;

CREATE TABLE infisical_choices (
    project TEXT PRIMARY KEY,
    account TEXT NOT NULL
) STRICT;

CREATE TABLE infisical_dismissed (
    project TEXT PRIMARY KEY,
    project_id TEXT NOT NULL
) STRICT;

CREATE TABLE secret_rows (
    scope TEXT NOT NULL,
    scope_id TEXT NOT NULL,
    name TEXT NOT NULL,
    length INTEGER NOT NULL,
    updated_at TEXT NOT NULL,
    PRIMARY KEY (scope, scope_id, name)
) STRICT;

CREATE TABLE integrations_meta (
    key TEXT PRIMARY KEY,
    value TEXT NOT NULL
) STRICT;
";

/// The store's `LOCAL_V13`: each cached Linear issue keeps its workflow
/// state's own name (`In Review`), which the Issues view's state filter
/// and marks read. A row cached before has `''` until its next sync.
pub(crate) const LOCAL_STATE_NAME: &str = r"
ALTER TABLE linear_issues ADD COLUMN state_name TEXT NOT NULL DEFAULT '';
";

/// Phase 27 (ADR 0239): `github_issues` holds both forges' Backlog issues,
/// each row's forge beside its repository. Rows written before are GitHub's.
pub(crate) const LOCAL_FORGE: &str = r"
ALTER TABLE github_issues ADD COLUMN forge TEXT NOT NULL DEFAULT 'github';
";

/// Gives the cached forge issues on `connection` a `forge_id` column, unless
/// they have it: their forge's own id, which a repository's rename keeps
/// (ADR 0271). A row cached before has none until its next read.
///
/// This is no migration. A new `user_version` would stop the release before
/// from opening the database, and that release names the columns it reads and
/// writes, so the column doesn't trouble it.
///
/// # Errors
///
/// Returns SQLite's error when the table can't be read or changed.
pub(crate) fn add_forge_id(connection: &rusqlite::Connection) -> rusqlite::Result<()> {
    let present: bool = connection.query_row(
        "SELECT count(*) > 0 FROM pragma_table_info('github_issues') WHERE name = 'forge_id'",
        [],
        |row| row.get(0),
    )?;
    if present {
        return Ok(());
    }
    connection.execute_batch("ALTER TABLE github_issues ADD COLUMN forge_id TEXT;")
}

/// The store's `LOCAL_V14`: `infisical_approved`, each Infisical project a
/// Project's Workspaces may link from their worktrees, by `project_id` and
/// normalized `site_url`, because the user set it through Ensemblr
/// (ADR 0175).
pub(crate) const LOCAL_APPROVED: &str = r"
CREATE TABLE infisical_approved (
    project TEXT NOT NULL,
    project_id TEXT NOT NULL,
    site_url TEXT NOT NULL,
    PRIMARY KEY (project, project_id, site_url)
) STRICT;
";

/// Phase 32 (ADR 0259): what this Machine shares with its Fleet, the rows it
/// keeps to itself, and the OAuth client each Linear account was authorized
/// with.
pub(crate) const LOCAL_FLEET: &str = r"
CREATE TABLE fleet_items (
    item TEXT PRIMARY KEY,
    stamp TEXT NOT NULL,
    account TEXT
) STRICT;

ALTER TABLE secret_rows ADD COLUMN only_here INTEGER NOT NULL DEFAULT 0;
ALTER TABLE linear_accounts ADD COLUMN client_id TEXT;
";

/// ADR 0278: the Issue links picked for a repository, and the Linear project
/// of each cached issue, which a link may name. `scope` is `origin`, with the
/// normalised `origin` as `scope_id`, or `project`, with the id of a Project
/// that had no usable one. `links` is null where the user chose to follow the
/// settings file. `picked_at` is in milliseconds since the epoch.
///
/// A stamp at `revision` 0 is raised to 1: it is a copy received in an exchange
/// that broke off, or an own account refreshed before it was shared, and none is
/// stored at 0 any more (ADR 0259).
///
/// This raises the schema version on purpose: an older daemon can't read the
/// new kind of key in `fleet_items`, and would stop sharing accounts too.
pub(crate) const LOCAL_ISSUE_LINKS: &str = r"
CREATE TABLE issue_links (
    scope TEXT NOT NULL,
    scope_id TEXT NOT NULL,
    tracker TEXT NOT NULL,
    links TEXT,
    picked_at INTEGER NOT NULL,
    PRIMARY KEY (scope, scope_id, tracker)
) STRICT;

ALTER TABLE linear_issues ADD COLUMN project_id TEXT;

UPDATE fleet_items SET stamp = json_set(stamp, '$.revision', 1)
    WHERE json_extract(stamp, '$.revision') = 0;
";

#[cfg(test)]
mod tests {
    use super::LOCAL;

    #[test]
    fn no_column_holds_a_token_or_a_secret() {
        let db = rusqlite::Connection::open_in_memory().unwrap();
        db.execute_batch(LOCAL).unwrap();
        db.execute_batch(super::LOCAL_STATE_NAME).unwrap();
        db.execute_batch(super::LOCAL_APPROVED).unwrap();
        db.execute_batch(super::LOCAL_FLEET).unwrap();
        db.execute_batch(super::LOCAL_ISSUE_LINKS).unwrap();
        let mut tables = db
            .prepare("SELECT name FROM sqlite_master WHERE type = 'table'")
            .unwrap();
        let tables: Vec<String> = tables
            .query_map([], |row| row.get(0))
            .unwrap()
            .collect::<Result<_, _>>()
            .unwrap();
        assert_eq!(tables.len(), 14);
        for table in tables {
            let mut columns = db
                .prepare(&format!("SELECT name FROM pragma_table_info('{table}')"))
                .unwrap();
            let columns: Vec<String> = columns
                .query_map([], |row| row.get(0))
                .unwrap()
                .collect::<Result<_, _>>()
                .unwrap();
            for column in columns {
                assert!(
                    !column.contains("token") && !column.contains("secret"),
                    "{table}.{column}"
                );
            }
        }
    }
}
