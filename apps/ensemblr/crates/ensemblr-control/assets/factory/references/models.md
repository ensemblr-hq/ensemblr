# Models

Ensemblr's playbook says how to choose a model and a thinking level for a sub-agent. These are the advisory roles each factory job asks for:

| Job | Advisory role |
| --- | --- |
| planner, auditor, reviewer | Sage |
| foundation, manager | Coder |
| builder, fixer, docs | Builder |
| verifier | Explorer |

- Thinking: medium; high for a difficulty you can name.
- **Two reviewers** means two fresh reviewers side by side with the same brief, on two vendors when `allowedRuntimes` offers them, otherwise on one. Neither sees the other's report. A missing second vendor is noted in the pull request and keeps nothing a draft.
- A model out of quota: use another listed one. None left: report it.
- Under native delegation, choose among the models your sub-agent tool runs.
- `build` writes its choices under `## Models` in `plan.md`, one line per job.
