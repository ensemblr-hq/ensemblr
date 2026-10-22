# Log events are identified by Machine and sequence, and ordered by a hybrid logical clock

The daemon's history (ADR 0007) is an append-only log of events, and paired Machines replicate that log (ADR 0009). Each event gets its identity and its place in the order when it is first written, so sync needs no migration later.

- **Identity.** An event is identified by the Machine that wrote it and a sequence number. Each Machine numbers its own events 1, 2, 3 and so on, with no gaps, and nobody else ever numbers them. The pair is unique across every Machine forever. A Machine can then describe everything it holds as one number per Machine ("all of the Mac's events up to 4,812"), and sync only has to send what the other side is missing.
- **Timestamp.** Every event carries a hybrid logical clock (HLC) reading: milliseconds of wall-clock time plus a 16-bit counter, packed into one 64-bit integer. A Machine's clock never goes backwards, even when the system clock does, and it stays close to real time. When an event from another Machine arrives, the local clock moves past that event's reading, so whatever this Machine writes next sorts after it.
- **Order.** Events are ordered by HLC, then Machine id, then sequence number. Every Machine computes the same total order from the same set of events. Within one Machine, sequence order and HLC order always agree.
- **Projections.** Tasks, Projects, Automations, Runs and Outputs are projections: tables rebuilt by applying the log in that order. When two events set the same thing, such as two renames of one Project, the later one in the order wins. Rebuilding from an empty database gives the same projections as applying events as they arrive.
- **Payload.** An event's content is Concierge's own JSON, never Claude Code's stream-json. It is tagged with a group (Project, Task, Task activity, Automation) and a kind within the group, so new kinds can be added without a migration. A Machine running an older version keeps an event it can't read in its log and skips it in its projections and history, whether the group, the kind or one of its values is new. The projections record which version of the fold built them, and a Machine that upgrades rebuilds them on start, which is when it picks those events up. A new field gets a default, so older events still read; a change in what a field means gets a new kind.
- **Immutability.** Nothing updates or deletes an event once it is written. The database refuses both, and syncs every commit to disk, so a power cut can't lose an event whose number was already handed out and give that number to another.
- **Machine id.** The store creates the Machine id the first time it opens a database and keeps it there, so the id and the sequence numbers can never drift apart.

## Considered options

- **A UUIDv7 per event.** It is unique and roughly time-ordered, but the ids have no gapless count per Machine, so two Machines would have to compare whole sets of ids to find what each is missing. Its time order also comes straight from each Machine's wall clock, which can disagree between Machines by minutes.
- **A Lamport clock alone.** It orders events consistently but has nothing to do with real time. ADR 0009 says the newer change wins, and "newer" should mean what the user thinks it means.
- **Vector clocks.** They detect concurrent edits exactly, but they grow with every Machine and we have no use for that detail. History never conflicts, and for metadata the later edit winning is enough.

## Consequences

- A database copied to another computer would make two Machines share one id. Pairing in phase 18 has to refuse a peer with the same Machine id as itself.
- A Machine whose clock runs far ahead pulls everyone's HLC forward with its events. Phase 18 should refuse events stamped too far ahead of local time instead of adopting them.
- An event that arrives from another Machine can sort before events already applied here. Phase 18 then has to re-apply the projections from that point, or rebuild them, instead of applying the event on top.

Update (ADR 0065, 0066): there is no Pairing. Machines sync through a Sync server, which refuses a Machine id already signed in with another token (phase 18) and events stamped too far ahead of its clock (phase 19). A Collaborator's Machines get another Account's events only for the Tasks they share, with gaps in the numbering, so the server keeps a cursor per receiving Machine for them.

Update (ADR 0097): a Machine writes one stream for each Account it is signed in to and one for This Machine only, each under a Machine id of its own and numbered without gaps. Signing out of an Account deletes that Account's events from the Machine, the one delete the log allows.
