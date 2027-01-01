# Concierge keeps why a turn or an agent failed, and both apps say it the same way

Applies to Concierge and to the shared crates. Takes [ADR 0211](0211-a-harness-failure-is-a-code-that-earns-its-recoveries-with-the-harness-words-beside-it.md)'s failure kinds into Concierge, and amends it, [ADR 0095](0095-a-published-copy-is-a-document-the-daemon-builds-and-the-sync-server-renders.md), [ADR 0131](0131-one-timeline-for-both-apps.md), [ADR 0199](0199-the-daemon-runs-a-vendors-installer-and-sign-in-when-the-user-asks.md) and [ADR 0326](0326-a-tasks-agent-starts-agents-on-any-harness-through-concierge.md).

An agent on Pi whose login had run out showed "Failed" in red over `OAuth token refresh failed (400): {"error":"invalid_grant"…}`, in a text block outside its card (PS-532). A failed turn of the Task's own agent said the provider's words three times: on the folded work line, in a notice and above the composer. Ensemblr has sorted failures into kinds since ADR 0211 and says each in one sentence with a button that helps. The drivers already send both apps the same sorted failure. Concierge's daemon threw the kind away.

## Decision

**The kinds live in `ensemblr-base`.** `TurnFailure`, `Limit` and `CancelledBy` moved there from `ensemblr-core`, which re-exports them, so Ensemblr's JSON and its callers stay as they are. Concierge adds `FailureCause`: the kind, what the Harness said, and the HTTP status when there was one. What it said is at most 4 KiB, without control sequences. A crash keeps the end of its error output, anything else the start.

**The cause is stored on the entry that says something failed.** A failed turn's notice and a failed agent's result each have an optional `cause`. Their text is unchanged. So the agent that started an agent, the `concierge` CLI and an older Concierge still get the error they got before. A Published copy leaves notices out, but it keeps the ones that say why a turn failed, where the answer would have been. The field is additive and `EVENT_FORMAT` and the store's versions stay, which keeps the daemon's update able to roll back. A kind that a newer Concierge wrote reads as a general failure, and what another Machine stored is cut to size and stripped of control sequences again when it is read.

**The driver's kind counts only when the turn failed.** A Harness can report a failure and get past it. The daemon holds what the driver sorted, and any message that stands in for an answer, until the Harness goes on or the turn ends. If it goes on, the held messages go into the history first and no longer say why the turn failed. If the turn fails, the failure is recorded once. The driver's word is enough for that: Claude Code ends a turn whose context window is full, or that a hook stopped, like one that went well. An account limit reached after some work gives way to a more specific failure, as in Ensemblr. Without a kind from the driver, the failure is a general one. A turn the user stopped has not failed, even when its Harness exits without a result. A Harness that can't start because nobody is signed in gets the same kind as one that loses its sign-in during a turn.

**Old history is sorted when it is read.** A notice that starts with "The turn failed:" and has no cause reads as a general failure with its text as the Harness's words. An older Concierge often kept the same words as Claude's answer right before that notice. The app and a Published copy show them once. Nothing is written back.

**One sentence for each kind, in both apps, and it names the Harness.** The sentences moved from Ensemblr's catalogue to `ensemblr-ui`, with the buttons both apps have, the Details toggle and the providers' status pages. Nine of Ensemblr's sentences changed with the move: "The turn failed." is now "Codex stopped with an error.", and a missing sign-in says it may have expired, since most Harnesses don't tell the two apart. What to do next is each app's own line, because the apps offer different ways on.

**A failed agent's card shows the same row, inside the card.** It offers only what works from there: Sign in, the provider's status page and Diagnostics. Asking for the work again is up to the Task's agent, so there is no Retry, Continue, Edit prompt or Switch model. A Harness's own Subagent reports no kind, so its card has the general sentence. Everything an opened card shows now sits in its frame, and cards started together stay one block whichever of them are open.

**A failed turn says so once.** Its row stays in view under the folded work, as in Ensemblr. The work line gives no reason of its own, and the line above the composer goes while the row right above it says the same. It offers Continue, Sign in, New Chat, Switch model, the status page or Diagnostics, by kind. Concierge can't send an earlier message again, so it has no Retry and no Edit prompt. The row leaves out Continue and Switch model when the user can't write to the Task. It drops Sign in once the user has written again, or when this Machine no longer has the Harness.

**Sign in works only on the Machine where it failed.** History syncs, and signing in on another Machine fixes nothing. The daemon tells the app whether an entry is this Machine's own; elsewhere the row says to sign in on the Machine it ran on. Pi has no sign-in Concierge can start, so its row gives the command.

**A sign-in that replaces an old login runs to its end.** The daemon used to stop a waiting sign-in as soon as the Harness said it was signed in. A Harness goes on saying that after its login has run out, so the sign-in this row starts would have been stopped at once. The daemon now asks first. Unless the Harness says it is signed out, its word no longer ends the new sign-in.

## Consequences

- Concierge stores what the provider said without masking secrets, as its notices always have. It has no list of a Task's secrets to mask, which Ensemblr has for a Workspace.
- A rate limit is kept without its reset time. Concierge has no countdown and no Continue at reset.
- After a failed Sign in on an expired login, Diagnostics goes on showing why it failed until the next try, even if the user signs in from a terminal meanwhile.
- The protocol version is 61.

## Considered options

- **A separate "failure sorted" entry beside the notice.** It would leave the existing entries alone, but a page of history can end between the two, and a reader would have to match them up.
- **Sorting the text in the app.** It needs no stored field, but the app would have to read each provider's wording, which only the drivers may do (ADR 0087, 0089).
- **Each app's own sentences.** Less to move, but the same failure would read differently in the two apps, which is what PS-532 asks to end.
