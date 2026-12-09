# The Workspace links the Apple signing secrets again

Supersedes ADR 0171's rule that `.ensemblr/settings.toml` has no `[infisical]` block. The rest of ADR 0171 stands: signoffs and releases build the commit, not a checkout.

ADR 0171 left the block out so that only the `release` and `release-check` run scripts would see `APPLE_CERT_P12`, `APPLE_CERT_PASSWORD` and `APPLE_API_KEY`. The user has linked the project in the file again.

Amended by ADR 0221. GitHub now builds releases, so the release run scripts
use `just` directly. The Workspace's Infisical link still applies.

## Decision

`.ensemblr/settings.toml` has an `[infisical]` block for the "Apple Developer Secrets" project: project `a79a0de4-2054-4c44-8814-742f5ae80894`, environment `dev`, site `https://infisical.theswisscheese.com`. In a Workspace whose link the user approved (ADR 0175), Ensemblr puts the project's values in the environment of every terminal, script and compute-queue job it starts there. An agent Session's own process never gets them (corrected on 2026-12-09: this sentence said it did, and the code and its tests never did).

The `release` and `release-check` run scripts keep `infisical run`, so they still get the secrets on a Machine where the link isn't approved.

## Considered options

- Keep the block out, as ADR 0171 did. Only the two release scripts would see the secrets, and a hand-run `just notarize` or `just bundle` would still need `infisical run`.

## Consequences

- The risk ADR 0171 named is back. `just check` runs the build scripts and proc macros of about 1,100 third-party crates with the Developer ID certificate and its password in their environment, and any agent in the Workspace can print them with `env` from a terminal or a compute-queue job it starts. Ensemblr redacts the values from the output it reads, but an encoded copy (`env | base64`) gets through.
- `just notarize` and a hand-run `just bundle` with a Developer ID work from a Workspace terminal without `infisical run`.
