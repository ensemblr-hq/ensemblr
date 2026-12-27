/**
 * @file End-to-end tests. They run in CI only: Playwright's bundled browsers do not start on NixOS.
 *
 * @remarks With `PLAYWRIGHT_BASE_URL` set, the tests use that server. Without it, Playwright builds
 * the current tree and serves the production build itself, so the gate never reads a stale build.
 */
import { defineConfig } from "@playwright/test";

/** One above the Workspace's first port, so the server never collides with the dev server. */
const port = Number(process.env.ENSEMBLR_PORT ?? 3000) + 1;
const externalUrl = process.env.PLAYWRIGHT_BASE_URL;

export default defineConfig({
  testDir: "./tests/e2e",
  forbidOnly: Boolean(process.env.CI),
  use: { baseURL: externalUrl ?? `http://localhost:${port}` },
  webServer: externalUrl
    ? undefined
    : {
        command: `bun run build && bun run start --port ${port}`,
        url: `http://localhost:${port}`,
        timeout: 180_000,
      },
});
