---
name: adopt
description: Install the ensemblr-factory repo contract into the current repository.
disable-model-invocation: true
---

# adopt

You install the **repo contract** into this repository and deliver it as one change request. You change contract files only, never app code.

[references/templates.md](references/templates.md) says how each file is rendered and merged. Packs are in `${CLAUDE_PLUGIN_ROOT}/packs/<id>/`.

No `ensemblr_*` tools: stop with "`adopt` runs only in Ensemblr. Open this repository there and run it again." Otherwise load `ensemblr:ensemblr` and `ponytail:ponytail` now, and `writing-for-agents` and `domain-modeling` before you write `AGENTS.md` or `GLOSSARY.md`.

## 1. Detect

1. `git status --porcelain` is empty, else stop and name the files. Work on the Workspace's branch.
2. Forge: host and project from `git remote get-url origin`; on another host than `github.com` or `gitlab.com`, whichever of `gh auth status` and `glab auth status` lists it. No `origin`, or no sign-in: stop and name it.
3. Base branch: `git symbolic-ref --short refs/remotes/origin/HEAD`, without `origin/`.
4. Contract files that are there already. `.ensemblr-factory/config.toml` means an old contract: read [below](#a-repo-on-the-old-contract) first.
5. Pack, first match: the one `AGENTS.md` names in its Factory section; then
   - `next-app`: `package.json` depends on `next` and Tailwind v4, and on no CMS (`sanity`, `next-sanity`, `@sanity/*`, `contentful`, `@prismicio/*`, `@payloadcms/*`);
   - `gpui-desktop`: `Cargo.toml` depends on `gpui-kit` or `gpui`;
   - `generic`: everything else, Next.js with Sanity included.
6. Trackers: which of Linear and Kaneo the repo's docs, branch names and commits point at.
7. CI: `.github/workflows/` or `.gitlab-ci.yml`.

## 2. Gates

- `generic`: propose the commands the repo already runs, from `AGENTS.md`, `package.json` scripts, `Makefile`, `justfile`, `Cargo.toml` and the CI config. Take each in check mode: a formatter that rewrites files is not a gate.
- Other packs: the pack's `[[gates]]`, each command corrected to the repo's scripts.
- Where: `CI` for a gate the repo's CI runs, `local` for one this machine can run. A Playwright suite on NixOS is `CI` only.
- Note the install command, and the dev or app command with its default port.

No runnable command: stop and say so. An empty repo is built with `/ensemblr-factory:build`.

Done when each command exists: a script, a target, or a binary `command -v` finds.

## 3. Ask

One round with `ensemblr_ask_user_question`, the recommended option first. Under AFK, skip it, take each recommendation and record it as an assumption.

| Question | Recommend |
| --- | --- |
| Pack | the detected one |
| Trackers, with their scope: a Linear team and project, a Kaneo project | the forge's issues; Linear or Kaneo only when step 1 found it, with the team or project it named |
| The two ready markers: one for triage (`explore`), one for building (`implement`). The same names serve every tracker | `Needs triage` and `Ready for agent`; a status or label the tracker already uses that way comes first |
| Gates, each with where it runs | the list of step 2 |
| Only without CI: write the app's own CI | yes |

What the scope needs:

- **Linear** (`ensemblr_linear_get_metadata`): `linear.teams` takes a key or an id. The metadata has ids and names; read the key from the identifier of one of the team's issues (`WEB` in `WEB-12`, `ensemblr_linear_list_issues` with `teamId`), or use the id when it has none. `linear.projects` takes the project's name. A team that other repositories share needs a project.
- **Kaneo**: `kaneo.projects` takes the project's key, read from an issue's identifier. Every Kaneo tool wants the organization, by id or slug, and none lists it. A Kaneo address has it: the `<id>` in `/dashboard/workspace/<id>/…`, the `<slug>` in `/<slug>/task/<KEY>`. Ask for one when no address in the repo has it, and prove it with `ensemblr_kaneo_get_metadata`. Under AFK without it, leave Kaneo out and say so.
- `not-connected`: name the connection to make in Ensemblr's Settings, Integrations. The scope can still be written from the user's answers.

## 4. Write

1. Write the contract as [templates](references/templates.md) says, until its "Done when" holds. `AGENTS.md` also names the stack.
2. `generic`: `scripts.setup` is the install command, and `scripts.run.dev` the dev command with its port bound as `${ENSEMBLR_PORT:-<default>}`.
3. Markers on the trackers:
   - **GitHub, GitLab**, only when the repo takes issues there: list the labels (`gh label list`, `glab label list`), compare without case, and create each missing one with `gh label create '<name>' --description '…'` or `glab label create --name '<name>' --description '…'`. A label that exists stays as it is.
   - **Linear, Kaneo**: read the `states` of the metadata for the team or project. No tool can create one, so each missing marker goes on the user's list, and so do a `started` status "In Progress", an "In Review" and one of type `backlog` when they are missing.

## 5. Deliver

1. Commit `chore: adopt the ensemblr-factory repo contract`, by path.
2. One fresh reviewer, the [reviewer](../build/roles/reviewer.md) role on the Sage row of [models](../build/references/models.md), reads `git diff origin/<base>...HEAD`. Fix what it finds, at most 3 rounds, a fresh reviewer each.
3. Follow [delivery](../build/references/delivery.md), without its tracker step: there is no issue.
4. The change request body has a section "Do this by hand", with the lines that apply:
   1. Create each missing status by name, in this Linear team or Kaneo project. On Linear, put the markers in the Unstarted group, so that "Backlog" stays free for issues that wait for a person.
   2. Install an Ensemblr release that has issue pickup with `batch`, later than 0.3.4. One without pickup reports the two automations as invalid and skips them; until then, start `/ensemblr-factory:maintain` by hand. One that has pickup and ignores `batch` starts a triage Session per issue.
   3. On Linear, turn on "Sub-issue auto-close" in the team's settings, Issues, Rules. Merging through Ensemblr completes a master issue alone; this rule completes its children with it. On Kaneo, close the children by hand.
   4. Merge this change request. Ensemblr reads automations from the base branch.
   5. In Ensemblr's Settings, select the one Machine that runs automations for the whole Fleet. It has to hold this repository and be signed in to the trackers and the forge. Without a selection nothing runs in a Fleet, and no other Machine steps in when that one is off. A Machine outside a Fleet needs no selection.
   6. On that Machine, turn on `explore` and `implement`. A later change to a marker or a prompt turns that automation off again.
   7. Keep the default Permission mode at Workspace trusted; an unattended Session stalls under Approval required.
   8. Link the Infisical project in the repository's Secrets pane, when the app needs secrets.
   9. Anyone who can set a marker can start an agent on that Machine: say who can, when the repo is public.

Done when the change request is open and its URL is in your report, or the report names the delivery step that failed. The report also lists the assumptions, the conflicts, the labels you created and the steps by hand.

## A repo on the old contract

It has `.ensemblr-factory/config.toml`, and usually `.ensemblr-factory/engine/`, `factory:*` labels and a `factory-dispatch` automation. In the same change request:

1. Take the answers of step 3 from `config.toml`: `pack`, `base_branch`, `[[gates]]` (its `local` and `ci` flags are Where), `[visual]` (to the Visual matrix), and the Linear `team`. Its `label` that marked a repo has no successor: ask for a Linear project instead.
2. Delete `config.toml`, `.ensemblr-factory/engine/`, `.ensemblr-factory/gitlab-setup.yml`, `.github/workflows/ensemblr-factory-*.yml`, `.gitlab/ensemblr-factory*.gitlab-ci.yml` with their `include` lines, and `[automations.factory-dispatch]`. These are the one exception to "never overwritten". When a deleted gates workflow was the repo's only CI, write the app's own.
3. Replace what pointed at them: the `config.toml` row and the Commands section in `AGENTS.md`, and `V1` in `verify.md`.
4. List the open issues labelled `factory:explore` or `factory:implement` and add the new marker beside the old label once the user agrees; under AFK, list them for the user.
5. Add to "Do this by hand": turn `factory-dispatch` off on every Machine before merging; then delete the `factory:*` labels, the factory's CI variables and tokens, and the GitLab poll schedule.
