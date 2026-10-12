# An Automation has a slug, and the second with a name gets a number

The terminal command showed an Automation by its name, quoted for a shell: `concierge run -- 'How'\''s it going'`. Nobody types that. The command now names it by a slug, `concierge run hows-it-going`: the name in lowercase, its letters and digits kept, apostrophes dropped, and every other run of characters turned into one dash. A name with no letter or digit makes `automation`.

Two Automations can still share a name, but never a slug. The second `Receipts` gets `receipts-2`, the next one `receipts-3`: the first free number. The slug is saved with the Automation, in its `Saved` event, so it stays put. Making, renaming or deleting another Automation never changes it, and a script that runs `concierge run receipts-2` keeps starting the same Automation. Saved again under a name that makes the same slug (`Receipts` to `RECEIPTS!`), an Automation keeps its slug. Under a name that makes a different one, it gets a new slug.

The daemon picks the slug when it saves, holding the lock every save takes, so two saves can't take the same one. The rule is `Slug::for_name` in `concierge-core`. The Linux editor calls it to show the command while the user types, the way it reads a schedule (ADR 0044), and the daemon's answer is the one that counts. `AutomationInfo` carries the slug. The CLI finds an Automation by its slug first, then by its name, then by the start of its id, and `concierge automation list` shows each slug.

An Automation saved before it had a slug reads with the one its name makes, and another such Automation can share it until either is saved again. There is one user so far, so nothing rewrites the old records.

## Considered options

- **The name, quoted for a shell.** It works, but nobody wants to type `'How'\''s it going'`, and two Automations with one name needed the id instead.
- **Slugs worked out from the list each time**, numbered in the order the Automations were made. Nothing to store, but deleting the first `Receipts` would turn `receipts-2` into `receipts`, and a script would start a different Automation, or none.
- **Refusing a name another Automation already has.** Simpler, but two Automations may well share a name.
- **A slug the user types.** More control, at the cost of another field in the editor for something the name already says. The stored slug is where it would go if it is ever wanted.

## Consequences

- `concierge-core` has `Slug` and `Automation::slug`. The store writes the slug into the `Saved` event, and an old event without one still reads.
- `AutomationInfo` has a `slug` field, and `PROTOCOL_VERSION` is 14. A daemon and a client from either side of the change refuse each other at the handshake; they ship together.
- Once Machines sync Automations, two Machines can each make a `receipts-2`. Whatever merges them has to number one of them again.
- `concierge-ffi` can expose `Slug::for_name` when the Mac app gets its editor (phase 12).

Update (ADR 0063): The macOS app is the GPUI app and links `concierge-core` directly. `concierge-ffi` is gone, so nothing needs to expose this to Swift.
