## Pack addendum: Next.js builder

Load the skills in `PACK.md` for your item before the first edit.

Tailwind:

- Write classes on the element. A class string never goes into a constant, object or `styles.ts`. A lookup keyed by a prop (`sizes[size]`) and `cva()` are the exceptions.
- A group of classes used in several places becomes `@utility <name> { @apply …; }` in `src/app/globals.css`.
- Compose conditional or overriding classes with `cn()` from `@/lib/utils`.
- Add theme tokens to the `@theme` block in `src/app/globals.css`. There is no `tailwind.config.js`.

Every UI item ships these before it is done:

- Its loading, error and empty states, plus `hover`, `focus-visible` and `disabled` styles on each control.
- Light and dark values: the app follows `prefers-color-scheme`.
- A layout that holds at 375 and at each breakpoint it uses.
- `metadata` (title and description) on every new route.

Done when the item's checklist is answered line by line and the `format`, `lint`, `typecheck` and `test` gates pass.
