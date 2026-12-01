# A Fleet key keeps a listed member on its saved entry

Amends ADR 0193 and ADR 0195.

After a reinstall, SSH can report a new Environment id while the Fleet still lists the Machine's previous id. Merging that list used to create a second entry for the Machine.

## Decision

**The Environment id remains the key for stored data.** The app matches a listed member to a saved entry by Environment id first. The Fleet key is only a lookup when no entry holds that id. A newer member revision updates the matched entry in place.

**The app saves a changed Environment id.** When a saved entry adopts the id its daemon reports, the app writes the list.

**The app repairs the saved list before opening connections.** It drops redundant Fleet-only entries that share a key. The first entry with SSH survives, or the first entry for the key if none has SSH. Every SSH entry stays. The survivor takes any newer member revision from the entries removed. The app writes the repaired list at once.

**The app keeps the Fleet member when the user changes routes.** Removing a duplicate hands its member to the saved entry it repeats if that entry has no member. Adding a listed Machine over SSH keeps its member, unless the new entry supplies one.

## Considered options

- Match by Fleet key first. An SSH-only entry that already holds the listed Environment id would miss its Fleet route while a later twin holds the key.
- Drop the stale member when an entry adopts a new id. The next Fleet list would bring that member back as a second row.
- Remove redundant entries while the app runs. Removing a row shifts the indices held by connection pumps and open Edit and Remove dialogs.

## Consequences

If a reinstalled Machine keeps its Fleet key and changes its Environment id, it has one row and the Fleet route still works. The listed id stays old because a daemon sets the id in its own entry when it creates it. No removal is needed.

If the Machine loses its key, it has one row and the app reaches it over SSH. The user chooses **Remove from Fleet…** for the old member, then **Add to My Fleet** for the Machine. If the Machine joins with a new key before the old member is removed, the old member gets its own row with **Remove from Fleet…** in its menu.

A member's status describes the app's connection to its entry. Either configured route can supply that connection.
