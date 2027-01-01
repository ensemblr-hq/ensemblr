# A Published copy is a document the daemon builds and the Sync server renders

Amended by ADR 0328: a copy also keeps the notice that says why a turn failed.

ADR 0065 put Published copies on the Sync server and gave its config a `[published]` section that says who may open them. ADR 0079 decided how a Task is removed from the server for good. Phase 20 builds both. This records what a copy holds, who builds it, how the server shows it and to whom, and how a removal reaches every Machine.

## Decision

**The daemon builds the copy from the Task's history.** Publishing reads the history the daemon sends its own clients, page by page, and keeps what a reader needs: the user's and Claude's messages, with the address of the Account that sent a message when that isn't the publishing Account, tool calls and their results, each Subagent's steps under the call that started it, Claude's Questions with their answers, and what a slash command printed. Settings changes, notices, permission prompts and Attachments stay out. Claude's thinking never reaches the history (ADR 0053), so it can't reach a copy either. Of the Outputs, only files in the Scratch go, and no Work file (ADR 0057). The daemon reads each of them from this Machine's Scratch as it publishes, opening the path one name at a time from the Scratch without following a link, so a Task that swaps a folder for a link can't put a file from elsewhere in the copy. It reads the bytes once, uploads exactly those as a blob the way it uploads a Scratch (ADR 0074), and names the file in the copy by its path in the Scratch. A file over the server's limit on one file is listed without its bytes. A text longer than 64 KiB in one entry is cut, and the copy says where. The copy goes up as one JSON document, `POST /v1/published`, of at most 32 MiB.

**Publishing again makes a new copy.** Each copy has an address of its own and stays until someone unpublishes it. Turns sent after publishing reach none of them.

**The address carries 32 random bytes.** A copy's id is those bytes in URL-safe base64, 43 characters, and its page is `/p/<id>` on the server. The server writes the whole address from its config's `address`. A server without one answers with the id alone, and the daemon puts it after the address it signed in at.

**The server renders the page from the document each time it is opened.** It is one HTML page with no JavaScript. Turns fold the way the Task view folds them (ADR 0031, 0058): a turn's work up to its last tool call sits behind a `<details>` row that says how long the turn took and how many tools Claude called, and the answer after it stays in view. Each Subagent is a card that stays in view and opens to its steps (ADR 0053). A turn's Outputs come together at its end, pictures as tiles and text files with their first lines. Claude's messages are Markdown, drawn by the `markdown` crate already in the tree with GitHub's tables (ADR 0061). Raw HTML in them shows as text, and a link goes only to `http`, `https` or `mailto`. The user's messages are plain text. Everything that came from the Task is escaped. Because the page is rendered when it is read, a fix to the renderer reaches every copy already published.

**An Output opens in the browser only when that is safe.** `/p/<id>/files/<n>` answers a picture inline with its type and a text file as `text/plain`. An SVG is sandboxed by its Content-Security-Policy, so a script in it never runs. Everything else downloads, and `?download` downloads any file. Every answer says `nosniff`. The page's policy allows no script at all, images only from the server and forms only to it.

**Who may open a copy is the operator's choice.** `[published] open_to` is `anyone` by default: whoever has the address reads the copy. With `accounts`, the page asks for an email address, mails the same six-digit code a Machine signs in with, under the same rate limits, and a code for an existing Account opens a session for 30 days. The session lives in a cookie that is `HttpOnly`, `SameSite=Lax`, and `Secure` when the server's address is `https`. The server keeps only its hash. Nobody makes an Account from the page. With `nobody`, the server refuses to publish and answers every copy's page as not found.

**Unpublishing removes the copy and its files.** The Account that published a copy unpublishes it from the Task view, and the operator does it with the CLI. The server deletes the document, and every blob it named that no event and no other copy names.

