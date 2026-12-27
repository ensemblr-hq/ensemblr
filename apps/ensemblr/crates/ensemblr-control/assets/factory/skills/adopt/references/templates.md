# Rendering the repo contract

How `templates/repo/` of this plugin (`${CLAUDE_PLUGIN_ROOT}`) and a pack become the **repo contract** in a target repo. `adopt` and the `build` foundation both write it by hand from this file.

Each template lands at the same path in the target. Fill every placeholder; none may be left in the result.

## Placeholders

| Placeholder | In | Value |
| --- | --- | --- |
| `{{project_name}}` | `AGENTS.md` | the repo's name |
| `{{pack}}`, `{{base_branch}}` | `AGENTS.md`, `verify.md`, `settings.toml` | the pack's `id`; the base branch |
| `{{gates}}` | `AGENTS.md` | one row per gate: ``\| <name> \| `<command>` \| <where> \|``, `<where>` being `local`, `CI` or `local, CI`. Escape a pipe inside a command as `\|` |
| `{{visual_paths}}`, `{{visual_widths}}`, `{{visual_states}}`, `{{visual_themes}}` | `verify.md` | the pack's `[visual]`, comma-separated, each path in backticks; the paths corrected to where this repo's UI files live |
| `{{explore_marker}}`, `{{implement_marker}}` | `settings.toml` | the two marker names; unless the user chose others, `Needs triage` and `Ready for agent` |
| `{{linear_teams}}`, `{{linear_projects}}`, `{{kaneo_projects}}` | `settings.toml` | TOML arrays of strings: `["WEB"]` |

Delete `[linear]` when the repo has no Linear tracker, `[kaneo]` when it has none on Kaneo, and `linear.projects` when the whole team belongs to this repo.

With a Kaneo tracker, add this line under the first paragraph of the Factory section in `AGENTS.md`, because Ensemblr's Kaneo tools ask for the organization and an issue's key alone does not name it:

```markdown
Kaneo organization: `<organization id or slug>`
```

## From the pack

| Pack part | Goes to |
| --- | --- |
| `[[gates]]` | the Gates table; `where` `ci` is written `CI` |
| `[visual]` | the Visual matrix |
| `verify.md` | its sections go into `.ensemblr-factory/verify.md`, between `## Always` and `## Visual matrix`. Core ids are `V1` to `V9`, pack ids start at `V10` |
| `[ensemblr]` | `.ensemblr/settings.toml`: `setup` as `scripts.setup`, `[ensemblr.run.<name>]` as `[scripts.run.<name>]`, `file_include_globs` at the top level, above the first table |
| `ci/` | the app's own CI, below |

`generic` has no gates, and its `setup = "true"` is a stand-in: take the gates, the install command and the dev command from the repo.

## Files that need more than a copy

- `CLAUDE.md` is a symlink to `AGENTS.md`. With only a `CLAUDE.md` there: `git mv CLAUDE.md AGENTS.md && ln -s AGENTS.md CLAUDE.md`. With both as real files: move what only `CLAUDE.md` says into `AGENTS.md`, then make the symlink.
- `.out-of-scope/` starts with its `.gitkeep`.
- `.env.example` lists every variable the code reads, without values.

## Merging into files that exist

An existing value is never overwritten.

- **`.ensemblr/settings.toml`**: add each key and table that is missing. A key with another value stays, and is a **conflict**. Keep comments and order.
- **`AGENTS.md`, `GLOSSARY.md`, `verify.md`**: add each missing section. A section that is there stays; add the gates and lines it lacks. An id in `verify.md` keeps its meaning: a pack line whose id is taken gets the next free number.
- **`.gitignore`**: add the missing lines.
- **`docs/adr/`**: add `0000-template.md` unless the repo has an ADR format of its own.

Report every conflict as file, key, the value kept and the value proposed. A conflict in `automations.*`, `linear.teams`, `linear.projects` or `kaneo.projects` changes what pickup takes: say how.

## The app's own CI

One file, `.github/workflows/ci.yml` or `.gitlab-ci.yml`, for the gates whose Where holds `CI`:

- one job per gate, named after it, running its command;
- on change requests and on pushes to the base branch;
- each job set up by the pack's snippet: the steps of `ci/github-setup.yml` after `actions/checkout`, or `ci/gitlab-setup.yml` as `default:`. A pack without one: the toolchain and install command the repo's lockfile names;
- read-only token permissions, and no secret unless a gate cannot run without it.

It names nothing of the factory: no token, script or label. `build` always writes it. `adopt` leaves existing CI as it is, and writes this file only when the repo has none and the user says yes.

## Done when

- `grep -rn '{{' AGENTS.md .ensemblr .ensemblr-factory` prints nothing;
- `.ensemblr/settings.toml` parses as TOML;
- `readlink CLAUDE.md` prints `AGENTS.md`;
- each gate's command exists in the repo.
