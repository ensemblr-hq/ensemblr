# Pre-flight

Read-only. Each check answers `ok` or stops the factory run, naming what is missing and how to fix it. AFK and Plan Mode come from the `<ensemblr-context>` block. **Unattended** means AFK, or nobody there to answer; every other run is live.

1. **Resume.** `$RUN/progress.md` exists, or an unfinished run does under `.context/ensemblr-factory/run/` (then that folder is `$RUN`): run checks 3 to 8, then follow [ledger](ledger.md#resume).
2. **Repo.** Empty (at most `README`, `LICENSE`, `.gitignore`), or carrying the repo contract with pack `generic` and a scaffold command in `AGENTS.md`. `origin` is a GitHub or GitLab repository. `git status --porcelain` is empty. `<base>` is origin's default branch (`git remote show origin`) and it has a commit: an empty remote cannot take a pull request.
3. **Source access.** [sources](../../../references/sources.md), per source kind.
4. **Pack.** `--pack`, else the pack the `## Factory` section of `AGENTS.md` names, else from the source (web app: `next-app`; desktop app: `gpui-desktop`; another stack: `generic`), logged as an assumption. Then:
   - `$FACTORY/packs/<id>/pack.toml` and `PACK.md` exist;
   - `command -v` finds `git` (2.38 or newer), `gh` or `glab` to match `origin`, and each program the pack's scaffold, setup and gate commands call (`gpui-desktop`: `nix` stands in for `cargo`);
   - `generic`: `AGENTS.md` names the stack, a scaffold command and the audits;
   - `gpui-desktop` on macOS: log that its capture script needs Linux, so captures come from the driver's `screenshot`, and a UI change with no picture leaves the pull request a draft.
5. **Connectors.** A Figma source: a Figma MCP server. A Linear source: `ensemblr_linear_list_issues` answers a `status` other than `not-connected`; a Kaneo source: the same from `ensemblr_kaneo_list_issues` with [Kaneo's `organization`](../../maintain/references/trackers.md#kaneos-organization); no id found: stop and ask for the issue's dashboard URL, which carries it. A server still connecting is waited on once, up to 2 minutes.
6. **Auth.** `gh auth status` or `glab auth status`. A GitHub token used over HTTPS has the `workflow` scope, or the CI file cannot be pushed.
7. **Disk.** `df -Pk .` shows at least 10 GB free; 20 GB for `gpui-desktop`.
8. **Permissions.** Read only refuses the run: stop and name the setting.

Then resolve every job's model ([models](../../../references/models.md)). Outside Plan Mode, start `$RUN/progress.md` with `decision run: source <ref>, pack <id>, base <base>`. In Plan Mode write nothing and record after approval.
