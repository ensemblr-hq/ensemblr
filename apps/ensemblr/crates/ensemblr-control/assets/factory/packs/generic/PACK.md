# Pack: generic

The repository is the source of truth for its own stack. Read it before you write anything.

## Find the stack

Read in this order, and stop guessing when two agree:

1. `AGENTS.md` / `CLAUDE.md`: stack, commands, conventions, forbidden actions.
2. `package.json` scripts and lockfile (the lockfile names the package manager), `Makefile`, `justfile`, `Cargo.toml`.
3. The CI config: the commands it runs are the ones that must pass.

Follow the repository's conventions where they differ from the factory's defaults. Add no new framework, package manager or styling system.

## Gates and scripts

- Gates are the `## Gates` table in `AGENTS.md`, which `adopt` filled from commands the repository already runs.
- Run the app with the repository's own dev script: the run script binds `${ENSEMBLR_PORT:-<framework default>}`, and a server you start yourself takes the port your brief gives.
- A framework that ignores `PORT` and has no port flag needs its config to read `ENSEMBLR_PORT`.

## Verification

`verify.method = "auto"`: an item with a UI gets the visual matrix in a browser (or the repository's own desktop driver); any other item is verified by tests and gates.

## Web repositories

Load `modern-web-guidance` before any HTML, CSS or client JavaScript. UI work matches the existing components and design tokens.

## Sanity repositories

Sanity schema deploys, dataset writes and production data are outside every factory run. A change may edit schema code; deploying it, migrating content or touching a dataset goes into the report as a follow-up, with the exact command the user would run.

## Greenfield on this pack

The target's `AGENTS.md` names three things, or pre-flight stops:

- the stack;
- a scaffold command;
- the audits the built app passes, with how each is run.
