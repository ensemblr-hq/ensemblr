# A long message never folds

Once a turn settles, everything up to its last tool call folds behind its work line, and what the agent said last stays in view as the answer (ADR 0031). Both apps fold by that rule, `timeline::fold` in `ensemblr-ui`. Agents often write their answer and then make a few more calls: they log time, save a memory, close a sub-agent's tab, or read a message the user sent while they worked. If they say anything after those calls, even "Logged the time.", that line becomes the answer and the real one folds away. A user has no reason to open a line that reads "Worked for 4m · 31 tool calls" to look for it.

## Decision

**A message that takes more than one line, or runs past 280 characters, stays in view where it came.** Only the agent's short notes between calls fold with the work: one line of at most 280 characters once the blank space around it is trimmed. The answer is still what the agent said last. It keeps its row of actions and still comes after what the work kept in view. A long message before it keeps its place among the sub-agent cards, the answered Questions and the messages the user sent while the turn ran.

**The 280 characters come from the user's transcripts.** Across 2,285 Claude Code turns, the agent wrote 8,765 notes between calls. Half were under 96 characters, 99% were at most 196, and fewer than 0.3% ran past 280 characters or took a second line. Of the last messages, 47% took more than one line. The few long notes were what this decision is for: answers followed by bookkeeping calls, progress reports in long orchestrator turns, and written plans.

**Both apps classify the words the same way.** `Part::Said` carries whether they run long, and `Part::said(text)` decides it, so Concierge's rows and Ensemblr's lines fold alike.

## Considered options

- **Keep the message before the last calls only when what follows them is short.** A two-line closer ("Logged the time.\nNext: …") would still hide the answer, and so would a full second answer to a message the user sent while the agent worked, which is how the case that prompted this decision played out.
- **Fold no words at all, only calls.** Every turn would show its running notes ("Reading the config.", "Now the tests.") above the answer.
- **Tell agents to make every call before their final message.** Ensemblr's playbook already says so. Hooks and the user's own rules still add calls after the answer, and Concierge's Tasks don't read the playbook.
- **Let known bookkeeping tools not count as work.** The app can't tell which of the user's MCP tools are bookkeeping. In the case that prompted this decision, the call after the answer logged time through an MCP server.

## Consequences

- ADR 0031's "Claude's notes between the calls included" now covers only the short notes.
- An agent that restates its answer after its last calls shows both versions.
- Copy under the answer copies only what the agent said last, not a long message above it.
- A short answer followed by calls and an even shorter closer still folds. The transcripts suggest this is rare.
