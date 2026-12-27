# The delivery tail

`build` and `maintain` end every run that delivers code with these steps, in this order. `<base>` is the base branch the `## Factory` section of `AGENTS.md` names. A **local gate** is a row of its `## Gates` table whose `Where` holds `local`.

1. **Sync with base.** `git fetch origin <base>`. Behind: `git merge origin/<base>`, never a rebase, and resolve conflicts now. Invoking the skill is the user's request for this merge.
2. **Gates.** Every local gate passes on the head, through `ensemblr_run_queued`.
3. **Commit** by path, `<type>: <description>`. Then this prints nothing:

   ```sh
   git log origin/<base>..HEAD --format='%h %B' | grep -inE 'co-authored-by|generated with|claude\.ai/(code|chat)'
   ```

   Recommit an unpushed commit that has such a line (`git reset --soft`; AFK refuses `--amend`). A pushed one stays: report it and leave the change request a draft.
4. **Body.** Write it with the `pr` skill, then `humanizer`. When a council ran, append a table: one row per seat with its model and, per round, its verdict and finding count.
5. **Push.** When `git ls-remote --heads origin <branch>` shows the branch, fetch it and require `git merge-base --is-ancestor origin/<branch> HEAD`. Then `git push -u origin HEAD`. Never force.
6. **Open as a draft**: `gh pr create --draft --base <base>` or `glab mr create --draft --target-branch <base>`. An open one goes back to draft after every push (`gh pr ready <n> --undo`, `glab mr update <n> --draft`). Link the issue with one closing line (`maintain` on a master issue: [one per issue delivered](../../maintain/references/masters.md#implement-build-a-master)): `Closes #<n>` for a GitHub or GitLab issue of this repository, `Closes <owner>/<repo>#<n>` (GitLab: `<group>/<project>#<n>`) for one of another, `Closes <KEY>` for a Linear issue. A Kaneo issue's key goes in the body. A Linear or Kaneo key also goes in a branch you name.
7. **CI watch and fix.** Always ask the forge for the checks on the pushed head, in a background command: `gh pr checks <n> --watch`, or `glab ci status --live --branch <branch>`. They may not exist yet (`no checks reported`): retry for up to 5 minutes. Still none counts as **no checks** when no CI config on the branch would run for this change, its triggers and path filters considered (say so in the report); otherwise it is not green. On red: read the failing job's log, fix through the run's fixer, commit, delta review, push again. At most 2 fix rounds, then report what stays red.
8. **Ready.** Mark ready (`gh pr ready <n>`, `glab mr update <n> --ready`) only when all of these hold on the pushed head's SHA; otherwise it stays draft and the report says which is missing:
   - every local gate passed;
   - a visual verdict `pass` wherever UI changed (`unverified` is not a pass);
   - every `acceptance` line (`maintain`: checklist line) is `PASS` in its latest verdict, so a `FAIL` or `UNVERIFIABLE` one keeps the draft;
   - the run's review approved that SHA, a delta review covering later commits;
   - the forge's checks are green, or step 7 found no checks.
9. **Tracker.** For a run with an issue: the delivery comment and the state, below.
10. **Board.** `ensemblr_set_workspace_status` `in-review`, then `ensemblr_focus_panel` `panel: "checks"`.

## Tracker

- **Comments** go through `humanizer`, then `gh issue comment`, `glab issue note`, `ensemblr_linear_create_comment` or `ensemblr_kaneo_create_comment`. The **delivery comment**: done; still open; the preview URL when there is one; questions for the reader; the change request link. `build` on an issue source also posts a **started** comment at its step 3 (the item list and the branch); `maintain` posts the delivery comment only.
- **State**, on Linear and Kaneo, for the source or the Workspace's linked issue: In Progress when work starts, In Review at delivery, through `ensemblr_linear_update_issue` or `ensemblr_kaneo_update_issue` (ids from the matching `get_metadata`). Never a completed or canceled status (in Kaneo, a final or archived column), and never close an issue: that is the user's.
- Every Kaneo call names the `organization`: [Kaneo's `organization`](../../maintain/references/trackers.md).

## Merging

Only `build`, with a grant for this run (`--merge`, its step 3 answer, or a user message in this run), after green checks, never under AFK: `ensemblr_merge_pull_request`. Ensemblr then moves the card to `done`, closes the linked issue and archives the Workspace by its settings; leave those to it.

## Commit identity

`ensemblr_merge_worktree` may commit as an Ensemblr identity, and some forges' deploy hooks block a foreign author. Before pushing, read `git log -1 --format='%an <%ae>'`; when the head author is not the user, add `git commit --allow-empty -m "chore: sync author"` as the user.

## Delta review

A fresh review round over only the commits since the last approved SHA (`git diff <approved>..HEAD`), seated and judged like the run's own review.

## Preview URL

- GitHub: `gh api 'repos/{owner}/{repo}/deployments?sha=<head>'`, then the deployment's `statuses`: `environment_url`.
- GitLab: `glab api 'projects/:id/deployments?order_by=created_at&sort=desc'`, the entry with this `sha`: `environment.external_url`.

None found: omit it.
