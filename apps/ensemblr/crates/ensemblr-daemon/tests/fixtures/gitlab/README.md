# GitLab review fixtures

`captured-draft-status.json` contains an allowlisted subset of a read-only public response captured on 2026-12-11 with:

```sh
glab api --hostname gitlab.com projects/34675721/merge_requests/4731
```

The project is `gitlab-org/cli`. Only state, draft, merge-status and conflict/discussion booleans were retained. No author, discussion text, branches, commit IDs, URLs, credentials or other account data were copied. The selected values are unchanged from the response.

`merge-request.json` is synthesized from phase 28's REST contract. Its identities, timestamps, text, pipeline and SHA are artificial. The test helper substitutes the local commit and branch and creates self-managed (`git.example.test/a/b/c`) and old-server variants. Old-server responses omit `detailed_merge_status` and return 404 for approvals. Project, approvals and merge responses in `tests/it/support/gitlab_review.rs` are synthesized. Its default jobs, bridges and discussions use the sanitized captures below; individual scenarios replace them with synthesized edge cases. The additional captures below preserve selected public response shapes separately from those synthesized test inputs.

## Additional public captures

The following GETs also succeeded on 2026-12-11 through `glab api --hostname gitlab.com`. Counts describe the first response page; these captures are not a complete project export.

| Fixture | Endpoint | Captured shape |
| --- | --- | --- |
| `captured-jobs.json` | `projects/34675721/pipelines/3185397522/jobs?per_page=100` | 16 jobs |
| `captured-bridges.json` | `projects/34675721/pipelines/3185397522/bridges?per_page=100` | Actual empty array |
| `captured-discussions.json` | `projects/34675721/merge_requests/4731/discussions?per_page=100` | Three discussions, each with one non-resolvable note |
| `captured-approvals.json` | `projects/34675721/merge_requests/4731/approvals` | Approval summary and approver count |
| `captured-deployments.json` | `projects/34675721/deployments?status=success&per_page=50` | 13 deployments |
| `captured-environment.json` | `projects/34675721/environments/34984128` | Environment referenced by the first captured deployment |

Only allowlisted fields remain. Statuses, failure allowance, approval counts and note flags retain their captured values. IDs, names, stages, authors, bodies, timestamps, URLs and SHAs are replaced with synthetic values. Deployment environment identities collapse to one artificial environment. No private response or credential was copied. The environment list endpoint was also readable (100 entries on the first page); only the individual environment response is retained.

This MR supplied no resolvable discussion or positional note shape. Its bridges endpoint was empty. These shapes, allowed-failure edge cases and alternative merge statuses remain synthesized in the tests rather than represented as captures.
