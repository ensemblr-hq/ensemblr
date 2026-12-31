# Agents start other agents only as Ensemblr Sessions

Amended by ADR 0324: `muse exec`, `muse serve`, `muse acp` and `muse attach` are refused too.

Amends ADR 0121.

An Orchestrator, and a skill it had loaded, ran `codex exec` from a shell to get a second opinion. The user can't see, steer or stop an agent started that way. It also escapes everything the gate enforces: Plan Mode, Read only, AFK and the compute queue never see its tool calls, and its work isn't in the Workspace's timeline. Ensemblr already starts agents of any Harness as Sessions (`start_conversation` with a `model`), where all of that applies. ADR 0121's gate judged the shell line like any other command, and nothing in it stopped a Harness CLI.

## Decision

**The gate refuses a Harness CLI launched from a shell, in every mode and every role.** The refused forms, matched by the program's basename, behind the wrappers `env`, `timeout`, `sudo` and the like, and inside `bash -c`, `sh -c` and `nix develop -c`:

- `codex exec`, `codex e` and `codex review`. The subcommand is the first word after Codex's global options, whose values (`-m`, `-c`, `-C`, `-s`, `-a`, `-i`, `-p`, `--profile`, `--add-dir` and the rest of the list in `shell/harness.rs`) are skipped.
- `claude` with `-p` or `--print` among its words.
- `pi` with `-p`, `--print` or `--mode`.

`codex login status`, `codex --version`, `codex mcp list`, `claude --version`, `claude mcp list`, `claude doctor` and `pi --list-models` pass.

The check is a new step in the gate, before the classifier, so in Plan Mode the agent reads this reason and not Plan Mode's. The refusal has its own code, `RefuseReason::HarnessLaunch`, which the app words. The sentence the model reads names the program, says the user can't see or steer it, and points at `start_conversation` with a `model` of that Harness from `list_models`. Where that isn't possible (a Leaf, a Harness outside `allowedRuntimes`, a Session that delegates natively) it says to do the work or report that another agent is needed.

A line typed into a Dock shell through `write_terminal` gets the same check, with the same sentence, before anything is typed. The orchestration playbook says the same thing in prose.

## Considered options

- **Playbook text only.** A model that has a skill telling it to run `codex exec` follows the skill. Text didn't stop it, and the gate is the one enforcer (ADR 0121).
- **Refusing only for Leaves or only while AFK.** A Root's shell launch escapes the user's view as much as a Leaf's, and the rule has to hold when nobody is watching.

## Consequences

- A script that calls a CLI inside, such as `python3 codex_image.py`, still passes: the gate reads the command line only, as it does for AFK's deny list. `codex-imagegen`'s Python wrapper keeps working.
- A Leaf, or a Session that delegates natively, can't get a Codex second opinion. It does the work or says in its report that it needs another agent.
- Short flags are matched by their letters, so an unrelated `-p` on a program named `claude` or `pi` is refused too. Words after a `--` belong to another command and are ignored.
- A line the lexer can't read because it nests too deep passes this check, where AFK's list refuses it.
- Some launches pass on purpose: package runners (`npx @openai/codex exec`, `bunx`, `pnpm dlx`), a CLI run through `xargs` (`xargs claude -p`), `codex cloud`, and a command split by a backslash and a newline across lines typed through `write_terminal`, since each line is judged alone. A heredoc body is text unless the heredoc feeds a shell (`bash <<'EOF'`), or it is unquoted and a `$(…)` or backtick substitution in it runs in this shell. Only the heredoc's opener is checked, so `cat <<'EOF' | bash` with `codex exec x` in the body passes: the gate doesn't track a pipeline's later stages. An unquoted heredoc's body is read with the shell's quoting rules, which the shell doesn't apply there, so a substitution after an apostrophe or inside quotes in the body (`don't $(codex exec x)`) passes too. `codex exec --help` and `-h` print usage and pass, but not after a `--`, where they are the prompt.
