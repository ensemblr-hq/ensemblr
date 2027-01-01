6. Watch the checks with `gh pr checks --watch`. A non-zero exit means a check failed. A watch that your tool's time limit cut off hasn't finished, so run it again.
   - A failed check is a finding for step 4. Read it with `gh run view <id> --log-failed`, fix it, run the checks, and push a new commit, never an amended one.
   - Read the reviews and line comments (`gh api --paginate`) once the checks settle, after each push, and before you report. Never reply to, resolve or dismiss a review thread, and never summon a review bot.
   - When something is red that you didn't cause, a flake or an outage gets one `gh run rerun --failed`, and a missing secret or a failing base branch goes in your report.
   - A check that stays pending for 30 minutes without moving is reported as pending.
