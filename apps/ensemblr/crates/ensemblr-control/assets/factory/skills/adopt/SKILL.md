---
name: adopt
description: Install the factory's repo contract into the current repository, or move a repository off the old `ensemblr-factory` prompts. Only when the user asks for `/factory:adopt`.
disable-model-invocation: true
---

# adopt

You install the **repo contract** into this repository and deliver it as one pull request (GitLab: merge request). You change contract files only, never app code.

`$FACTORY` is the folder two levels above this `SKILL.md`, as an absolute path; quote it in shell commands. [references/templates.md](references/templates.md) says how each file is rendered and merged. Packs are in `$FACTORY/packs/<id>/`. Running this command is the user's request for the sub-agents it names.

No tool named `ensemblr_*`: stop with "`adopt` runs only in Ensemblr. Open this repository there and run it again."

## 1. Detect

1. `git status --porcelain` is empty, else stop and name the files. Work on the Workspace's branch.
2. Forge: host and project from `git remote get-url origin`; on another host than `github.com` or `gitlab.com`, whichever of `gh auth status` and `glab auth status` lists it. No `origin`, or no sign-in: stop and name it.
3. Base branch: `git symbolic-ref --short refs/remotes/origin/HEAD`, without `origin/`.
4. Contract files that are there already. A prompt in `.ensemblr/settings.toml` that starts with `/ensemblr-factory:` is from the old plugin: [move it](#old-prompts).
5. Pack, first match: the one `AGENTS.md` names in its Factory section; then
   - `next-app`: `package.json` depends on `next` and Tailwind v4, and on no CMS (`sanity`, `next-sanity`, `@sanity/*`, `contentful`, `@prismicio/*`, `@payloadcms/*`);
   - `gpui-desktop`: `Cargo.toml` depends on `gpui-kit` or `gpui`;
   - `generic`: everything else, Next.js with Sanity included.
6. Trackers: which of Linear and Kaneo the repo's docs, branch names and commits point at.
7. CI: `.github/workflows/` or `.gitlab-ci.yml`.

## 2. Gates

- `generic`: propose the commands the repo already runs, from `AGENTS.md`, `package.json` scripts, `Makefile`, `justfile`, `Cargo.toml` and the CI config. Take each in check mode: a formatter that rewrites files is not a gate.
- Other packs: the pack's `[[gates]]`, each command corrected to the repo's scripts.
- Where: `CI` for a gate the repo's CI runs, `local` for one this machine can run. An end-to-end suite is `local` when it starts on this machine, else `CI`.
- Note the install command, and the dev or app command with its default port.

No runnable command: stop and say so. An empty repo is built with `/factory:build`.

Done when each command exists: a script, a target, or a binary `command -v` finds.

## 3. Ask

One round with `ensemblr_ask_user_question`, the recommended option first. Under AFK, skip it, take each recommendation and record it as an assumption.

| Question | Recommend |
| --- | --- |
| Pack | the detected one |
| Trackers, with their scope: a Linear team and project, a Kaneo project | the forge's issues; Linear or Kaneo only when step 1 found it, with the team or project it named |
| The two ready markers: one for triage (`explore`), one for building (`implement`). The same names serve every tracker | `Needs triage` and `Ready for agent`; a status or label the tracker already uses that way comes first, but never one that issues land in by themselves (Linear's Triage intake, a status a sync fills): a marker is what a person set. Say so when you pass one over |
| Gates, each with where it runs | the list of step 2 |
| Only without CI: write the app's own CI | yes |

What the scope needs:

- **Linear** (`ensemblr_linear_get_metadata`): `linear.teams` takes a key or an id; take `key` from `teams`. `linear.projects` takes the project's name. A team that other repositories share needs a project.
- **Kaneo**: `kaneo.projects` takes the project's key, read from an issue's identifier. Every Kaneo tool wants the organization, by id or slug, and none lists it. A Kaneo address has it: the `<id>` in `/dashboard/workspace/<id>/…`, the `<slug>` in `/<slug>/task/<KEY>`. Ask for one when no address in the repo has it, and prove it with `ensemblr_kaneo_get_metadata`. Under AFK without it, leave Kaneo out and say so.
- `not-connected`: name the connection to make in Ensemblr's Settings, Integrations. The scope can still be written from the user's answers.

The file's scope is the team's default: a pick in Settings, Repository, Issues counts instead. A tracker with no scope gets no Issue pickup.

## 4. Write

1. Write the contract as [templates](references/templates.md) says, until its "Done when" holds. `AGENTS.md` also names the stack.
2. `generic`: `scripts.setup` is the install command, and `scripts.run.dev` the dev command with its port bound as `${ENSEMBLR_PORT:-<default>}`.
3. Markers on the trackers:
   - **GitHub, GitLab**, only when the repo takes issues there: list the labels (`gh label list`, `glab label list`), compare without case, and create each missing one with `gh label create '<name>' --description '…'` or `glab label create --name '<name>' --description '…'`. A label that exists stays as it is.
   - **Linear, Kaneo**: read the `states` of the metadata for the team or project. No tool can create one, so each missing marker goes on the user's list, and so do a `started` status "In Progress", an "In Review" and one of type `backlog` when they are missing.

## 5. Deliver

1. Commit `chore: adopt Ensemblr's factory repo contract`, by path.
2. One fresh [reviewer](../build/jobs/reviewer.md) ([models](../../references/models.md)) reads `git diff origin/<base>...HEAD`. Fix what it finds, at most 3 rounds, a fresh reviewer each.
3. Follow [delivery](../../references/delivery.md), without its tracker step: there is no issue.
4. The pull request body has a section "Do this by hand", with the lines that apply:
   1. Create each missing status by name, in this Linear team or Kaneo project. On Linear, put the markers in the Unstarted group, so that "Backlog" stays free for issues that wait for a person.
   2. On Linear, turn on "Sub-issue auto-close" in the team's settings, Issues, Rules. Merging through Ensemblr completes a master issue alone; this rule completes its sub-issues with it. On Kaneo, close the sub-issues by hand.
   3. Merge this pull request: Ensemblr reads automations from the base branch.
   4. Choose the Machine in Settings, Environments, then turn on `explore` and `implement` there. You approve the marker, the prompt, the repository and the Issue links. The `ensemblr` skill's settings reference has the rest.
   5. Link the Infisical project in the repository's Secrets pane, when the app needs secrets.
   6. Anyone who can set a marker can start an agent on that Machine: say who can, when the repo is public.

Done when the pull request is open and its URL is in your report, or the report names the delivery step that failed. The report also lists the assumptions, the conflicts, the labels you created and the steps by hand.

## Old prompts

`/ensemblr-factory:maintain` names nothing now. Rewrite each such prompt in `.ensemblr/settings.toml` to the same command under `/factory:` (the one value you may overwrite), and say in the pull request and the report: **both automations turn off with this change, and need turning on again** in Ensemblr once it is merged.
