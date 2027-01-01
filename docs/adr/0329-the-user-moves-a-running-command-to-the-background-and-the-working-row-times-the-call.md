# The user moves a running command to the background, and the working row times the call

Applies to Ensemblr and, for the working row, to Concierge. Amends [ADR 0210](0210-background-work-and-the-goal-are-live-session-state-the-daemon-holds-and-stop-ends-the-turn-only.md), which gave the user a stop for background work and nothing for a command that holds the turn.

An agent started a render in the background, then waited for it with a `sleep` loop in the foreground, for up to nine minutes (PS-534). The loop watched the wrong file. The render ended 46 seconds into it, and Claude Code held back both its notice and the user's message, because it delivers those only between tool calls. Stop was the user's only way out. The working row read "Running a command · 9m 34s", which was the turn's time. The command had run for about 6m 50s.

## Decision

**The line of a command that holds the turn has a Move to background button.** It sends Claude Code's `background_tasks` request with that call's `tool_use_id`. The command keeps running and joins the activity strip, the call returns, and the turn goes on. A message sent while the command ran then reaches the agent.

**The daemon says which calls can move.** `SessionActivity::foreground_calls` lists the calls whose shell commands Claude Code reports in the foreground. Claude Code reports one after it has run for two or three seconds, so a quick command never shows the button, and a press finds what it names. A call leaves the list when its command moves or ends, or when its result arrives.

**`move_to_background` is a Session capability, by version.** It is on from Claude Code 2.1.358, the version the request was proven on. Codex, Pi and Muse Code have no such request, so there is no button for them.

**A miss is no failure.** When the command ended or moved already, or Claude Code finds no match, the request is done and the turn is left alone. When Claude Code refuses, the app says so in a toast and the button stays.

**It is the user's action.** It works in every mode and isn't on the agent control table, as ADR 0210 has it for a stop.

**The working row shows the time of the call it names.** The time counts from when the call was made, as the duration on its line does once it returns. In Ensemblr the row names the newest call that runs. Concierge's "Running 3 tools" counts from the first of them to start. With no call running, and while the agent writes, thinks or waits for the user, the row shows the turn's time as before.

**The playbook says how to wait.** A root Session on Claude Code is told that a background command's end starts a new turn, so it ends its turn or does other work. A sub-agent is told to run what it must wait for in the foreground, or to wait with a time limit on the path the tool gave it. It isn't told to end its turn, because `wait_for_agents` takes that as its report.

## Why

Stop throws the turn away to get one message through. Claude Code's own terminal has Ctrl+B for this, and the daemon already recorded a command that moved.

## Alternatives weighed

- **Move the command when the user writes.** It would also send ordinary builds and tests to the background, whose end the agent needs before it goes on. Rejected.
- **One button on the working row.** With two commands running it could only offer one of them. Rejected for a button on each command's line, where a sub-agent's card has its Stop in Concierge.
- **Let the app offer it for every running shell call.** The button would flash on each quick command, and a press in the first seconds would find no match. Rejected.
- **End or refuse a command that waits too long.** Some long commands are meant to be long. Rejected.

## Consequences

- Concierge gets the working row only. It stops an idle Chat's Harness after ten minutes, doesn't count background commands as work ([ADR 0168](0168-a-tasks-harness-stops-once-the-task-has-nothing-to-do.md)) and doesn't list them, so a moved command could end without anyone knowing.
- A command a Subagent runs has the button too, on its line in the opened card.
- Claude Code moves every foreground task when the request names no call. Ensemblr always names one.
