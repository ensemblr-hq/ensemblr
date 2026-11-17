# An event is charged for its row and envelope, and an Account keeps at most 1,000 Run requests waiting

Amends ADR 0172.

An audit of the Sync server found two more ways for one Account to grow the
database every Account shares without reaching its limit.

- ADR 0172 counted an event's payload, the base64 text, and nothing else.
  An event with an empty payload cost nothing, though the server still
  stored its row, its key, its sealed keys, the blobs it names and their
  index entries. A tombstone cost nothing either. A Machine could push such
  events until the disk was full.
- A Run request waits on the server until its Run machine acknowledges it
  (ADR 0078). Nothing limited how many could wait, and the Run machine's
  list of them read every one.

## Decision

**An event is charged what its row holds.** That is 512 bytes for the row
itself (its ids, numbers and index entries), plus the bytes of its key, of
its payload as stored, and of its sealed keys as the server keeps them, in
JSON, plus 128 bytes for each blob it names. The charge depends only on what
the row holds now, so the server can count it again from the rows at any
time, and each stream's total in `event_heads` is the sum of its rows'
charges.

**A tombstone keeps the charge of its row and its key.** When a removal
turns an event into a tombstone, the server gives back what the event
loses: its payload, its sealed keys and its blobs. An event stored as a
tombstone in the first place is charged the same, so pushing events into a
removed scope still fills the Account.

**A database from before this decision is counted again when the server
opens it.** A migration sets each stream's total from its rows by this rule,
the way ADR 0172's migration first set it.

**An Account keeps at most 1,000 Run requests waiting.** The server counts
them in the transaction that would add one, and refuses one more with
`AccountFull`. Acknowledging one makes room. Requests stay distinct: asking
twice to run the same Automation still leaves two requests waiting.

## Considered options

- **Refuse empty payloads.** Ciphertext is never empty, so no Machine would
  notice. A one-byte payload under a large envelope would still be nearly
  free, and tombstones would stay free.
- **Give everything back when an event becomes a tombstone.** Removing a
  scope would bring the Account back to where it was before its events, but
  a Machine could push events, remove their scope and push more, leaving
  free rows each time.
- **Charge every event the same, enough for the largest envelope.** One
  number to explain, but an ordinary event with a short key and no sealed
  keys would be charged many times what it takes.
- **Limit how many events an Account holds.** A second limit for the
  operator to set, and large envelopes would still get through it.
- **Let Run requests expire.** A Machine offline for a long time would lose
  requests ADR 0078 means to keep for it.

## Consequences

- An Account fills a little sooner than under ADR 0172: about half a KiB
  per event for its row. A million events take about 0.5 GiB of the
  default 10 GiB.
- Removing a scope or a Task for good no longer frees all it took. Each of
  its tombstones keeps about half a KiB.
- An Account at its limit can't push tombstones either until a removal
  frees room. A removal is a request of its own, which the limit never
  refuses.
- 512 and 128 are estimates of what SQLite stores per row, not
  measurements. Changing them needs another migration to count the totals
  again.
- A Machine that asks for a Run while 1,000 wait gets `AccountFull`, and the
  message says how many are waiting.
