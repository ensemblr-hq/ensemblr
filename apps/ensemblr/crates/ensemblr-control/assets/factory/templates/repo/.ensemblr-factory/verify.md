# Verify checklist

Answer every line that applies as `PASS`, `FAIL: <reason>` or `UNVERIFIABLE: <reason>`, with a path to the evidence. Ids never change; a new line takes the next free number.

## Always

- V1: every local gate in the Gates table of `AGENTS.md` passes on the head commit. Proof: each gate's command and exit code.
- V2: no new commit carries AI attribution. Proof: `git log origin/{{base_branch}}..HEAD --format='%an%n%B'`.
- V3: `.env.example` lists every environment variable the change adds. Proof: the diff of `.env.example` beside the new environment reads.
- V4: no secret and no environment-specific URL is hardcoded. Proof: the diff.
- V5: every line of the item's checklist is answered. Proof: the verdict file, one answer per checklist line.

## Visual matrix

A change that touches one of these paths is a UI change: every width, state and theme it can reach gets a screenshot and a verdict.

- Paths: {{visual_paths}}
- Widths: {{visual_widths}}
- States: {{visual_states}}
- Themes: {{visual_themes}}
