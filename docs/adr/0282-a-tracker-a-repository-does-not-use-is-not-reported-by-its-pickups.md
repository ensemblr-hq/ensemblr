# A tracker a repository doesn't use is not reported by its pickups

Amends [ADR 0275](0275-an-automation-can-pick-up-ready-issues-and-start-a-session-for-each.md).

ADR 0275 had a pickup and each of its runs say that a connected tracker without a scope was skipped. Accounts belong to the user and scopes to a repository, so someone with both Linear and Kaneo connected read "Kaneo issues aren't picked up: name at least one Kaneo project" on every repository that lives on Linear. Nothing was wrong there, and the warning couldn't be dismissed.

## Decision

**A connected tracker without a scope is reported only when the repository names nothing on the other one either.** Then the scope may have been forgotten, and no Linear or Kaneo issue would ever start. A repository that names a team or a project on one tracker has said where its issues are.

**A list that can't be read is still reported**, whatever the other tracker names. The file means to use that tracker, and its issues would otherwise go missing without a word. This holds for `linear.teams`, `linear.projects` and `kaneo.projects`, and for a pick that can't be read. A tracker with such a list counts as used when the other one is judged.

What is picked up doesn't change. A tracker without a scope is skipped as before.

## Limits

- A repository that uses only GitHub or GitLab labels is still told about each connected tracker it names nothing on. The daemon can't tell it from one whose scope was forgotten.
- A repository on Linear whose Kaneo scope was forgotten isn't told. Settings lists the links in effect, so what is missing can be seen there.
- The record of a run from before this change keeps its notice until the next run.
