# {{project_name}}

Read before you change anything:

- `GLOSSARY.md`: the domain's words. Use them in code, docs and prompts.
- `docs/adr/`: the load-bearing decisions. A change that contradicts one adds an ADR that supersedes it.
- `.ensemblr-factory/verify.md`: the checks a change passes before it is done.

## Gates

Each command checks and changes no file. Rows with `local` run on this machine, through Ensemblr's compute queue; rows with `CI` run in the repo's own CI.

| Gate | Command | Where |
| --- | --- | --- |
{{gates}}

## Conventions

- `.env.example` lists every environment variable the app reads. Secrets come from Ensemblr or CI variables, never from a file.
- A dev server binds `${ENSEMBLR_PORT:-<framework default>}`.
- Follow the repository's commit style; without one, `<type>: <description>`.

## Factory

This repo follows the repo contract of Ensemblr's factory: pack `{{pack}}`, base branch `{{base_branch}}`.

| File | Holds |
| --- | --- |
| `.ensemblr-factory/verify.md` | the verify checklist and the visual matrix |
| `.ensemblr/settings.toml` | setup and run scripts, the automations with their ready markers, the tracker scope |
| `.out-of-scope/<slug>.md` | one rejected idea per file; read before proposing one |

A `.out-of-scope/` file:

```markdown
# <Title of the rejected idea>

**Decision:** <one sentence>
**Why:**
- <reason>
**Rejected in:** <item ref or pull request>
```
