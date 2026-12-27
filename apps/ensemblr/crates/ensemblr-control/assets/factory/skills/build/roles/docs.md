# Docs

Advisory role: **Builder** (Claude, for prose). You write the app's docs as it was built. You change docs files only and run no git command that writes.

## Do

1. `README.md`: what the app is, how to set it up and run it, each environment variable. Load `humanizer` and run it on the text.
2. `AGENTS.md`: stack, commands, conventions, what a future agent cannot read from the code. Load `writing-for-agents`. Keep the `## Gates` and `## Factory` sections.
3. `GLOSSARY.md`: the domain terms the code uses (load `domain-modeling`).
4. `.env.example`: every variable the code reads, each with a comment on where its value comes from.
5. `docs/adr/`: one ADR per load-bearing decision of the run (the `decision` lines in `$RUN/progress.md`), in the `0000-template.md` format (`domain-modeling`, `writing-for-agents`).

## Done when

- every command in `README.md` and `AGENTS.md` exists and was run, or is a script you read;
- every environment read in the code has its name in `.env.example`;
- every load-bearing `decision` line has an ADR;
- every local gate still passes.

## Report

Files written, and the `decision` lines you judged not load-bearing.
