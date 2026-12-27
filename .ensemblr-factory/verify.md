# Verify checklist

Answer every line that applies as `PASS`, `FAIL: <reason>` or `UNVERIFIABLE: <reason>`, with a path to the evidence. Ids never change; a new line takes the next free number.

## Always

- V1: every local gate in the Gates table of `AGENTS.md` passes on the head commit. Proof: each gate's command and exit code.
- V3: `.env.example` lists every environment variable the change adds for a person to set. Proof: the diff of `.env.example` beside the new environment reads.
- V4: no secret and no environment-specific URL is hardcoded. Proof: the diff.
- V5: every line of the item's checklist is answered. Proof: the verdict file, one answer per checklist line.

## UI

- V10: The changed view is captured in both themes, per reachable state, at each width of the matrix, or at its scene's own sizes when those differ; every shot is opened and passes. Ensemblr: `ENSEMBLR_PACK=review ENSEMBLR_SCENES=<prefix> just ui-snapshots-fast ensemblr`; leave `ENSEMBLR_PACK` out for a scene that is Linux-only or has a fixed size, which the review pack skips. Concierge: `CONCIERGE_SCENES=<names> just ui-snapshots-fast concierge`. A reachable state without a scene gets one. Proof: screenshots and `verdict.md`.
- V11: Every new action works from the keyboard and shows focus. Proof: a `focus` capture or the UI test that presses the keys.
- V12: Colors and sizes come from the theme and component sizes, with no literal color. Proof: the diff.

## test

- V13: A new or changed view has a UI integration test that drives its main action. Proof: the test file and the run.

## build

- V14: The changed app builds with its `ui-snapshots` feature and renders its scenes without a panic. Proof: the output of the V10 run.

## Visual matrix

A change that touches one of these paths is a UI change: every width, state and theme it can reach gets a screenshot and a verdict.

- Paths: `apps/ensemblr/crates/ensemblr-app/src/ui/**`, `apps/ensemblr/crates/ensemblr-app/src/strings/**`, `apps/ensemblr/crates/ensemblr-app/locales/**`, `apps/ensemblr/crates/ensemblr-app/assets/**`, `apps/concierge/crates/concierge-app/src/ui/**`, `apps/concierge/crates/concierge-app/locales/**`, `crates/ensemblr-ui/src/**`, `crates/ensemblr-ui/locales/**`, `crates/ensemblr-ui/assets/**`
- Widths: 960, 1440, 2560; a scene with other sizes, such as a fixed one or most of Concierge's, is captured at its own
- States: default, hover, focus, open, loading, empty, error
- Themes: light, dark
