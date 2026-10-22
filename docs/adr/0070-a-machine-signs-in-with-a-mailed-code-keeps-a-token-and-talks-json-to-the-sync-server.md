# A Machine signs in with a mailed code, keeps a token, and talks JSON to the Sync server

ADR 0065 decided that Machines sync through a Sync server the user runs, that an Account proves its email address with a one-time code, and that each Machine keeps its own long-lived token. Phase 18 builds the server and Accounts. This records how the two sides talk, how the code becomes a token, and where each side keeps what.

## Decision

**One flow signs up and signs in.** The user gives a server and an email address, and the server mails a code to any address its allowed domains take. Its answer says whether the address has an Account yet, so the app can say "Signing in makes a new Account". The Account is made when the code comes back, if sign-ups are still open then. The user never has to know whether they already have an Account on that server.

**The API is JSON over HTTP under `/v1/`, plus one WebSocket per Machine.** `concierge-sync`'s `wire` module defines every path and body, and both sides build on it. The server is `axum`, on the hyper, hyper-util and tower already in the tree. The daemon makes its requests with `ureq`, already there for dictation's download, on a blocking thread, and opens the socket with `tokio-tungstenite`, the version axum's own WebSocket support uses. Both use rustls over ring, as the rest of the tree does. The daemon talks `https://` to any host and plain `http://` only to this computer's loopback, for testing and a server on the same Machine. Every refusal is a JSON body with a kind and a sentence a person can act on, and the daemon passes that sentence to the UIs. In phase 18 the socket carries one message: this Machine was signed out.

**A code is six digits that work once, for ten minutes.** The server keeps only a hash of the address and code, keyed with a secret it makes when it starts and keeps in memory, so a copy of the database doesn't give away the codes waiting in it. A restart retires them. Asking again replaces the code, and five wrong tries burn it. Code requests and sign-ins are rate-limited in memory per address and per IP, an IPv6 client counting by its /64, and the whole server mails at most 200 codes an hour. When the request comes through a proxy the config lists in `trusted_proxies`, loopback by default, the IP comes from `X-Forwarded-For`, and `X-Real-IP` is never read.

**A token is 32 random bytes, and only the Machine holds it.** The server stores its SHA-256 and finds the Machine by it. The daemon keeps the token, the server's address and the Account in `account.json` in its data directory, readable only by the user, and never in the store: the store is the log Machines replicate in phase 19, and a token there would travel with it. A Machine id that is already signed in is refused whatever token comes with it (ADR 0011), so a token the server issued must never be lost on the way and signing out has to reach the server. The daemon makes the sign-in request and saves its answer in a task of its own, which a client closing mid-request can't cancel. When the server can't be reached to sign out, the daemon stays signed in and says so. The user can still sign out on this Machine only, for a server that is gone for good; the server, if it comes back, keeps listing the Machine until another Machine or the operator signs it out.

**The operator's CLI edits the server's database directly.** `concierge-server accounts remove` and the other commands open the same SQLite file, so they work whether or not the server runs. The server checks each open socket's token every 30 seconds, so a Machine removed from the command line hears it is signed out within half a minute. Through the API, it hears at once.

**The server has its own version, and GitHub builds its image.** Its crate sets `version` itself instead of taking the workspace's, because it releases on `server-v<version>` tags apart from the app (ADR 0065). It is the only crate that does. ADR 0068 moved the app's releases onto the developer's machines and left the server's image to this phase. A workflow on GitHub builds it from `packaging/server/Dockerfile` when a `server-v<version>` tag is pushed, and pushes it to the GitHub Container Registry. It needs no secret beyond the workflow's own token, it builds in a clean container wherever it runs, so a warm Cargo cache on a developer's machine buys nothing, and a public runner leaves a record of what built the published image. That makes it the exception to ADR 0019 and ADR 0068 that ADR 0065 planned. The flake also packages the server, with a NixOS module.

**The log's event types live in `concierge-event`.** The server reads events in later phases, to pass a shared Task's events to Collaborators and to render Published copies, and it shouldn't link the daemon's store to do that. The event types, their HLC and their JSON form moved out of `concierge-store` into a crate of their own, which the store and the daemon import directly.

**Computer use can't sign a Machine in.** While a session runs, the daemon refuses to send a code or sign in, as it refuses a Claude Code sign-in. Claude's pointer could otherwise sign the Machine in to someone else's server, which would get its Tasks once Machines sync.

## Considered options

- **Separate sign-up and sign-in requests.** The user would have to remember whether they have an Account on this server, and the wrong guess ends in a refusal. ADR 0065 describes a single flow.
- **The token in the store's database.** It would sit next to the replicated log, one mistake away from syncing.
- **reqwest for the daemon's requests.** It brings a second HTTP client stack for a handful of small requests that `ureq` already makes.
- **hyper alone on the server.** Fewer new crates, but routing, extractors and the WebSocket upgrade would be written by hand. axum adds little on top of what the tree already has.
- **An admin socket for the CLI.** The CLI could then sign a Machine out at once even when the change comes from the host, but the server would need a second, privileged listener. Thirty seconds is soon enough for an operator's command.
- **Build and push the image from the developer's Linux machine**, as `just release` does the app (ADR 0068). That machine would need a registry token, and the image builds in a fresh container either way.
- **Rate limits kept in the database.** They would survive a restart, but restarts are rare and the operator's own doing, and the server-wide cap bounds the mail either way.
- **Let a fresh sign-in replace a Machine's token.** A Machine that lost its token could then sign in again on its own, but a copied database signing in with a valid code looks exactly the same, and ADR 0011 refuses that.

## Consequences

- The answer to a code request tells anyone who asks whether an address has an Account on that server. The rate limits slow that down. For a server a person or a team runs for themselves, saying "this makes a new Account" is worth more than hiding it.
- A Machine that loses `account.json` while still signed in can't sign in again until another of the Account's Machines, or the operator, signs it out. The refusal says so.
- Anyone who knows an address can burn its code with five wrong tries and use up its sign-ins for 15 minutes. That is the price of limiting per address.
- The daemon trusts Mozilla's root certificates only, as `ureq` and the socket are built. A server behind a certificate from a private CA can't be reached yet.
- The server can't tell a Machine's clock from its own until phase 19 sends events, so nothing here refuses a clock that runs ahead.

Update (ADR 0097, 0098): `accounts.json` replaces `account.json` and holds every Account the Machine is signed in to, each with its token, its stream's Machine id and its Account key. Signing in to an Account that already exists takes its Recovery key as well as the code, and signing out its last Machine deletes the Account.
