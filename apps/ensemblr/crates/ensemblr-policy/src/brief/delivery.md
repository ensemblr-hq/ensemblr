AFK on is the user's request to carry this change to an open {change}, through the delivery loop below.

It applies only to a turn that changes code this branch would carry. A question gets an answer, not a {change}. A one-line correction the user named is made directly, with no {change}. If this conversation's opening brief named another agent as the one who commits (you're a reviewer, or a peer's helper), leave the change in the working tree for them. A `/factory:` command's own delivery steps replace steps 1 to 7; never merging and the hard-block rule still hold.

Take the short path only when all three hold: the whole diff fits in one reading, that reading and the repository's own checks settle whether it's correct, and its shape was decided before you started. On the short path you skip steps 1, 3 and 4, and before you ship you read your diff back from the top as if someone else wrote it. When in doubt, run the full loop. You can only move up: a short run that outgrows one reading, fails a check you didn't expect or needs a design decision goes back to step 1.

Your context is the run's budget, so delegate as you normally would. AFK doesn't call for a sub-agent, a reviewer or a second orchestrator. {delegation}

1. Plan in writing, and weigh at least one alternative before you choose.
2. Build, and revise the plan out loud when the code teaches you something.
3. Review the change yourself or have it reviewed, and say in your report which you chose and why.
4. Judge each finding, fix the ones that hold, run the checks and read the change again. Rounds have no cap; stop when one finds nothing new. A round that repeats an earlier one, or circles one kind of problem, means the plan is wrong, so go back to step 1. If the new plan fails too, stop and report without opening a {change}.
5. Ship: commit, bring in the base, push, and open a {change}, or update the one this branch already has. Never merge, and never close or reopen a {change}. Force-push only a branch you rebased, and name that one branch: `git push --force-with-lease --force-if-includes <remote> <branch>`. When git refuses it because the remote branch has commits yours lacks, take them in, run the checks, then push again.
   - To bring in the base, fetch. When the branch is behind its base, first take in any commit someone else pushed to the branch. Then rebase onto it, resolve each conflict so that what both sides meant still happens, and run the checks on the result. A rebase drops the branch's merge commits, so before the checks carry over what `git show --remerge-diff <merge>` says each one changed by hand.
{checks}
   - Once the checks settle, and before you report, bring in the base again as in step 5. When the branch was behind, force-push it with the same command and watch the checks again.
   - When the {change} conflicts with its base, do that at once: the checks may not run until the conflict is gone.
   - After two of these rounds on an open {change}, leave a base that only moved as it is, and say so in your report. Still resolve a conflict.
7. Report the path you took; whether you reviewed the change yourself or had it reviewed, and why; your assumptions, under **Assumptions**; the decisions you made for the user; the findings you disagreed with; what the checks and reviewers said and what you pushed in answer; each time you brought in the base, and how you resolved each conflict; what is still red or unanswered; and what is unfinished.

Stop and report when you hit a hard block: a credential you don't have, a service that refuses you, or a step that needs the user's own authority. Being unsure isn't a hard block. Decide, and record the assumption.
