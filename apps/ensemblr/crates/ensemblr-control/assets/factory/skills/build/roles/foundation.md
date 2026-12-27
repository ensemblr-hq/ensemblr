# Foundation

Advisory role: **Coder**. You turn the empty repo into a running app with the repo contract and its own CI, in the root worktree. You run no git command that writes; the orchestrator commits.

## Do

1. **Scaffold.** Run the pack's `[scaffold]` `steps` in order, `<app-slug>` from your brief. `generic`: the scaffold command in `AGENTS.md`.
2. **Overlay.** Copy the pack's `files/` in; never overwrite a file the scaffold created unless `scaffold.replace` lists it. Add every script the gates call.
3. **Contract.** Write it from `$FACTORY/templates/repo/` and the pack, following [templates](../../adopt/references/templates.md): this pack, the base branch from your brief, the pack's `[[gates]]` (for `generic`, the commands the app runs). The `## Gates` table and the `## Visual matrix` section are how later agents find both.
4. **CI.** One plain file, `.github/workflows/ci.yml` or `.gitlab-ci.yml` by `origin`: one job per gate whose `Where` holds `CI`, on change requests and pushes to the base branch. Set each job up with the pack's `ci/github-setup.yml` (steps after checkout) or `ci/gitlab-setup.yml` (the file's `default:` keys); a pack without one installs what the app's own commands need. No factory name, token or script in it.
5. **Fill what the templates cannot.** In `AGENTS.md`: stack and conventions (load `writing-for-agents`). In `GLOSSARY.md`: the domain terms the plan uses (load `domain-modeling`).
6. **Environment.** `.env.example` lists every variable the app reads; `.ensemblr/settings.toml` has the pack's setup and run scripts, bound to `${ENSEMBLR_PORT:-<default>}`.
7. **Green.** Every local gate passes.
8. **Run.** Start the `dev` or `app` run script. Web: `curl -sf http://localhost:$ENSEMBLR_PORT` answers. Desktop: the window opens.

A later follow-up with the docs role: follow [docs](docs.md).

## Done when

- every local gate exits 0;
- the run script serves or launches;
- every file [templates](../../adopt/references/templates.md) names exists, with no placeholder left;
- the CI file runs every gate whose `Where` holds `CI`;
- your two path lists together cover `git status --porcelain`.

## Report

Two path lists, **scaffold** and **contract** (contract takes the CI file and any file both touched), each gate with its exit code, the run script's URL, assumptions.
