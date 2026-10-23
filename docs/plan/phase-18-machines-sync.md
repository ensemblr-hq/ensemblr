# Phase 18: Sync server and Accounts

- Linear: [THE-250](https://linear.app/theswisscheese/issue/THE-250)
- Milestone: M6 Machines sync
- Depends on: [phase 12](phase-12-release-gate.md)
- ADRs: 0003, 0009 (superseded), 0011, 0024, 0065, 0068, 0070
- Crates: new `concierge-server`, `concierge-sync` and `concierge-event`,
  `concierge-store`, `concierge-daemon`, `concierge-app`, `concierge-cli`

Changed by [THE-310](https://linear.app/theswisscheese/issue/THE-310)
(ADR 0097, 0098): a Machine signs in to several Accounts, one per Sync
server, and the server holds only what the Machines encrypted.

Changed on 2026-10-23 (ADR 0099, 0100): a new Chat asks for its Account only
once the Machine has two, and the user can give each Account an Alias.

Changed on 2026-10-13: Machines no longer pair and sync peer to peer. They
sign in to an Account on a Sync server the user runs (ADR 0065). This phase
builds the server and Accounts; [phase 19](phase-19-sync-through-the-server.md)
syncs through it.

Built on 2026-10-13 as ADR 0070 records. Signing up and signing in are one
flow: a code goes to any allowed address, and the first sign-in makes the
Account. The event types moved to a crate of their own, `concierge-event`. The
image is built on GitHub after all, the exception ADR 0068 left to this phase.

## Goal

A user runs a Sync server, signs up for an Account from the Concierge app,
and signs a second Machine in to the same Account. Nothing but the Account
syncs yet.

## Work

- `concierge-server`: one Rust binary storing its data in SQLite. It speaks
  plain HTTP for a reverse proxy to put TLS in front of, and listens only on
  loopback unless its config says otherwise.
- The server's TOML config: allowed email domains, whether sign-ups are open,
  SMTP, who can open Published copies, and the size limits per file and per
  Account.
- The server's CLI, run on its host: list and remove Accounts and Machines,
  unpublish a Published copy.
- Sign-up and sign-in with an emailed six-digit code that expires after ten
  minutes. Rate-limit code requests and sign-ins per address and per IP.
  Refuse an address outside the allowed domains, and any new Account while
  sign-ups are closed.
- A long-lived token per Machine. Refuse a Machine id that is already signed
  in with another token (ADR 0011).
- `concierge-sync`: the wire types between the daemon and the server, and the
  daemon's client for them. HTTPS requests, plus one WebSocket per Machine for
  what the server pushes.
- The daemon: sign up, sign in, sign out, list the Account's Machines and sign
  one out, as requests the UIs and the CLI share.
- Settings in the app: a section to enter the server's address and an email
  address, type the code, list the signed-in Machines and sign one out.
- Move the event types out of `crates/concierge-store/src/event.rs` into a
  crate the server can use without the daemon's store: `concierge-event`. The server reads
  events to decide which Collaborators get them and to render Published
  copies.
- Packaging: a Docker image the release workflow builds from a
  `server-v<version>` tag, apart from the app's `v<version>` tags (ADR 0024),
  and a package and NixOS module in the flake.
- Add the new crates to the layout in `AGENTS.md`.

## Done when

- A server started from the Docker image, and one started from the NixOS
  module, each accept a sign-up from the Linux app, with the code delivered
  over SMTP.
- An address outside the allowed domains is refused, and so is every sign-up
  while sign-ups are closed.
- A second Machine signs in to the same Account, each lists the other, and one
  signs the other out.
- The server's CLI removes an Account and its Machines.
