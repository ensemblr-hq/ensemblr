# Verify checklist

Answer every line that applies as `PASS`, `FAIL: <reason>` or `UNVERIFIABLE: <reason>`, with a path to the evidence. Ids never change; a new line takes the next free number.

## Always

- V1: every gate in `.ensemblr-factory/config.toml` passes on the head commit. Proof: each gate's command and exit code.
- V2: no new commit carries AI attribution. Proof: `git log origin/master..HEAD --format='%an%n%B'`.
- V3: `.env.example` lists every environment variable the change adds. Proof: the diff of `.env.example` beside the new environment reads.
- V4: no secret and no environment-specific URL is hardcoded. Proof: the diff.
- V5: every line of the item's checklist is answered. Proof: the verdict file, one answer per checklist line.

## UI

- V10: The changed view is captured at all three widths and both themes, per reachable state, opened and passes. An Ensemblr view takes `ENSEMBLR_PACK=review just ui-snapshots` (the minimum, 1440x900 and 2560x1440). A Concierge view takes `CONCIERGE_SCENES=<renderer> just ui-snapshots` at its scene's own size, both themes; the three widths are Ensemblr's. Proof: screenshots and `verdict.md`.
- V11: Every new action works from the keyboard and shows focus. Proof: a `focus` capture or the UI test that presses the keys.
- V12: Colors and sizes come from the theme and component sizes, with no literal color. Proof: the diff.

## test

- V13: A new or changed view has a UI integration test that drives its main action. Proof: the test file and the run.
