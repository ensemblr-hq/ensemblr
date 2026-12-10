# Refresh Linear while it is visible

Amends [ADR 0108](0108-ensemblr-stays-smooth-with-50-agents-and-every-phase-is-measured.md) for the Linear view and the Board. A Linear issue or the Board's Backlog could stay on screen all day without a request for changes made in Linear.

## Decision

The app asks on window activation and on entry to the Linear view or Board. It repeats the request every 60 seconds while the main window is active and either view is visible. Like `ReviewRequest::AppFocused`, the app supplies the signal and the daemon decides whether any remote work is due. The daemon has no recurring Linear timer.

Full syncs are due after five minutes. A manual Refresh forces a full sync. In the Linear view it also bypasses the five-minute cache for the editor's tables. A non-forced read of a fresh scope can run one delta per Linear account. Other callers wait for an in-flight delta, and the next attempt is at least 30 seconds away.

The delta queries `issues` with `updatedAt >= since`, `includeArchived: true`, `orderBy: updatedAt` and `first: 50`. It reads the list fields plus `archivedAt` and `trashed`. The daemon starts 60 seconds before the latest Linear timestamp from the last complete delta. With no timestamp, it starts seven minutes back, covering the five-minute full-sync window and a two-minute margin. It applies the complete result in one transaction, including removal of archived or trashed rows. If a fifth page is needed, it invalidates the account's scopes so the next read does a full sync. Failed deltas leave the cache and Backlog freshness as they were.

The daemon remembers the later of Linear's request and complexity reset headers for each account. Calls during that interval are refused locally, and a delta skips the account. Quiet refreshes leave narrowed notices off the Integrations feed.

## Consequences

The Integrations feed batches cache changes by frame. It includes the ids of issues written through Ensemblr so the app can also refresh an open issue after a write. The visible timer refreshes the open detail even if the list has no changes, since a comment may leave the issue's update timestamp alone. The app preserves edits and skips detail reads during editing or saving.
