# Sub-agents hold the Dock's terminals and run scripts

Amends phase 12's sub-agent policy, which kept `start_terminal`, `stop_terminal` and `write_terminal` from every sub-agent and left `list_run_scripts` out of their tool lists.

Without those tools, a sub-agent that needs the app running can only start it in the background of its own shell. The user can't see that process in the Dock or stop it there, and nothing keeps a second sub-agent from starting another copy beside it. No playbook mentioned the Dock either, so even the root, which held the tools, had no reason to look there first.

## Decision

**Every sub-agent holds the terminal ops.** Managers and Leaves get `start_terminal`, `stop_terminal`, `write_terminal` and `list_run_scripts`, as the root has them; they already held `list_terminals`, `read_terminal_output` and `focus_dock_tab`. The tree's guardrails still apply (8 open terminals and 10 starts a minute for the whole tree), and so do Plan Mode's refusals, the Permission mode and the refusal of a heavy line typed at a shell. `Withheld::SUB_UNLISTED`, which only `list_run_scripts` used, goes.

**The playbook prefers the Dock for long-running processes.** The "In this Workspace" section every Session reads says to start a dev server or a watcher as a run script when one fits, to read `list_terminals` first, and to use a run script that already runs instead of starting it again. When another run script holds the slot, or none fits, the agent leaves it running and uses a shell: a Dock shell or its own (its Harness's shell tool included). `start_terminal`'s description says the same. The `conflict` a second start gets now names `read_terminal_output`, says to use a shell when the running script isn't the one needed, and says to restart only when the change needs it.

The terminal service already runs one setup script and one run script per Workspace at a time, so two agents can't run the same run script twice; the playbook has them check before they try, and keeps one agent's server from being stopped to make room for another's command.

## Considered options

- **A gate rule that refuses a dev server in the agent's own shell.** `ensemblr_policy::gate` could match `npm run dev`, `vite` or a trailing `&` and point at `start_terminal`, as it points heavy commands at `run_queued`. The user asked for agents to be encouraged, and a list of server commands would refuse real work (`vite build`, a short job sent to the background) on a guess.
- **Only the root starts terminals, and sub-agents ask it.** This keeps phase 12's sets, but a Leaf would need a round trip through its Manager and the root for each restart, and the root would have to know which server each part of its work needs.
- **The running terminals in each turn's preamble.** Every agent would see the Dock without a call, at a cost in tokens on every turn, and the list goes stale within the turn. `list_terminals` costs one call when it matters.

## Consequences

- A sub-agent can stop or restart a run script that the user or another agent relies on. The playbook and the `conflict` answer tell it not to without reason; nothing enforces that.
- A Leaf's terminals count against its tree's limit of 8, so a fan-out of Leaves that each open a shell reaches the limit sooner.
- A terminal is no way around the compute queue. A heavy line typed at a Dock shell is refused before anything is typed, as before, and a heavy setup or run script holds one of the queue's slots while it runs (ADR 0114). The playbook says so beside the run script guidance.
- The Leaf and Manager playbooks no longer list terminals among what they can't do.
