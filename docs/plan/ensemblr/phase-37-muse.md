# Phase 37: Muse Code, the fourth Harness

- Linear: [PS-526](https://linear.app/soldunov-dev/issue/PS-526)
- Depends on: [phase 12](phase-12-control-layer.md), [phase 19](phase-19-environments-and-the-fleet.md), [phase 20](phase-20-install-and-sign-in.md), [phase 36](phase-36-shared-memory.md)
- ADRs: 0324, which amends 0087, 0089, 0110, 0121, 0235, 0296 and 0299
- Crates: `ensemblr-muse` (new), `ensemblr-harness`, `ensemblr-codex`, `ensemblr-base`, `ensemblr-ui`, `ensemblr-sandbox`, all of Ensemblr's and Concierge's own except the Sync server's
- Protocol: version 106, Concierge's 58. `EVENT_FORMAT` and both stores' `user_version`: unchanged.

## Goal

A Session in Ensemblr and a Task in Concierge can run on Muse Code, with everything Codex offers there: models and thinking levels, resume, branches, control tools, Questions, steering, background work, goals, usage, Moves and Sync, install and sign-in. No tool call runs without the daemon's answer.

## What each part does

- **The driver.** `ensemblr-muse` runs `muse serve` and turns MSP into the shared events.
- **The gate.** Codex's relay holds each call; a second hook, answered by the daemon over MSP, lets through only what the relay allowed. Repository hooks are switched off. A start that can't prove both hooks on a throwaway session fails, and so does one with a plugin's hook.
- **The shared pieces.** The JSON-RPC lines and the hook relay moved from `ensemblr-codex` to `ensemblr-harness`.
- **Ensemblr.** Readiness, catalogue, setup, policy, Moves, delegation and titles know the word `muse`. Settings → Harnesses has a Muse Code tab, the wizard a fourth card.
- **Concierge.** A data folder per Task, the sandbox's reach, Sync, storage, a third Setup card and the CLI. Storage counts the shared Muse model data once and keeps it when a Task is deleted. Shared diagnostics omit pending sign-in codes and pages.
- **Contributor mode.** Both apps say that Meta may train on the content, and can turn it off for their own Sessions and Tasks. No settings layer can turn it on.

## Where it stands

Built in both apps. Proven with Muse 1.5.5 and a local fake model on macOS and Linux: both hooks together, repository hooks switched off, our session ids, resume from the two kinds of file, sign-in with a private data folder.

Open:

- a refreshed sign-in inside Concierge's sandbox: on Linux Muse can't save one there (ADR 0324), and a real refresh is untested on both platforms;
- reasoning text on a larger model, and a real quota error;
- `just check`, both signoffs and `just bench`.

## Test strategy

- The driver: one test per recorded fixture, and a scripted `muse` for starts, deaths and timeouts.
- The gate: the real CLI against a local fake model, with a file that must not exist after a refusal. Killed shell, rewriting hook, a plugin's hook, a hooks file added between two starts, a child's call, a working folder reached through a link. Set `MUSE_CLI_TESTS=1`.
- Both daemons: a scripted `muse` through setup, a Session or Task, resume and the policy tables. Ensemblr's also covers the device-code sign-in, a refused write and an allowed control call in Plan Mode, and Contributor mode on the Session's, the title's and the model list's processes. Moving a Muse Session is covered by the path tests alone, not by a scripted daemon Move.
- The sandbox: escape tests for Muse's login and data, the keychain, the linked Skills, another Task's folder and a planted `.muse`.
- The apps: the catalogue test in eleven languages, and scenes at the smallest window.
- Live, opt-in, on the user's plan: Ensemblr's `just ensemblr-test-live-muse` sends six prompts, plus a title for each Session when only Muse is ready. Concierge's `just test-live-muse` sends one prompt. Both run with Contributor mode off.

## Known limits

ADR 0324 lists them under Consequences. In short: the gate rests on undocumented switches; a dead daemon can let a waiting call run; a goal takes no token budget; a used-up plan may be known only by its words; on Linux a Concierge Task below Full access can't save a refreshed sign-in.

## Out of scope

Muse's workflows, voice, video and 3D tools, sharing a session with `muse attach`, reading the user's own Muse history, and a paste field for an API key.

## Done when

The parity table's rows hold in both apps against the installed `muse`, on macOS and Linux; the tests above pass; and then `just check` and both signoffs pass.
