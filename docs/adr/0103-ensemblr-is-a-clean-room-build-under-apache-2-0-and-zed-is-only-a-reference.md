# Ensemblr is a clean-room build under Apache-2.0, and Zed is only a reference

Ensemblr 0.2.5 is an Electron and React app (`ensemblr-hq/ensemblr`, Apache-2.0). The user wants the new app to be a fresh interpretation of it that carries over none of its jank, in the UI or in performance. Zed has solved much of what Ensemblr needs (git, terminals, diffs, file previews), but almost every crate that does it is GPL-3.0.

## Decision

**Ensemblr 0.2.5 describes what to build, never how.** Its documentation says what users can do and which files on disk they already depend on (ADR 0107). Its code, its component structure, its layouts and its performance habits are not a source. Agents may read `apps/desktop/docs/**` and `apps/desktop/schemas/*.json` in that repository. They don't read `apps/desktop/src/**` or `apps/desktop/resources/**`, and they don't port, translate or paraphrase what's there. A behaviour the docs leave unclear is decided again, written into the phase file, and logged as an assumption.

**Contracts carry over, design doesn't.** A user's `config.json`, `.ensemblr/settings.toml`, git refs and the control layer's tool names keep working (ADR 0107). A screen, a flow or a component that exists today is a requirement only for the need it meets. The new UI is designed for that need from scratch (ADR 0116).

**Ensemblr and the shared crates are Apache-2.0.** No GPL code enters them in any form.

**Zed is read for ideas and nothing else.** These Zed crates are GPL-3.0 and are never copied, vendored, ported line by line or added as dependencies: `git`, `git_ui`, `terminal`, `terminal_view`, `buffer_diff`, `editor`, `multi_buffer`, `project`, `fs`, `worktree`, `ui` and `theme`. Reading them to understand an approach is fine. Zed's Apache-2.0 crates, `gpui`, `sum_tree`, `util` and `collections`, may be dependencies.

**The building blocks are permissive crates, most of them what Zed builds on itself.**

| Need | Crate |
| --- | --- |
| Terminal emulation | `alacritty_terminal` (Apache-2.0) |
| PTY | `portable-pty` (MIT) |
| Git reads and status | `gix` (MIT or Apache-2.0) |
| Git writes | the `git` CLI, so the user's hooks, credentials and signing work as they do in their shell |
| Text diffs | `imara-diff` (Apache-2.0) |
| File preview and syntax highlighting | `gpui-component`'s editor and tree-sitter highlighter, already a dependency |

**A new dependency's license is checked before it is added.** `deny.toml` already lists the licenses cargo-deny accepts. A dependency that needs a license outside that list needs a new ADR.

## Considered options

- **Port the Electron app's TypeScript to Rust.** It is the fastest way to parity and the surest way to bring along the stutter and memory growth the rewrite exists to remove.
- **Make Ensemblr GPL-3.0 and vendor Zed's crates.** The license would spread to the shared crates and so to Concierge. And `git_ui` or `terminal_view` bring most of Zed with them: `workspace`, `project`, `settings`, `theme`, and Zed's own GPUI rather than the pinned GPUI Kit.
- **No reference at all.** Zed's designs for a virtualized buffer, an incremental diff or a terminal grid are worth understanding. Reading them costs nothing as long as nothing is copied.

## Consequences

- Behaviour the old docs describe only loosely gets decided again, and that decision is recorded rather than guessed from old code.
- A reviewer who finds code that mirrors Ensemblr 0.2's `src/` or a GPL Zed crate treats it as a defect and asks for it to be rewritten.
- `alacritty_terminal`, `gix` and `imara-diff` cover less than Zed's crates do. The terminal view, the diff view and the git status model are Ensemblr's own work.
- The public launch can't be blocked by a license question, because the question has no answer other than Apache-2.0.
