# The Sync server bounds push sockets, counts events against an Account's limit, and limits wrong codes per day

Amended by ADR 0202: an event is charged for its row, key, sealed keys and blobs as well as its payload, and a tombstone keeps the charge of its row and key. The text below is kept as the record of the earlier decision.

An audit of the Sync server found three ways one signed-in Account, or one
stranger, could use up what every Account shares. Sign-ups stay open by
default, so anyone who can receive an email can get an Account, and these
limits have to hold for an Account nobody vetted.

- A push socket whose Machine stopped reading held its loop in a send that
  never finished, so the ping rule never ran, while the hub queued every new
  push for it without bound. Nothing limited how many sockets one Machine
  opened.
- `[limits] account` counted blobs and Published copies but not events, so a
  Machine could post 32 MiB batches until the disk was full, and many posts
  at once each held a whole batch in memory.
- The per-address limits on sign-ins reset every 15 minutes and each new
  code got five fresh tries, so a patient guesser got about a thousand
  guesses a day at one address.

## Decision

**A Machine keeps at most four push sockets, and each socket's queue holds
64 messages.** Opening a fifth drops the oldest. A push that finds a socket's
queue full drops that socket instead of waiting: a push only tells the
Machine to ask, so it loses nothing it won't pull when it connects again.
Every send down the socket, pings and the closing frame included, gives up
after one push interval, and a socket whose send gave up is closed.

**An Account's events count against its limit.** What counts is the bytes
their payloads take as the server stores them, the base64 text. Each stream
in `event_heads` keeps its own total, so a batch is checked without adding
up the log, and removing a scope or a Task for good takes its tombstoned
payloads off the total. A batch that would take the Account over its limit
is refused whole with `AccountFull`, the error blobs already answer with.
Blob uploads and Published copies count the events too. An Account has at
most four event batches being read and stored at once, the same cap its
blob uploads have, and the permit is taken before the body is read.

**Thirty wrong codes for one address in 24 hours hold that address until
the oldest of them is a day old.** Only a sign-in the server answers with
`WrongCode` counts, from the app's sign-in or a Published copy's. The rule is
checked before the 15-minute ones and refuses with `RateLimited`, the right
code included. Like the other limits, it is kept in memory.

## Considered options

- **Close sign-ups by default.** It would keep strangers off a new server,
  but a person running a server for their household would have to find the
  setting first, and an Account they invited could still do all of the
  above. The operator can still close them in `config.toml`.
- **Lock an address until the operator unlocks it with the CLI.** Guessing
  would stop for good, but anyone could lock anyone out until the operator
  noticed.
- **Keep only the 15-minute windows.** About a 30% chance of guessing one
  address's code in a year of steady guessing.
- **Sum the events' payloads at each batch.** No total to keep right, but
  each batch would read the Account's whole log.

## Consequences

- A year of steady guessing at one address succeeds about 1% of the time
  instead of about 30%.
- Anyone who knows an address can now hold its sign-ins for up to a day
  with 30 wrong codes, which takes six codes mailed to that address. ADR
  0070 accepted 15 minutes.
- An Account at its limit can't add events until it removes something.
  Ensemblr's daemon shows that as a full Account. Concierge's shows the
  server's message as a failed push and tries again later.
- A slow but working connection that takes a full push interval to take one
  small message is closed, and its Machine connects again.
