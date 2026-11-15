# The Fleet's connection is Noise IK over TCP, keyed by each Machine's X25519 key

Amends ADR 0190.

ADR 0190 gives an Environment in a Fleet a TCP port, and the handshake on it is the one new thing that has to be right. Each side must prove its Machine's key. A caller whose key isn't in the Fleet is dropped at the handshake, and a removed Machine is refused. A router added later must be able to carry the connection without reading it. The protocol behind the handshake stays ADR 0105's, with its exact version check, and every crate has to pass `deny.toml`.

## Decision

**The handshake is `Noise_IK_25519_ChaChaPoly_BLAKE2s`, through the `snow` crate.** Each Machine has one X25519 key in its Channel's keyring (ADR 0125, 0127), created when it first joins a Fleet. Its public key is the Machine's identity there. The caller knows the key of the Environment it calls from the Fleet list, and its first message carries its own key, encrypted to the Environment's. The Environment looks that key up in its list and closes the connection without sending a byte when it isn't there.

**A cleartext preamble carries the Fleet's wire version.** Before the handshake the caller sends `ensemblr-fleet` and a `u16` wire version. When the versions differ, the Environment answers with its own and closes, so the app can still say which side is older after a change to the cipher. The Noise prologue binds the preamble and the Channel's name, so a Release Machine never completes a handshake with a Dev one. The first message's payload stays empty, since IK's first message can be replayed.

**After the handshake, ADR 0105's protocol runs unchanged.** Its `Hello`, requests and frames travel inside Noise transport messages, each a `u16` length and up to 65535 bytes of ciphertext, cut and joined by an adapter. Each direction keeps its own nonce counter.

**An Environment listens on TCP 7362 for Release and 7363 for Dev,** dual-stack on every interface by default, as ADR 0190 says, and the user can narrow it to chosen addresses or turn it off. Both ports are unassigned at IANA. The port is a default that an Environment's settings can change.

**A removed key stays removed.** The Fleet list keeps each member's public key, its Machine's name and who added it, plus a tombstone for each removed key. Lists merge as the union of members minus tombstones, each time an app and an Environment connect, and a tombstone wins every merge. A Machine that joins again makes a new key.

**The code lives in a new crate, `apps/ensemblr/crates/ensemblr-fleet`.** It owns the preamble, the handshake, the stream adapter and the list's merge, and does no I/O beyond the stream it is given. The daemon owns the listener and the store.

## Considered options

- **Noise XX.** It needs no key in advance, but it shows the Environment's key to anyone who connects. IK's one precondition always holds here, because a Machine joins only through SSH or through a member that hands it the list.
- **TLS 1.3 with pinned self-signed certificates.** `rustls` is in the tree already. It needs custom verifiers on both sides, a certificate generator and validity dates that can expire, and it sends the server's certificate to any caller before the caller proves anything.
- **An SSH server in the daemon.** It brings `russh` and its crypto stack, a second generation of the RustCrypto crates beside the workspace's, and a second SSH implementation to keep secure.
- **WireGuard or a VPN of Ensemblr's own.** It needs privileges and a network interface, and the user already runs WireGuard for off site.

## Consequences

- The connection depends on `snow`, which hasn't had an independent audit. Its patterns follow the Noise specification and its tests use the specification's vectors.
- Changing the cipher or the pattern means a new Fleet wire version, and every Machine of a Fleet updates together.
- Anyone who reads the key from the file store on a headless Machine can act as that Machine in the Fleet until it is removed.
- A cloned disk or virtual machine image carries the Machine's key, so two Machines can share one identity. Removing either removes both.
- IK's first message has no forward secrecy. It carries no data, and the rest of the session has forward secrecy.
- On macOS, the system asks the user once to allow incoming connections for the daemon.
- A client that isn't Ensemblr, such as a browser, can't speak this connection. It would need TLS or a WebSocket in front.
