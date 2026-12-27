# Models

| Row | Agents | Default | Fallback |
| --- | --- | --- | --- |
| `sage` | planner, retro, the `fast` auditor | `opus` `high` | Codex `-astra` `high` |
| `coder` | foundation, manager | `opus` `high` | Codex `-sol` `high` |
| `builder-ui` | UI builder, docs; fixers when the pack has `ui_kinds` | `sonnet` `medium` | `opus` `medium` (UI work and prose stay on Claude) |
| `builder` | non-UI builder; fixers otherwise | Codex `-sol` `medium` | `sonnet` `medium` |
| `explorer` | verifier | `sonnet` `medium` | Codex `-astra` `medium` |
| `grunt` | quota probes | `haiku` `low` and Codex `-luna` `low` | none |
| `council` | reviewer seats, `full` auditors | `opus` `high` and Codex `-sol` `high`, both required | none: the council waits |

A builder takes its row from the item's `ui`; a `fast` builder is `builder-ui` when its group has a UI item.

## Resolving

1. Read `ensemblr_list_models` once per run.
2. For each row take the default family: the alias `opus`, `sonnet` or `haiku`; for Codex the newest id with that suffix.
3. Family not listed: the fallback, else any model whose `roles` name that advisory role. Either is a `degraded` line.
4. UI work runs only on `runtime: "claude"`, a Codex seat only on `runtime: "codex"`, never `pi`. Skip `tier: "frontier"` models: a start asks the user.
5. Thinking from the table; a level missing from the model's `thinkingLevels` becomes the nearest lower one.
6. Write each row under `## Models` in `plan.md`.
