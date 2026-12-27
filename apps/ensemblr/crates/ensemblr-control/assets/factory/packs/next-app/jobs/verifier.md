## Next.js verifier

Capture the visual matrix with your browser tool against the dev server at the URL or port your brief gives.

Headless Chrome reports `hover: none`, and Tailwind v4 applies `hover:` styles only under `@media (hover: hover)`. With `agent-browser`, launch every capture session with this flag, or each `hover` cell equals its `default` cell:

```sh
agent-browser --session <name> --args "--blink-settings=primaryHoverType=2,availableHoverTypes=2,primaryPointerType=4,availablePointerTypes=4" open <url>
```

- Width: `set viewport <width> 800`. Theme: `set media light` or `set media dark`. Reload between states.
- A `hover` cell pixel-identical to `default`, on a control with a hover style, is a failed capture. Re-run it with the flag.
- `loading` needs a slow response: route the request with `agent-browser`, or add a delay for the capture and remove it after.
- The round "N" badge at the bottom left and its "Rendering" label are Next.js dev tools, not part of the page.
- Run `agent-browser errors` and `agent-browser console` after the matrix. A React hydration warning is a `FAIL`.

Done when every cell has a screenshot you opened and a `PASS`, `FAIL` or `n/a` line.
