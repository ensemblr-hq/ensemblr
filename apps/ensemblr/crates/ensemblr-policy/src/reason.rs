//! The sentences refusals share and the daemon's own answers to the model
//! (the plan's §1.1.3, §1.2, §1.1.2). Model-facing English (ADR 0115):
//! the app never shows these; it words the [`crate::RefuseReason`] code.
//! `{exit}` names the control tool `exit_plan_mode` in the caller's
//! spelling and gives the final-message fallback.

/// What every Plan Mode refusal of a root ends with.
pub const ESCAPE_HATCH: &str = "Plan Mode is on, so nothing in this workspace changes until the \
     user approves a plan, but for scratch files under `.context/`. Keep reading and planning; \
     when the plan is ready, submit the whole of it with {exit}.";

/// What every Read only refusal ends with, outside Plan Mode.
pub const READ_ONLY: &str = "The workspace is Read only, so Ensemblr refuses anything that \
     writes, or runs what it can't vouch for as read-only. Keep to reading; if the work needs a \
     change, say what it is and ask the user to change the workspace's Permission mode.";

/// What a planning descendant is told instead.
pub const DESCENDANT: &str = "You are a planning investigator. Report what you found to the \
     agent that started you; you don't submit plans or ask the user.";

/// A native sub-agent's save or deletion for all repositories.
pub const MEMORY_DESCENDANT: &str = "Only a conversation the user opened saves for all \
     repositories, and you are its sub-agent. Save it for this repository, or report it.";

/// A write for all repositories that no note from the gate matches.
pub const MEMORY_UNMATCHED: &str = "Ensemblr couldn't match this to a call the conversation \
     itself made, so nothing changed. Call the tool again; if that fails too, tell the user. \
     Don't save it for this repository instead.";

/// A plan that no note from the gate matches.
pub const PLAN_UNMATCHED: &str = "Ensemblr couldn't match this to a call the conversation itself \
     made, so the plan wasn't submitted. Call the tool again; if that fails too, tell the user.";

/// The gate couldn't judge the call (the Session's record, the config or a
/// lock wasn't there), so it was blocked.
pub const UNREACHABLE: &str = "Ensemblr couldn't confirm whether this call is allowed, so it was \
     blocked. Retry once; if it fails again, tell the user the app isn't answering.";

/// The answer to a plan's submission, which ends the turn.
pub const PLAN_SUBMITTED: &str = "Your plan was saved and is in front of the user. Stop here; \
     their decision arrives as your next message.";

/// A question while AFK is on, on every Harness.
pub const AFK_QUESTION: &str = "The user is away (AFK is on), so Ensemblr won't put a question \
     to them. Decide it yourself: take the most defensible reading, act on it, and list the \
     assumption in your final message under a heading **Assumptions**. Don't ask again.";

/// A write outside the Workspace while AFK is on: refused rather than
/// approved or left waiting (Q4), pointing a scratch file at `.context/`.
pub const AFK_OUTSIDE: &str = "The user is away (AFK is on), and this writes outside the \
     workspace, which needs their confirmation, so Ensemblr refused it. Put a scratch file \
     (notes, a log, a script, output to keep) under the workspace's `.context/` folder instead \
     of `/tmp`: git ignores it and nothing needs confirming. If the change belongs outside the \
     workspace, leave it for the user and say so in your report.";

/// AFK's history deny list (ADR 0197).
pub const AFK_HISTORY: &str = "AFK never merges a pull or merge request, answers review threads, or \
     rewrites history beyond rebasing its own branch and pushing it with `git push \
     --force-with-lease`; leave it for the user and say so in your report.";

/// `ExitPlanMode` outside Plan Mode.
pub const NOT_PLANNING: &str = "Plan Mode isn't on, so there is no plan to submit. Carry on.";

/// `EnterPlanMode`: Plan Mode is the user's toggle.
pub const PLAN_ENTER: &str = "Ensemblr's Plan Mode is the user's to turn on. Carry on in the \
     mode you're in; if you think a plan should come first, say so.";

/// A call of a Connector the user turned Off for this Session (ADR 0145).
/// `{server}` is its name.
pub const CONNECTOR_OFF: &str = "The user turned the `{server}` MCP server off for this chat, so \
     Ensemblr refuses its tools. Do the work without it, or tell the user it needs `{server}` \
     and ask them to allow it in the composer's Connectors panel.";

/// A call of a Connector set to Ask first while AFK is on: nobody is there
/// to ask, so it is refused rather than left waiting.
pub const AFK_ASK_FIRST: &str = "The user is away (AFK is on), and every call of this MCP \
     server's tools needs their approval first. Ensemblr refused it. Leave it for the user and \
     say so in your report.";

/// A Harness CLI started from an agent's shell (ADR 0235). `{launch}` is
/// what matched, `{start}` and `{models}` the control tools in the caller's
/// spelling.
pub const HARNESS_LAUNCH: &str = "`{launch}` starts another agent outside Ensemblr, where the \
     user can't see or steer it. Start it as a Session instead: `{start}` with a `model` of that \
     Harness from `{models}`. If you can't (you are a Leaf, the Harness isn't in \
     `allowedRuntimes`, or this Session delegates natively), do the work yourself, or say in your \
     report that it needs another agent.";
