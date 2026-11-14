# An app reaches an Environment on another Machine over SSH or over the Fleet's connection

Amends ADR 0105.

ADR 0189 has the app connect to every Environment it works with. ADR 0105 gave the daemon one way in, a Unix socket that admits only its own user, chosen because it needs no port and no token. An Environment on another Machine needs a route across the network and a way to know the caller is the user. The user's Machines share a home LAN, are reached off site over WireGuard, and include a headless server. A phone app comes later, with a router that carries its connection.

## Decision

**There are two routes, and the first version builds both.**

**SSH: the user adds an Environment with a host, a user, and a key or a password.** The app logs in over SSH and talks to that Machine's daemon through its Unix socket, starting the daemon if it isn't running. The daemon's same-user check is the whole check (ADR 0105), because whoever can log in as the user can already do everything the Environment can. Each app keeps its own list of SSH Environments, added one by one. A password stays in the keyring of the Machine it was typed on (ADR 0125) and is never sent to an Environment. The app never installs Ensemblr on the other Machine.

**The Fleet: one user's paired Machines, on a connection of Ensemblr's own.** Each Machine in a Fleet is known by a key of its own, so its address can change. An Environment in a Fleet listens on a TCP port and speaks the same protocol as on the socket, encrypted, with each side proving its key to the other. A caller whose key isn't in the Fleet is dropped at the handshake.

**A Machine joins a Fleet once.** In the first version it joins from an Environment the app added over SSH. "Add to my Fleet" puts the app's Machine and that Machine in one Fleet, and the SSH login is what shows both are the user's. A Machine that later does the same with any member reaches every Environment in the Fleet with no further step. The list of members travels with the Machines: an app and an Environment compare lists each time they connect. A typed code, for a Machine with no SSH such as a phone, comes with the phone app.

**Any Machine in a Fleet can remove another.** The Environments it reaches drop the removed Machine at once. One that is off learns of it the next time a Fleet Machine connects, and trusts the removed Machine until then. Every Machine in a Fleet is trusted equally. A paired app can open a terminal on the Environment, so a narrower grant would protect nothing.

**An Environment listens only after its Machine joins a Fleet.** From then on it listens on every interface by default. The user can narrow that to chosen addresses, or turn it off on a Machine that only reaches out.

**An Environment has several addresses, and the app uses the first that answers.** The Environment reports the addresses of its own interfaces, and the user can add a hostname by hand. Nothing guesses whether an address is a LAN, a VPN or public. At home the LAN address answers, and off site the WireGuard one does.

**The app and the Environment must be on the same protocol version.** ADR 0105's exact handshake stays on both routes. A mismatch says which side is older.

**A router comes later and carries the Fleet's connection.** A phone can't use SSH and can't always dial an Environment. A server will pass the connection between the two without being able to read it. The connection is encrypted end to end and keyed by Machine from the start for that reason.

## Considered options

- **SSH only.** Nothing new to secure and no port to open. Every Environment would need an SSH server, which a Mac has off by default. Being in the Fleet would mean having an SSH login, and a phone or a router couldn't use it.
- **The Fleet's connection only.** One route to keep working. A server the user already logs in to would need pairing before its first use, and joining would need another way in.
- **Every app pairs with every Environment separately.** Each pairing could be revoked alone. Four Machines would need up to twelve pairings.
- **A one-time invite that a member shows and the new Machine enters.** It works without SSH. The user found the SSH button simpler, so the invite waits for the phone.
- **Scoped grants for each Machine.** A Machine that may operate a terminal can give itself anything else, so the scopes would be decoration.
- **A window of compatible versions.** An updated app could keep using an Environment one release behind. Every protocol change would then have to stay backward compatible, while the protocol still changes often: it is at version 26.
- **Listening only on private address ranges, decided automatically.** Guessing what kind of address an interface has fails on VPNs, virtual adapters and IPv6.

## Consequences

- ADR 0105 chose a Unix socket so the daemon needed no port and no token. A Machine in a Fleet now has a port, visible on any network that Machine joins, and the handshake is the one new thing that has to be right. A Machine that never joins a Fleet opens nothing.
- The handshake and its cipher are chosen in the phase, from crates `deny.toml` accepts, and written up as an ADR before code depends on them.
- After a release, an Environment can't be used from an updated app until it is updated too.
- A Mac needs Remote Login on to be added over SSH. Once it is in the Fleet, SSH is no longer needed to reach it.
- A lost Machine stays trusted by an Environment that was off when it was removed, until that Environment next hears from the Fleet.
- Each Channel has its own keyring and paths (ADR 0127), so Release and Canary on one Machine hold separate keys, and each Channel's Machines form a Fleet of their own.
- "Open in" for a Workspace on another Machine starts the editor on the user's Machine through the editor's own SSH mode. It needs SSH details for that Environment even when the app reaches it through the Fleet, and it is hidden without them.
