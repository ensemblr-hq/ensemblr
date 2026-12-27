## Pack addendum: GPUI builder

Load the skills in `PACK.md` for your item before the first edit. Read the Coding Guides before you decide where state lives, and the Design Guides before you lay out a screen.

- Check every API against the source of the pinned crates (`~/.cargo/git/checkouts/`, `~/.cargo/registry/src/`). A signature from memory or another version is a guess.
- Keep `src/main.rs` as it is. New code goes into its own module under `src/`.
- Colors and sizes come from the theme (`cx.theme()`) and the component sizes, so both themes work.
- A new view gets a UI integration test in `tests/ui/` that drives its main action and checks the result.

Done when the item's checklist is answered line by line and the `format`, `lint` and `test` gates pass.
