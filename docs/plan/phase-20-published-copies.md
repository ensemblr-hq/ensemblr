# Phase 20: Published copies

- Linear: [THE-285](https://linear.app/theswisscheese/issue/THE-285)
- Milestone: M7 Sharing
- Depends on: [phase 19](phase-19-sync-through-the-server.md)
- ADRs: 0031, 0053, 0057, 0061, 0065, 0079, 0095
- Crates: `concierge-server`, `concierge-sync`, `concierge-daemon`,
  `concierge-app`

Changed by [THE-310](https://linear.app/theswisscheese/issue/THE-310)
(ADR 0098): the Machine renders the copy's page and encrypts it and its
files, and the key goes in the address after `#`. The server serves the
ciphertext and a fixed page that decrypts it in the browser, so reading a
Published copy now needs JavaScript.

## Goal

The user publishes a Task and gets an address. Anyone the server allows opens
it in a browser and reads the Task as it stood when it was published.

## Work

- Publishing copies the Task's history up to that moment and its Outputs in
  the Scratch. It leaves out Attachments, Work files and Claude's thinking.
  Turns sent later don't show.
- The address carries a long random id, so nobody can guess it.
- The server renders the copy as one HTML page: messages in order, with tool
  calls and subagents folded the way the Task view folds them (ADR 0031,
  0053), Markdown and tables drawn (ADR 0061), and Outputs viewable and
  downloadable. Escape everything that came from Claude or the user. Reading
  the page needs no JavaScript.
- Who can open a Published copy comes from the server's config: anyone with
  the address (the default), only this server's Accounts, or nobody. For
  Accounts only, the page asks for a sign-in with the same emailed code.
- The Task view gets Publish, a list of the Task's Published copies with their
  addresses, and Unpublish. Unpublishing removes the copy and its files from
  the server.
- Publishing again makes a new copy at a new address. The old copy stays until
  the user unpublishes it.
- Removing a Task from the server for good, as ADR 0079 decides: "Remove from
  the server" on a deleted Task in Storage. The server replaces the Task's
  events with tombstones, drops its blobs and Published copies, and refuses
  its events from then on. Each Machine rewrites its own copies of the events
  the same way and deletes the Task's files.

## Done when

- A published Task opens in a browser with no Account, shows its Outputs, and
  stops opening once unpublished.
- With the server set to Accounts only, the page asks for a sign-in first.
- A turn sent after publishing doesn't appear in the copy.
- A message containing HTML shows as text on the page.
- A deleted Task removed from the server for good leaves only tombstones on
  the server and on every Machine that syncs afterwards, and a Machine that was
  offline can't bring it back.
