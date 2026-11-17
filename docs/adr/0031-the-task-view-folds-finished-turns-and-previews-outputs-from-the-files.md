# The Task view folds finished turns and previews Outputs from the files

The Linux Task view showed a turn as it happened: every tool call as a row, Claude's notes between the calls, and each Output as a line of text at the end. A long turn left dozens of rows above the answer the user asked for, and the only sign that Claude was still at work was a tag in the header. The user asked for three things: a sign in the history that Claude is working, the tool calls folded away once the answer is in, with a few numbers on the row that folds them, and previews of the files a turn makes instead of a list of names.

## Decision

**A turn is a message from the user and everything after it, up to the next one.** Items before the user's first message make a turn of their own. The daemon's history stays flat, and the Linux UI groups it in `model::rows`.

**A finished turn folds its work.** A turn is finished once the user has written again, or once the Task is neither Working nor Awaiting approval. If it called tools, everything up to its last tool call folds behind one row, Claude's notes between the calls included. The row says how long the turn took, from the user's message to its last entry, how many tools Claude called and how many of them failed: "Worked for 1m 23s · 6 tool calls · 1 failed". What comes after the last tool call stays in view: the answer, and a notice such as "Stopped." A click on the row opens the steps under it, and each tool call still opens to show its input and result. The turn Claude is on shows every step as it happens. Which turns the user opened is the view's own state and goes when the view does, as folded Projects belong to the window's layout (ADR 0030).

**A turn's Outputs come together at its end.** Each file shows once, in the order the turn first touched it, and as created if the turn created it at any point. Pictures show as tiles, text files as cards with their first six lines, and other files as cards with their type and size. A click opens the file in the app the desktop picks, as the Outputs panel does. A picture the user sent shows as a thumbnail over the message. A file that is gone says it's missing.

**The UI reads the files to preview them.** The daemon names each Output and Attachment. The Linux UI reads the file on GPUI's background executor, decodes a picture with the `image` crate, or an SVG with GPUI's own renderer, and scales it down only as far as it still covers the largest tile at twice its size. A very wide picture keeps its middle and a very tall one, most often a screenshot of a page, keeps its top, so no thumbnail is more than twice as long one way as the other. The UI makes a preview again each time the Task creates or changes the file. A file over 64 MB, or one that isn't the text its name promises, shows only its card.

**While Claude works, the history ends with a row that says so.** It shows from the moment the user's message goes out until the Task stops working, and reads "Sending", "Thinking", "Running Bash", "Running 3 tools", "Writing", or "Waiting for your answer" while a permission request waits. After the words comes how long the turn has run, counted from the user's message. Everything on the row comes from what the daemon already sends: the Task's status, the answer streaming in, tool calls without a result, and permission requests.

## Considered options

- **Turns in the daemon.** The daemon could record where each turn starts and ends and send a summary with it. Folding changes nothing a Task does, each UI draws its own history, and the history already holds what the fold needs: entry times, tool calls and their results, and the Task's status.
- **One scroller row per timeline item, with folded ones drawn at zero height.** It keeps rows and items one to one, but a turn's Outputs can arrive before its answer, from file tools outside the Scratch (ADR 0014), and couldn't move to the turn's end. The view instead compares the rows it shows with the new ones and replaces only those that changed.
- **GPUI's `img(path)`.** It keeps a decoded picture in the app's asset cache under its path for as long as the app runs, so a changed file keeps showing its old picture, and it holds every picture at full size.
- **Thumbnails from the daemon.** Pictures would cross the socket inside JSON (ADR 0012), the daemon would take on image decoding, and the macOS app has Quick Look for its own previews.
- **The freedesktop thumbnail cache.** It only has a thumbnail once a file manager has made one.
- **A heartbeat from the daemon while Claude thinks.** `concierge-claude` already parses thinking deltas, and forwarding them would let the working row tell thinking from silence. That is a protocol change for one row, and the row's words and clock already cover the usual question of whether a quiet Task is stuck. It can come later.

## Consequences

- The fold, the working row's words and the previews live in `concierge-linux`. The macOS app (phase 15) has to fold and preview again in Swift, unless the fold moves to a shared crate first.
- A Task opened from the sidebar starts with every finished turn folded.
- The working row's clock compares the UI's clock with the time the daemon wrote the user's message. Both run on the same machine.
- The protocol doesn't change.

ADR 0058 drops the count of failed calls from the work row: it shows a failure, in red, only when the turn ended in an error or Claude's last call failed with nothing said after.

Update (ADR 0063): The fold, the working row's words and the previews live in `concierge-app` (was `concierge-linux`), which the macOS app also runs. Nothing has to be redone in Swift.

Update (ADR 0201): Only Claude's short notes between the calls fold. A message that takes more than one line or runs past 280 characters stays in view where it came.
