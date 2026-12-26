# An issue is its forge's own id, and its page until one is known

Amends ADR 0239 for the Backlog. Keeps ADR 0263's names.

The Backlog leaves out an issue that a live Workspace came from. For GitHub and GitLab it compared a repository name built from the Project's `origin` with one built from the issue's page. An ssh `origin` names no web port, a daemon that just started doesn't know the repository yet, and a renamed repository has two names. In each case the issue came back to the Backlog while its Workspace was live.

## Decision

**Two GitHub or GitLab issues are one when their forge gives them the same id on the same host.** GitHub's is the node id, GitLab's the global id. A rename keeps it. `ForgeIssue` in `ensemblr-core` holds the rule.

**Where either side has no id, the issue's page decides**: host, repository path and number, read from the link the forge gave. `/-/issues/N` and `/-/work_items/N` are one page.

**A Workspace keeps the id in its source, and the cache keeps it beside the issue.** The field is optional and left out when unknown, so older events keep their bytes and older daemons ignore it. `EVENT_FORMAT` stays 4. The cache's column is added when the store opens, unless it is there, and is no migration: a new `user_version` would stop the release before from opening the database, and would cost this release its rollback. That release names the columns it reads and writes, so the column doesn't trouble it. A Workspace's source is on the wire, so the protocol version is 86.

**`TrackerKey` stays an address.** It says where a Machine reads the issue (ADR 0263) and keeps its shape.

## Considered options

- **Compare `host/path` without the port.** It needs no new data, but a rename still breaks it.
- **Match by Project and number.** A fork and its upstream both have an issue 3.
- **Keep a table of old repository names on each Machine.** A Machine that never listed the old name can't fill it.

## Consequences

- A Workspace made before this has no id. If its repository is renamed while it is live, its issue returns to the Backlog.
- A dismissal is still kept by address, so a dismissed issue returns once after a rename.
- An issue moved to another repository gets a new id and is another issue.
