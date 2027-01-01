# The delivery tail

`build`, `maintain` and `adopt` end every run that delivers code with these steps, in this order. Inside a factory run they replace Ensemblr's AFK delivery steps. `<base>` is the base branch the `## Factory` section of `AGENTS.md` names. A **local gate** is a row of its `## Gates` table whose `Where` holds `local`.

1. **Sync with base.** `git fetch origin <base>`. Behind: `git merge origin/<base>`, never a rebase, and resolve conflicts now. Running the command is the user's request for this merge.
2. **Gates.** Every local gate passes on the head, through `ensemblr_run_queued`.
3. **Commit** by path, in the repository's commit style; without one, `<type>: <description>`.
4. **Body.** What changed and why, how it was checked, screenshots for UI, risks, Still open. Follow the repository's request template if there is one. After a review by two reviewers, add a table: one row each with its model and, per round, its verdict and finding count.
5. **Push.** When `git ls-remote --heads origin <branch>` shows the branch, fetch it and require `git merge-base --is-ancestor origin/<branch> HEAD`. Then `git push -u origin HEAD`. Never force. A deploy or hook that refuses the commit's author goes in the report.
6. **Open as a draft**: `gh pr create --draft --base <base>` or `glab mr create --draft --target-branch <base>`. An open one goes back to draft after every push (`gh pr ready <n> --undo`, `glab mr update <n> --draft`). Link the issue with one closing line (`maintain` on a master issue: [one per issue delivered](../skills/maintain/references/masters.md#implement-build-a-master)): `Closes #<n>` for a GitHub or GitLab issue of this repository, `Closes <owner>/<repo>#<n>` (GitLab: `<group>/<project>#<n>`) for one of another, `Closes <KEY>` for a Linear or Kaneo issue, on a line of its own.
7. **CI watch and fix.** Always ask the forge for the checks on the pushed head, in a background command: `gh pr checks <n> --watch`, or `glab ci status --live --branch <branch>`. They may not exist yet (`no checks reported`): retry for up to 5 minutes. Still none counts as **no checks** when no CI config on the branch would run for this change, its triggers and path filters considered (say so in the report); otherwise it is not green. On red: read the failing job's log, fix through the run's fixer, commit, delta review, push again. At most 2 fix rounds, then report what stays red.
8. **Catch up with base.** Once CI settles, green or red, `git fetch origin <base>` again. Behind: `git merge origin/<base>` and resolve conflicts as in step 1, then every local gate, a [delta review](#delta-review) of the conflict resolutions, push (step 5) and watch CI again (step 7). When the pull request conflicts with its base, do this at once: CI may not run until the conflict is gone. After 2 of these rounds, a base that only moved is left alone and the report says so; a conflict is still resolved. The run's final report names every merge of the base, step 1's included, and how each conflict was resolved.
9. **Ready.** Mark ready (`gh pr ready <n>`, `glab mr update <n> --ready`) only when all of these hold on the pushed head's SHA; otherwise it stays a draft and the report says which is missing:
   - every local gate passed;
   - a visual verdict `pass` wherever UI changed (`unverified` is not a pass);
   - every `acceptance` line (`maintain`: checklist line) is `PASS` in its latest verdict, so a `FAIL` or `UNVERIFIABLE` one keeps the draft;
   - the run's review approved that SHA, a delta review covering later commits;
   - the forge's checks are green, or step 7 found no checks.
10. **Tracker.** For a run with an issue: the delivery comment and the state, below.
11. **Board.** `ensemblr_set_workspace_status` `in-review`, then `ensemblr_focus_panel` `panel: "checks"`.

## Tracker

- **Comments** go through `gh issue comment`, `glab issue note`, `ensemblr_linear_create_comment` or `ensemblr_kaneo_create_comment`. The **delivery comment**: done; still open; the preview URL when there is one; questions for the reader; the pull request link. `build` on an issue source also posts a **started** comment at its step 3 (the item list and the branch); `maintain` posts the delivery comment only.
- **State**, on Linear and Kaneo, for the source or the Workspace's linked issue: In Progress when work starts, In Review at delivery, through `ensemblr_linear_update_issue` or `ensemblr_kaneo_update_issue` (ids from the matching `get_metadata`). Closing an issue is the user's, so never run `gh issue close` or `glab issue close`.
- Every Kaneo call names the `organization`: [Kaneo's `organization`](../skills/maintain/references/trackers.md#kaneos-organization).

## Merging

Only `build`, with a grant for this run (`--merge`, its step 3 answer, or a user message in this run), after green checks, never under AFK: `ensemblr_merge_pull_request`. What Ensemblr does after a merge is its own; leave it to it.

## Delta review

A fresh review round over only the commits since the last approved SHA (`git diff <approved>..HEAD`), seated and judged like the run's own review.

A merge of the base is judged by its conflict resolutions alone: `git show --remerge-diff <merge>` shows them, and what they touch is verified again. When it shows nothing, the approval and verdicts its first parent had carry over to the merge commit once every local gate passes on it. A first parent without them still needs its own.

## Preview URL

- GitHub: `gh api 'repos/{owner}/{repo}/deployments?sha=<head>'`, then the deployment's `statuses`: `environment_url`.
- GitLab: `glab api 'projects/:id/deployments?order_by=created_at&sort=desc'`, the entry with this `sha`: `environment.external_url`.

None found: omit it.
