# Next.js app pack

A Next.js App Router app on Bun: TypeScript, `src/` layout, `@/*` alias, Tailwind v4 (CSS-first, no `tailwind.config.js`), `clsx` and `tailwind-merge` behind `cn()` in `src/lib/utils.ts`, Biome, Vitest, Playwright. No CMS.

## Skills

| Before | Load |
| --- | --- |
| Any HTML, CSS or client JavaScript | `modern-web-guidance` |
| A UI item (`route`, `layout`, `component`) | `design-taste-frontend` |
| Logic with a test | `tdd` |

This Next.js is newer than your training data. Read the matching guide under `node_modules/next/dist/docs/` before you use a Next API.

## Commands

| Task | Command |
| --- | --- |
| Install | `bun install` |
| Dev server | run script `dev` (`bun run dev --port ${ENSEMBLR_PORT:-3000}`) |
| Add a package | `bun add --exact <name>@<version>`, version read with `npm view` |
| Gates | the `## Gates` table in `AGENTS.md` |
| One test file | `bunx vitest run <path>` |

A server you start yourself takes the port your brief gives. The `e2e` gate serves on `ENSEMBLR_PORT + 1` and runs in CI only, because Playwright's bundled browsers do not start on NixOS. Locally, check pages with `agent-browser`.

## Layout

- `src/app/`: routes, layouts, route handlers, server actions. `src/components/`: shared components. `src/lib/`: framework-free logic.
- Unit tests sit beside their file as `*.test.ts(x)` under `src/`. End-to-end specs sit in `tests/e2e/`.
- Every page renders one `<main>`: the smoke spec checks it.

## Rules this stack adds

- `cacheComponents` is on in `next.config.ts`: request-time data (cookies, headers, params, uncached fetches) sits under `<Suspense>` or in a `use cache` scope, or `bun run build` fails.
- `typecheck` runs `next typegen` first, because `PageProps` and `LayoutProps` are generated types. Keep that order in the `typecheck` script.
- In a flex column that becomes a row, put `flex-1` on the row breakpoint (`sm:flex-1`). In a column it collapses the child's height.
- Every environment variable the app reads is listed in `.env.example`, without a value. The public origin comes from `NEXT_PUBLIC_SITE_URL`.
- A `"use server"` file exports only async functions. A client component never imports a server module.

## Foundation notes

- `<app-slug>` in the scaffold steps is the app's name and becomes `name` in `package.json`: lowercase, digits and hyphens.
- `create-next-app` refuses a directory that holds `.context/`, so the first step scaffolds in `.context/tmp/<app-slug>` and copies the result into the repo.
- Add these scripts to `package.json`: `"typecheck": "next typegen && tsc --noEmit"`, `"lint": "biome lint ."`, `"test": "vitest run"`.
- Rewrite the scaffold's `README.md` for the app, unless the repo had one before the scaffold.
- Replace the scaffold's home page, the `metadata` in `src/app/layout.tsx` and the unused SVGs in `public/`.
- The first `bun run dev` writes a marked Next.js block into `AGENTS.md`. Commit it with your work.

## CI

The app's own CI is the only place the `e2e` gate runs.

The pack's CI setup installs Bun and Chromium. Playwright builds and serves the app itself, so no job starts a server for it.
