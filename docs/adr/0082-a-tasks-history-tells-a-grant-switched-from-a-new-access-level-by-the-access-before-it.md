# A Task's history tells a Grant switched from a new Access level by the Access before it

Switching a Grant records `AccessChanged` with the Task's whole Access after it, the level and the Grants (ADR 0022). The event keeps state, not what the user did, so every Machine ends up with the same Access whatever order it hears of the changes in. The history entry clients got was built from that event alone, so it couldn't say what changed. Switching Computer use on at Full access showed "Access level changed to Full access." in the app, and the CLI's follow printed "(Access level is now Full access, holding Computer use)".

## Decision

**The daemon compares each Access change with the Access the Task had just before it in the log.** The store finds that Access in the newest `Created` or `AccessChanged` event of the Task ordered before the change. When the level is the same and only the Grants differ, the entry is the new `GrantsChanged`, which lists the Grants switched on and the Grants switched off. Otherwise it stays `AccessChanged`, with the new level and Grants. It also stays `AccessChanged` when the store holds no earlier Access, as when another Machine's events arrived before the Task's creation, and when nothing changed.

**History pages and live entries look it up the same way.** Both read the earlier Access from the store, which already holds the event, so an entry says the same thing when it arrives as when the history is read again.

**The UIs only phrase it.** The app shows "Computer use switched on." and the CLI's follow prints "(Computer use is now on)". A lower level that switches Grants off still reads as a new level, and the Notice the daemon records with it names the Grants it switched off.

## Considered options

- **Record what the user changed in the event.** The log's format would change for every Machine on the Account, and the changes already in the log would still read wrong.
- **Work it out in each UI.** Both UIs would carry the same logic, against ADR 0003, and a page of history often doesn't hold the earlier Access.
- **Describe the new state without saying what changed**, as in "Full access, with Computer use." Nothing wrong would show, but the history still wouldn't say what the user did.

## Consequences

- Changes already in the log read correctly too: a Grant switched before this shows as one now.
- Showing an Access change costs a store lookup, a walk back over the Task's events to its previous change. A page without an Access change costs nothing extra.
- The daemon and its clients move to protocol version 26.
