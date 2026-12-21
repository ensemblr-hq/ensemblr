# Kaneo is paced by the instance's own window, and an account is named after its instance

Amends [ADR 0254](0254-kaneo-is-reached-through-its-rest-api-with-an-api-key-or-a-browser-sign-in.md): how Ensemblr paces an API key, what a delta refresh reads, and what a Kaneo account is called.

ADR 0254 assumed a window that slides from the last request. Current releases use a fixed window: 100 requests in the 60 seconds that start with the first one, described on every answer in `X-RateLimit-Limit`, `-Remaining` and `-Reset`. The local model only reset after a quiet minute and only lowered what was left, so steady polling ran it down for good and the app said "Kaneo sync paused" without end.

## Decision

**The instance's headers are the truth about its window.** What is left can go up when a new window starts, and with nothing left the wait lasts until the reset. The reset is timed against the answer's own `Date` header, so this computer's clock plays no part. Without `Date`, the wait is a minute from the answer. The same goes for a reset that lies before the `Date` or more than five windows after it.

**A connect starts the account over.** A successful connect or reconnect gives the account an empty request budget, which the next answer's headers correct, and drops its paused sync, so the next refresh is a full one.

**Without headers, the old local rule holds for an API key:** 100 requests, starting over after a quiet minute. The floor release sends no rate headers. A browser session token has no local limit, since Kaneo doesn't count it. `Retry-After` on a 429 holds for both.

**A sync leaves a fifth of the limit to the user.** Reads, writes and agents' tools may spend the window to zero. A sync stops when a fifth of the limit in `X-RateLimit-Limit` is left and continues later. Without that header it keeps nothing back.

**A delta refresh reads each organization's project list and the boards.** Members, labels and columns come from the cache until the next full sync, except the columns of a project the cache doesn't have. With one organization and 16 Kaneo projects that is 17 requests where it was 35.

**A board page without a task ends its Kaneo project**, whatever page count the answer names, so an instance that keeps naming another page cannot keep a sync running.

**Organizations are kept in id order.** A reordered answer then neither restarts a paused sync nor counts as a change. A list leaves out the cached tasks of an organization or Kaneo project the account no longer reaches.

**A forced refresh is answered by a full sync that succeeded since it was asked.** One Refresh asks for the issue list and the metadata together, and the list may reach Kaneo's account only after the metadata's sync has ended. A second click, made after that, syncs again.

**A sync tells the app only what moved.** The accounts are pushed when an account's record changed, and the issue list when its cache did. The app answers an accounts push by refreshing, so a paused sync that pushed one started the next. The read's own account failure reports a paused or rate-limited account. The daemon posts no notice for either one, about the sync or about the narrowed list.

**An account is called what its instance calls itself.** `GET /config` is public and answers `instanceName`. Ensemblr reads it at connect and on every full sync, drops control characters and keeps 80 characters at most. When the name is missing, is Kaneo's default, "Kaneo", or holds an address (`://`), the account is called by the host of its web address, with the port if it has one and no path. A release without the field, or a failed request, changes nothing.

## Consequences

- A new member, label or column reaches the daemon's cache at the next successful full sync: a Refresh, or the first refresh five minutes or more after the last full one. A full sync that pauses for the rate limit takes longer.
- `KaneoAccountInfo` carries `instance_name`, and `PROTOCOL_VERSION` is 80.
