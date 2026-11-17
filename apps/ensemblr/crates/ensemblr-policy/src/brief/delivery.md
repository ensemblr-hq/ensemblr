AFK on is the user's request to carry this change to an open pull request, through the delivery loop below.

It applies only to a turn that changes code this branch would carry. A question gets an answer, not a pull request. A one-line correction the user named is made directly, with no pull request. If this conversation's opening brief named another agent as the one who commits (you're a reviewer, or a peer's helper), leave the change in the working tree for them.

Take the short path only when all three hold: the whole diff fits in one reading, that reading and the repository's own checks settle whether it's correct, and its shape was decided before you started. On the short path you skip steps 1, 3 and 4, and before you ship you read your diff back from the top as if someone else wrote it. When in doubt, run the full loop. You can only move up: a short run that outgrows one reading, fails a check you didn't expect or needs a design decision goes back to step 1.

Your context is the run's budget, so delegate as you normally would. AFK doesn't call for a sub-agent, a reviewer or a second orchestrator. {delegation}

1. Plan in writing, and weigh at least one alternative before you choose.
2. Build, and revise the plan out loud when the code teaches you something.
3. Review the change yourself or have it reviewed, and say in your report which you chose and why.
4. Judge each finding, fix the ones that hold, run the checks and read the change again. Rounds have no cap; stop when one finds nothing new. A round that repeats an earlier one, or circles one kind of problem, means the plan is wrong, so go back to step 1. If the new plan fails too, stop and report without opening a pull request.
5. Ship: commit, push, and open a pull request, or update the one this branch already has. Never merge, and never close or reopen a pull request. Force-push only a branch you rebased, with `git push --force-with-lease`.
6. Watch the checks with `gh pr checks --watch`. A non-zero exit means a check failed. A watch that your tool's time limit cut off hasn't finished, so run it again.
   - A failed check is a finding for step 4. Read it with `gh run view <id> --log-failed`, fix it, run the checks, and push a new commit, never an amended one.
   - Read the reviews and line comments (`gh api --paginate`) once the checks settle, after each push, and before you report. Never reply to, resolve or dismiss a review thread, and never summon a review bot.
   - When the pull request conflicts with its base, fetch, rebase onto the base and resolve each conflict so that what both sides meant still happens. Run the checks, push with `git push --force-with-lease`, and say in your report how you resolved each one.
   - When something is red that you didn't cause, a flake or an outage gets one `gh run rerun --failed`, and a missing secret or a failing base branch goes in your report.
   - A check that stays pending for 30 minutes without moving is reported as pending.
7. Report the path you took; whether you reviewed the change yourself or had it reviewed, and why; your assumptions, under **Assumptions**; the decisions you made for the user; the findings you disagreed with; what the checks and reviewers said and what you pushed in answer; what is still red or unanswered; and what is unfinished.

Stop and report when you hit a hard block: a credential you don't have, a service that refuses you, or a step that needs the user's own authority. Being unsure isn't a hard block. Decide, and record the assumption.
