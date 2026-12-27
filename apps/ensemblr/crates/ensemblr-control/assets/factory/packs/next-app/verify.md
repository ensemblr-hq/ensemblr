## UI

- V10: Every width, reachable state and theme of the changed UI is captured, opened and passes. Proof: screenshots and `verdict.md`.
- V11: `hover` captures differ from `default` on controls with a hover style. Proof: the two screenshots.
- V12: Every control is reachable by keyboard and shows a focus ring. Proof: `focus` screenshots.
- V13: The browser console and page errors are clean, with no hydration warning. Proof: the browser's console and page errors, whatever the tool.
- V14: Every new route exports its own title and description. Proof: the page source.

## typecheck

- V15: `next typegen` runs before `tsc`. Proof: the `typecheck` command and its output.

## test

- V16: New logic in `src/lib/` or a server action has a Vitest test that failed before the change. Proof: the test file and the run.

## build

- V17: `bun run build` passes and lists the changed routes. Proof: the build output.
