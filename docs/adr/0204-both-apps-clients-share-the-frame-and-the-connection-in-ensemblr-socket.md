# Both apps' clients share the frame and the connection in `ensemblr-socket`

Concierge's and Ensemblr's daemon sockets speak the same wire: length-prefixed JSON frames (ADR 0012), which Ensemblr's daemon took up in ADR 0105. Each protocol crate had its own `frame.rs`, and each client its own `connection.rs`. The whole-repo audit of November 2026 found the two pairs nearly the same: 170 of about 200 lines in the frames, 314 of about 450 in the connections. It also found a fix that had landed in one copy only. Ensemblr's client failed a request too large to frame on its own, while Concierge's writer took it for a dead socket and closed every route, until the fix was ported by hand.

## Decision

**A shared crate, `ensemblr-socket`, holds what both sockets share.** Its `frame` module is the frame both apps had: a 4-byte big-endian length, then the JSON, at most 16 MiB (`MAX_FRAME`), with `FrameError` and the four functions that read and write frames and messages. No byte on either wire changed. `concierge_protocol::frame` and `ensemblr_protocol::frame` re-export it, so the crates that import them didn't change.

**A client's side of a connection is `ensemblr_socket::Connection`.** It owns the routes from request ids to the callers waiting on them, the ids themselves, the writer and reader tasks, delivery to subscriptions and the dropping of one that falls behind, the close, the guard that ends a subscription when the call that opened it is dropped, and the rule that a request that can't be framed fails alone. It is generic over one trait, `Protocol`. The trait names a protocol's request, response, failure, update and frame types, and says how to frame a request, which request ends a subscription, where a frame from the daemon goes, and which failure a request that couldn't be framed gets. Each client implements it for its own protocol. Each client's `connection.rs` keeps what is its own: how it dials (a Unix socket for Concierge, a `Dial` for Ensemblr), its handshake, its `ClientError`, and for Concierge the request timeout and the requests it leaves unlimited.

**This amends ADR 0102's account of what is shared.** ADR 0102 named the mechanisms Ensemblr would share with Concierge: the Harness drivers, the sandbox, the event log and the Sync server. The socket's frame and a client's connection are shared now too. Each daemon keeps its own socket and connection code.

**The frame is outside `ensemblr-protocol`'s fingerprint.** ADR 0174 holds Ensemblr's `PROTOCOL_VERSION` to a hash of `ensemblr-protocol/src`, and the frame no longer lives there. A change to the frame therefore raises both protocols' versions by hand. Moving the frame out changed the fingerprint, so Ensemblr's version went from 36 to 37. Concierge's stays at 47, since nothing on its wire changed.

**Concierge names both causes when a request can't be framed.** Its failure said "the request is too large to send", which was wrong for a request that couldn't be encoded. It now says "the request couldn't be sent: it is too large, or it couldn't be written as a message".

## Considered options

- **Keep both copies and port each fix by hand.** That is how Concierge went without the fix for an oversized request.
- **Share the frame only.** The connection, where the missing fix was, would still be two copies.
- **Move `ClientFrame`, `ServerFrame`, `Outcome` and `RequestId` into the shared crate as generic types.** Each protocol would lose those types as its own, and a change to their shape would change both wires at once. The trait maps each protocol's own types instead.

## Consequences

- A fix to the frame or to a client's connection lands once, for both apps.
- A request given up on, by Concierge's timeout or by a dropped future, stops waiting for its answer at once, in both clients. Ensemblr's client used to keep the route until the answer came. A late answer is dropped either way.
- Ensemblr's daemon needs a restart after this change, as after any raise of its version.
- Whoever changes `ensemblr-socket`'s frame raises both versions: no test catches it.
