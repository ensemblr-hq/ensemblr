# Refresh Linear while it is visible

Amends [ADR 0108](0108-ensemblr-stays-smooth-with-50-agents-and-every-phase-is-measured.md) for the Linear view and the Board. A Linear issue or the Board's Backlog could stay on screen all day without a request for changes made in Linear.

## Decision

The app asks on window activation and on entry to the Linear view or Board. It repeats the request every 60 seconds while the main window is active and either view is visible. Like `ReviewRequest::AppFocused`, the app supplies the signal and the daemon decides whether any remote work is due. The daemon has no recurring Linear timer.

Full syncs are due after five minutes. A manual Refresh forces a full sync. In the Linear view it also bypasses the five-minute cache for the editor's tables. A non-forced read of a fresh scope can run one delta per Linear account. Other callers wait for an in-flight delta, and the next attempt is at least 30 seconds away.

The delta reads 50 issues per page with `includeArchived: true`, ordered by ascending `updatedAt` through Linear's `sort` argument. Each new range starts 60 seconds before the newest applied update, however long ago that was: the ascending cursor bounds each read, and a capped full sync can keep rows older than any fixed floor. An account with no applied update yet starts seven minutes ago, which covers the five-minute full-sync window and a two-minute margin.

Each attempt reads at most four pages and applies them in one transaction. If a batch has more pages, the next eligible read resumes with the same lower bound and Linear's cursor, which also handles ties in `updatedAt`. The watermark and cursor advance after the transaction succeeds. A GraphQL error on any page discards the attempt, preserving the cache, watermark, and Backlog freshness. A failed read that resumed a saved cursor, and a successful full sync of the account, drop the cursor, so the next eligible read starts from the watermark.

Delta and detail reads use Linear's `archivedAt` and `trashed` fields to keep archived and trashed issues out of the list. Window shows at most 250 issues per account before any team filter. Full syncs prune unseen rows through the later of sync start and the newest result. Capped state scopes retain rows older than the returned range.

The daemon uses the reset for each rate-limit bucket that reports zero remaining. It waits for the later reset when both buckets are exhausted or neither reports zero. Calls during that interval are refused locally, and a delta skips the account. Quiet refreshes suppress narrowed notices. The Board's tick runs only while a Linear account is connected. It refreshes the whole Backlog, so a GitHub source that is due by its own five-minute rule refreshes with it. Cache-only list reads serve Integrations feed updates without contacting Linear or posting notices.

The app's quiet reads show no spinner, leave a shown list in place when they fail, keep the rows of an account that failed for a reason that can pass (every one but a sign-in that must be redone), let a cache-only read asked for by a push wait for the read that asks Linear and then run, and ask for no editor tables and no search. They never replace the open issue while its editor is open or a Save is on its way, and they drop an answer that arrives after either began, since Save compares the fields with the issue held. Each quiet read of the open issue carries its own sequence number, and an answer older than the newest one sent is dropped; an answer with fewer comments than the pane shows keeps the comments shown, since a later page of them may have failed. The Board's feed sends the complete list of sources whenever any source or standing changed, and the app replaces the list it holds, so a signed-out source's banner goes (protocol 69).

## Consequences

The Integrations feed batches cache changes by frame. It includes the ids of issues written through Ensemblr so the app can also refresh an open issue after a write. The visible timer refreshes the open detail even if the list has no changes, since a comment may leave the issue's update timestamp alone. The app preserves edits and skips detail reads during editing or saving.
