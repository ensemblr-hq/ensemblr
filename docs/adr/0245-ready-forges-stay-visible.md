# Ready forges stay visible

Amends ADR 0244, rule 2 and its presentation rules.

A user with GitHub Projects and both forge CLIs ready saw no GitLab checks in Diagnostics and “Set up GitLab too” in onboarding. ADR 0244 made a ready forge irrelevant when a Project used the other forge. Readiness must remain visible even when the user has no Project on that forge.

## Decision

A forge pair is relevant when its own installed and signed-in checks pass, a Project resolves to that forge, or no forge pair passes. A ready forge is always relevant. Either forge alone still suffices; `ready` keeps meaning Harness readiness, and `forge_ready` means at least one forge pair passes.

Diagnostics and Settings → Git always show both GitHub and GitLab. A forge that is neither ready nor used is quiet: dimmed, never red. Onboarding folds only a forge that is not ready behind “Set up X too”.

Passing `GhInstalled` and `GlabInstalled` checks carry `Fact::Version`, `Fact::Program` naming the executable run, and optional `Fact::GitProtocol(String)` from the CLI's global `git_protocol` setting. A failed or empty config read omits the protocol fact without failing installation. These commands retain the existing timeout and forge environment rules (ADR 0240).

`GhSignedIn` uses `Fact::Accounts(Vec<HostAccount>)`, as GitLab does, with host `github.com`, the login and `TokenSource::Stored` or `TokenSource::Environment { variable }`. The existing `Fact::Account` remains valid for Harnesses and older report data. Diagnostics bundles include both forges' versions, programs, protocols and hosts, and omit logins.

`Fact` uses a tagged enum; older readers cannot decode the new variant. The protocol version rises to 75, with its fingerprint recorded at that version, so local and Fleet peers reject a mismatch before exchanging reports. Setup reports are live state, not persisted events; no event format changes. New readers continue to accept old report facts.

## Consequences

A ready GitLab installation stays visible beside GitHub Projects. Settings → Git can show each CLI's status, accounts and settings from daemon facts. Only one forge needs setup. Mixed-version Fleet Environments need matching app versions before reconnecting.