**Removing a Task from the server for good is `DELETE /v1/tasks/<task>`.** Only the Account that started the Task may: the starter the server knows for a shared Task, otherwise the Account that holds its `Created` event. When the server holds no event of the Task, the removal is simply recorded, unless another Account holds a Published copy of it. In one transaction the server replaces the payload of every event of the Task, from every Account that shares it, with `{"group":"tombstone","task":"<id>"}`, and keeps each event's Machine, number and clock reading. It records the Task as removed, ends its sharing and its turn lease, and deletes its Published copies and every blob that only its events or those copies named. A later push that carries an event of a removed Task, by the Task the push names or the one its payload names, is stored with a tombstone in its place, so the Machine's numbers stay unbroken, and the blobs a `files` event of it named are deleted unless something else names them. An event the server holds as a tombstone matches whatever a Machine sends under its id, so a Machine that still holds the original isn't refused for a conflict.

**Machines hear of a removal in the answer to a pull.** Each removal is numbered for each Account it concerns: the Account that removed the Task and every Account that shared it. A pull sends the number of the last removal the Machine applied as `removed_after`, and the answer lists the Tasks removed since, with `removed_through`. The server pushes `Events` to those Accounts' Machines so they pull at once. A Machine that was offline hears of it at its next round, and a Machine that signs in later hears of every removal. The daemon applies the removals after the answer's events and keeps the number in the store's meta.

**A Machine drops its copy the way the server does.** To apply a removal, the daemon first deletes the Task here if it is still live, which stops its Harness. It moves the Task's Scratch and its Claude Code, Codex or Pi files to the trash, as deleting does (ADR 0051). Then the store, in one transaction, rewrites each of the Task's events to the tombstone and empties the Task's rows in every projection, the Runs it was included. A store migration replaces the trigger that refused every update to `events` with one that allows exactly this rewrite and nothing else. Applying a removal twice changes nothing.

**Storage offers "Remove from the server" on a deleted Task this Account started, while this Machine is signed in.** The confirmation says it can't be undone, and that a Machine that hasn't synced since keeps its own copy until it does.

## Considered options

- **The server builds the copy from the events it holds.** ADR 0070 moved the event types into a crate of their own partly with this in mind. But the server would need a second fold of the log into a history, Outputs are absolute paths on the Machine that recorded them, and whether a file is a Work file depends on the Task's places as a Machine sees them. The daemon already has all of it, and the copy it sends is the Task as its user saw it.
- **The daemon renders the HTML and the server serves it.** The server would then serve HTML a Machine wrote on its own origin, and a fix to escaping would need every daemon updated first.
- **Each copy keeps its own files in a directory of its own.** Unpublishing would remove one directory, but the same bytes would count twice against the Account's limit, and a Scratch file's blob is often on the server already.
- **A push message for each removal.** A Machine that is offline when it goes out would miss it. The pull runs every round anyway.
- **Every removal in every pull answer.** Simpler, but the answer would grow with every Task anyone ever removed.

## Consequences

- ADR 0079's "the server pushes the removal" is a nudge to pull. The removal itself travels in the answer.
- A copy holds what the publishing Machine had. A Machine that is behind publishes without the other Machines' latest turns.
- A Scratch that another Machine stores at the moment a copy is unpublished can name a blob the server has just deleted. The other Machines then leave that file out and log it (ADR 0074) until it changes again.
- `concierge-server unpublish` now deletes the copy's files too.
- A Collaborator can publish a shared Task. The copy is theirs to unpublish, and the Account that started the Task deletes it by removing the Task for good.
- A backup of the server or of a Machine taken before a removal still holds the Task (ADR 0079). So does a Machine on a Concierge from before this change, until it updates and its first pull brings every removal.
- Blob files that no row of the database names, left by an unlink that failed or an upload that finished as its Task was removed, are deleted when the server starts.
- The store keeps who started a deleted Task (`deleted_tasks.owner`), so `FOLD_VERSION` is 19 and the projections rebuild on upgrade.
- `PROTOCOL_VERSION` is 37.

Update (ADR 0098): the daemon renders the page and encrypts it and its files under a key that goes in the address after `#`. The server serves the ciphertext and a fixed page that decrypts it in the browser.
