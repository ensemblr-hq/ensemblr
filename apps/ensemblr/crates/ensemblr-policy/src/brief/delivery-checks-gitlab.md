6. Watch the pipeline with `glab ci status --live`, or with `glab ci status --wait` to return once it ends, and read its jobs with `glab ci get --with-job-details`. A watch that your tool's time limit cut off hasn't finished, so run it again.
   - A failed job is a finding for step 4. Read its log with `glab ci trace <job-id>`, fix it, run the checks, and push a new commit, never an amended one.
   - Read the discussions and line comments (`glab mr view --comments`, or `glab api projects/:fullpath/merge_requests/<iid>/discussions --paginate`) once the pipeline settles, after each push, and before you report. Never reply to or resolve a discussion, and never summon a review bot.
   - When something is red that you didn't cause, a flake or an outage gets one `glab ci retry <job-id>`, and a missing secret or a failing base branch goes in your report.
   - A pipeline that stays pending for 30 minutes without moving is reported as pending.
