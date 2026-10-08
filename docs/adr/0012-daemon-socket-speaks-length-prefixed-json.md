# The daemon socket speaks length-prefixed JSON

Clients talk to the daemon (ADR 0003) over a Unix socket at `$XDG_RUNTIME_DIR/concierge/daemon.sock`. Each message is one frame: a 4-byte big-endian length, then that many bytes of JSON. A frame larger than 16 MiB, or an empty one, is refused before anything is allocated for it. The JSON is serde's rendering of the types in `concierge-protocol`, with tagged enums (`"type": "send_message"`) and domain values written as words (`"approval_mode": "auto"`, ids as UUID strings).

Every connection opens with a handshake. The client sends `{"protocol": N, "client": "..."}` and the daemon answers `{"outcome": "welcome", ...}` or `{"outcome": "rejected", "protocol": M, "reason": "..."}` and closes the connection. These two messages never change shape, whatever else does. Any client and any daemon can therefore read each other's handshake, so a version mismatch ends in a sentence the user can act on, not a hang or a decoding error. Both sides give up on a handshake after five seconds, which covers a client pointed at something that isn't a Concierge daemon. The daemon accepts only a client on its own protocol version. Both ship together, so there is no range to negotiate yet.

After the handshake the client sends requests, each with an id it picks, and the daemon answers each under the same id. A subscription (one Task's events, or the Task list) is identified by the id of the request that opened it. The client registers that id before it sends the request, so an update that arrives ahead of the response still has somewhere to go.

## Considered options

- **postcard, or another compact binary encoding.** Frames would be smaller and quicker to encode, but neither matters at this volume: a local socket carrying text deltas and history pages. postcard isn't self-describing, so a mismatch between two builds decodes into the wrong values instead of failing, and the handshake would need a second encoding to stay readable across versions. JSON can be read with `socat` while debugging. The Swift app reaches the daemon through `concierge-client` and UniFFI (ADR 0003), never through the wire format, so there is no second language to keep a binary schema in step with.
- **Newline-delimited JSON.** It is simpler to read, but a reader has to scan for the newline and can't refuse an oversized message until it has buffered it. A length prefix says up front how much is coming.
- **JSON-RPC 2.0.** The request and response half is close to what we built, but JSON-RPC has no subscriptions, and its error and batching rules are more than an internal protocol with one implementation per side needs.

## Consequences

- Any change to a message after the handshake bumps `PROTOCOL_VERSION`, and a daemon and a client on different versions refuse each other. A UI update that ships without a daemon update tells the user to restart the daemon.
- Messages are bigger than a binary encoding would make them. A history page holds at most 500 entries, and the daemon ends a page early once its encoded entries reach about 8 MiB. Each entry's message text, tool input and tool output is capped at 1 MiB, with a note saying how much was cut. That keeps every page under the 16 MiB frame limit, even for a Task whose tools read large files.
- The socket's directory is mode 0700 and every peer's uid is checked with `SO_PEERCRED`, so the format needs no authentication of its own. Machines sync (phase 18) runs over a different transport with its own ADR.
