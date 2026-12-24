# The factory engine is vendored, and runs on the host's Node

The repository follows the ensemblr-factory repo contract. Its maintenance
runner is `local`: an Ensemblr automation, `factory-dispatch`, runs the
factory's engine every 15 minutes on the Machine where the user enables it.

## Decision

The engine is committed as one bundled file,
`.ensemblr-factory/engine/cli.mjs`, written by the factory's `contract write`
and moved only by its `--upgrade-engine`. It is a build of another
repository, marked `linguist-generated`. The npm packages bundled into it
are MIT, BSD-3-Clause or ISC, licenses `deny.toml` also accepts, and keep
their license texts in `.ensemblr-factory/engine/THIRD_PARTY_LICENSES`. No
gate checks them: cargo-deny sees only Cargo crates. An engine upgrade checks
the new bundle's licenses by hand and regenerates that file.

The automation runs `node` from the host, not from the Nix dev shell. The
engine drives the factory, not this repository's build: it needs no tool the
dev shell pins, and the factory plugin that writes it runs on the same host
`node` (22 or later). Node stays out of `nix/devshell.nix`, so contributors
who never run the factory don't build it.

## Considered options

- Run the engine from the factory plugin's install path. Rejected: the path
  differs per Machine and per install, and the factory's contract fixes the
  automation's command to the vendored copy.
- `nix develop -c node …` with Node in the dev shell. Rejected: every tick
  would enter the dev shell, and the shell would grow for a tool only the
  factory uses.
- Runner `ci`, where GitHub Actions runs the engine. Rejected by ADR 0019:
  CI compiles nothing, and the factory's CI runner builds and tests there.

## Limits

The Machine that runs `factory-dispatch` needs Node 22 or later on `PATH`.
ensemblr-factory has no license file of its own yet. It needs one compatible
with Apache-2.0 before this repository goes public.
