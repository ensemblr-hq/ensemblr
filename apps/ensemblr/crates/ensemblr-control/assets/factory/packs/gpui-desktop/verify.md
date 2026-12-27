## UI

- V10: The changed view is captured at all three widths and both themes, per reachable state, opened and passes. Proof: screenshots and `verdict.md`.
- V11: Every new action works from the keyboard and shows focus. Proof: a `focus` capture or the UI test that presses the keys.
- V12: Colors and sizes come from the theme and component sizes, with no literal color. Proof: the diff.

## test

- V13: A new or changed view has a UI integration test that drives its main action. Proof: the test file and the run.

## build

- V14: The release build passes and the app opens its window without a panic. Proof: the build output and a `default` capture.
