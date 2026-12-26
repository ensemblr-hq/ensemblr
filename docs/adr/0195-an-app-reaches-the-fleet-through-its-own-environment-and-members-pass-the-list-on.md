# An app reaches the Fleet through its own Environment, and members pass the list on

Amends ADR 0192. Amended by ADR 0259: after the list, the same connection exchanges accounts and Secret rows, and every member also calls the others every ten minutes. Amended by ADR 0276: the list also carries which Machine runs the Fleet's automations.

ADR 0192 fixes the handshake between two Machines of a Fleet and leaves open who runs it for an app. The app is not a Machine of its own. It runs beside the daemon of the Machine it is on, and it already reaches every Environment through a `Dial` (ADR 0193). Three things were still open. The Machine's key has to stay somewhere, and it must not need a second keyring prompt. A Machine that joins through one member has to learn how to reach the others. A removal has to reach a headless Machine that nobody opens an app on. The protocol goes from 29 to 30 for the Fleet's requests, and this ADR records what those requests mean.

## Decision

**The app never holds the Machine's key. Its own Environment's daemon dials for it.** The daemon listens on a second Unix socket, `fleet.sock`, beside its main one, with the same check that the caller is the same user. The app's Fleet route connects to it and sends one JSON line that names the member: its key, its addresses and its hostnames. The daemon dials TCP, runs the Noise initiator with its own key, and answers with one JSON line, either `open` or a failure. After an `open` the socket carries the Fleet connection's bytes in both directions and nothing else. The app then runs ADR 0105's `Hello` through it, as on any other route.

The tunnel copies bytes and reads none of them, so it is not the relay ADR 0189 rejected. The daemon never sees a request that crosses it.

**Each member's entry carries its own reach.** An entry holds the member's `EnvironmentId`, the addresses it listens on, its hand-added hostnames, its port and a `revision`. Only that member writes these fields and only it raises the `revision`. The key and `added_by` never change. When two lists hold an entry for the same key, the merge keeps the one with the higher `revision`, and at equal revisions the one whose JSON sorts first, so both sides pick the same entry. A Machine that joins through one member learns how to reach the others from the list.

**A member that changes its list passes it on.** After a merge or a removal that changes its list, a daemon waits 500 ms for further changes, then dials every other member it can reach, once, and sends `Merge`. A merge that changes nothing passes nothing on, so a list that has converged goes quiet. A member that is off learns the list the next time anything connects to it. The daemon writes these frames with the protocol's own codec and does not depend on `ensemblr-client`.

**The answer to a different Fleet version is a zero length, then the version.** ADR 0192 says the responder answers a mismatched preamble with its own `u16` and closes. The caller sends its first Noise message right after the preamble, so the first `u16` it reads back is either a Noise length or that answer. A Noise message is never empty. The responder therefore writes `0x0000` and then its version, and the caller can tell the two apart.

**A Machine that is removed leaves the Fleet.** When a daemon finds its own key among the tombstones of a merge, it deletes the key, clears its list and stops listening. Joining again makes a new key, as ADR 0192 says.

## Considered options

- **The app holds the key.** The app would dial TCP itself. The key would then sit in two processes. On macOS a keychain item that the daemon created asks the user again when the app, a different executable, reads it, and an ad hoc build asks after every rebuild. The CLI on a headless Machine would need its own route as well.
- **Members learn the list only when something connects to them.** This needs no passing on. A headless Machine would keep admitting a removed key until someone opened a connection to it, so a removal could stay undone for as long as nobody did.
- **The Fleet's connection ends at the daemon, and the app asks it to run each request.** The daemon would then understand every request the app can make, and the Fleet would have a second protocol next to ADR 0105's.

## Consequences

- The app's own Environment has to be running for any Fleet route. Part B already assumes that for its own Environment's row.
- An app on a phone has no daemon beside it. It will need its own key and its own dial, which belong to the phone app's phase.
- `fleet.sock` is another local surface. Anyone who runs as the user can ask the daemon to open a connection to any member, as they can already send that daemon any request on its main socket.
- A member's entry can be out of date until that member connects and passes its list on. The daemon tries a member's addresses first and its hostnames next, and an address that now answers for another Machine closes at the handshake.
- A daemon dials every other member after each change. That is cheap for a Fleet of a few Machines. A larger one would need a smarter fan-out.
- A tombstone stays in every list for good, as ADR 0192 says, so lists only grow.
