# Pre-flight

Read-only. Each check answers `ok` or stops the run, naming what is missing and how to fix it. AFK and Plan Mode come from the `<ensemblr-context>` block. **Unattended** means AFK, or nobody there to answer; every other run is live.

1. **Resume.** `$RUN/progress.md` exists: run checks 3 to 9, then follow [ledger](ledger.md), resume.
2. **Repo.** Empty (at most `README`, `LICENSE`, `.gitignore`), or carrying the repo contract with pack `generic` and a scaffold command in `AGENTS.md`. `origin` is a GitHub or GitLab repository. `git status --porcelain` is empty. `<base>` is origin's default branch (`git remote show origin`) and it has a commit: an empty remote cannot take a change request.
3. **Source access.** [sources](sources.md), per source kind.
4. **Pack.** `--pack`, else the pack the `## Factory` section of `AGENTS.md` names, else from the source (web app: `next-app`; desktop app: `gpui-desktop`; another stack: `generic`), logged as an assumption. Then:
   - `$FACTORY/packs/<id>/pack.toml` and `PACK.md` exist;
   - every `required_skills` entry is in the Skill listing;
   - `command -v` finds `git` (2.38 or newer), `gh` or `glab` to match `origin`, and each program the pack's scaffold, setup and gate commands call (`gpui-desktop`: `nix` stands in for `cargo`);
   - a pack with `ui_kinds`: `agent-browser` and the headless `playwright` MCP;
   - `generic`: `AGENTS.md` names the stack, a scaffold command and the audits.
5. **Connectors.** A Figma source: a Figma MCP server. A Linear source: `ensemblr_linear_list_issues` answers a `status` other than `not-connected`; a Kaneo source: the same from `ensemblr_kaneo_list_issues` with [Kaneo's `organization`](../../maintain/references/trackers.md); no id found: stop and ask for the issue's dashboard URL, which carries it. A server still connecting is waited on once, up to 2 minutes.
6. **Auth.** `gh auth status` or `glab auth status`. A GitHub token used over HTTPS has the `workflow` scope, or the CI file cannot be pushed. The Codex seat: `ensemblr_list_models` lists a `codex` runtime model and `allowedRuntimes` has `codex` (the user allows delegation across Harnesses in Ensemblr's settings). Every council needs both seats.
7. **Disk.** `df -Pk .` shows at least 10 GB free; 20 GB for `gpui-desktop`.
8. **Permissions.** The Workspace's Permission mode is Workspace trusted. Approval required stalls an unattended run and Read only refuses it: on a `denied-permission` or a permission prompt, stop and name the setting.
9. **Models.** Resolve every row ([models](models.md)).
10. **Quota**, unattended runs only (a live run has its user there). One probe Session per provider on the `grunt` row's two models, each asked to reply `OK`, logged as `decision run: quota probe <model>`. A refusal or rate-limit answer marks that provider limited ([runtime](runtime.md), quota).

Outside Plan Mode, start `$RUN/progress.md` with `decision run: source <ref>, pack <id>, base <base>`, then the probe lines. In Plan Mode write nothing and record after approval.
