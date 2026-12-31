//! The one entry point: [`gate`] judges one tool call in one [`Moment`].
//!
//! The order inside it (the plan's §2.1), each step answering only if the
//! one before passed:
//!
//! 1. Ensemblr's own control tools pass: the control layer gates them
//!    itself (phase 12, with [`crate::control`]'s lists). A bare
//!    `ensemblr_<op>` is one only to a caller that spells them so (Pi),
//!    and only for an op those lists place.
//!    Then a tool of a Connector the user turned Off is refused (ADR 0145).
//! 2. A write under a linked directory is refused in every mode (ADR 0109:
//!    read-only without a sandbox), and so is a write from a Session in a
//!    Child worktree into the root, outside its `.context/`, or into another
//!    child (ADR 0207).
//! 3. `EnterPlanMode` is refused in every mode: Plan Mode is the user's
//!    toggle. The control tool submits a planning root's plan. A native
//!    `ExitPlanMode` that reaches the gate can still submit from a planning
//!    root; descendants and Sessions outside Plan Mode are refused.
//! 4. A shell command that starts a Harness CLI (`codex exec`, `claude -p`,
//!    `pi -p`, ADR 0235) is refused in every mode and role, before the
//!    classifier, so Plan Mode's agent reads this reason, not Plan Mode's.
//! 5. While classifying (Plan Mode, or the Workspace Read only): the tool's
//!    kind ([`crate::kind`]), the read-only shell classifier for a shell
//!    command and for the code context-mode's tools run, whatever the
//!    trust list says, then the trust list or, on Claude Code, the MCP
//!    server's own read-only annotation, which only clear a tool neither
//!    knows. A planning descendant doesn't ask the user. In Plan Mode alone, a file tool may
//!    write a scratch file under `.context/` ([`in_scratch`]).
//! 6. AFK: a question is refused with what to do instead, the shell's
//!    history deny list, a user MCP tool named for merging.
//! 7. Heavy, only while the queue is on (`Moment::queue` is enabled): a heavy
//!    command outside the queue is refused, naming `run_queued`.
//! 8. A Connector set to Ask first (ADR 0145) asks the user, or is
//!    refused while AFK is on. Off was refused at step 1½, before
//!    anything else could pass the call.
//! 9. Pass.

use std::borrow::Cow;
use std::path::{Path, PathBuf};

use ensemblr_base::is_hidden;
use ensemblr_core::HarnessId;
use ensemblr_core::connector::{ConnectorRule, ConnectorSetting};
use ensemblr_core::links::lexical;
use ensemblr_core::permission::{PermissionMode, RefuseReason};
use ensemblr_core::queue::QueueSettings;
use serde_json::Value;

use crate::reason;
use crate::shell::{self, HarnessLaunch, HeavyMatch};
use crate::tool::{self, Code, ToolKind, kind};

/// Where the caller stands in its delegation tree (ADR 0111), from its
/// lineage's depth. A sub-agent whose lineage can't be proven is a Leaf.
/// Until phase 12 records lineage, every Session is a Root.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Role {
    /// Depth 0.
    Root,
    /// Depth 1.
    Manager,
    /// Depth 2, or unproven.
    Leaf,
}

/// How a caller spells Ensemblr's control tools, so a refusal names the
/// tool it holds: `mcp__ensemblr__ensemblr_exit_plan_mode` on Claude Code
/// and Codex, `ensemblr_exit_plan_mode` on Pi.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Spelling {
    /// `mcp__ensemblr__ensemblr_<name>`.
    Mcp,
    /// `ensemblr_<name>`.
    Bare,
}

impl Spelling {
    /// How `harness` spells them.
    #[must_use]
    pub const fn of(harness: HarnessId) -> Self {
        match harness {
            HarnessId::Pi => Self::Bare,
            HarnessId::ClaudeCode | HarnessId::Codex | HarnessId::Muse | HarnessId::Fake => {
                Self::Mcp
            }
        }
    }

    /// The control tool `name` (`exit_plan_mode`) as the caller holds it.
    #[must_use]
    pub fn tool(self, name: &str) -> String {
        match self {
            Self::Mcp => format!("mcp__ensemblr__ensemblr_{name}"),
            Self::Bare => format!("ensemblr_{name}"),
        }
    }

    /// Whether `tool` is one of Ensemblr's control tools as this spelling
    /// holds them. A bare name counts only for an op the control layer
    /// serves: a Pi extension's own `ensemblr_sync` is no control tool.
    #[must_use]
    pub fn controls(self, tool: &str) -> bool {
        match self {
            Self::Mcp => tool::control(tool),
            Self::Bare => tool::bare_control(tool),
        }
    }
}

/// Everything about the Session a call comes from that the gate reads,
/// from the daemon's in-memory snapshot: no I/O on the hot path.
#[derive(Debug, Clone, Copy)]
pub struct Moment<'a> {
    /// The user's Stop holds (ADR 0247): the Session's own calls are
    /// refused.
    pub stopped: bool,
    /// Plan Mode is on.
    pub plan: bool,
    /// AFK is on.
    pub afk: bool,
    /// The Workspace's Permission mode.
    pub mode: PermissionMode,
    /// The Session's role.
    pub role: Role,
    /// Its Harness.
    pub harness: HarnessId,
    /// How it spells the control tools.
    pub spelling: Spelling,
    /// The tools the user vouched for as read-only: config.json's
    /// `providers.claudeReadOnlyTools` on Claude Code (only `mcp__` names
    /// and `Skill` count), `providers.piReadOnlyTools` on Pi, none on Codex (Q14).
    pub trusted: &'a [String],
    /// The `mcp__<server>__<tool>` names the Session's MCP servers annotate
    /// read-only and not destructive, as its Harness reported them. They
    /// count on Claude Code alone, whose own plan mode trusts the same
    /// annotation.
    pub annotated: &'a [String],
    /// The compute queue's settings. With `enabled` off no command is held
    /// for the queue.
    pub queue: &'a QueueSettings,
    /// The Session's linked directories, as the user picked them.
    pub linked: &'a [PathBuf],
    /// The Workspace's worktree, canonical: the cwd relative paths are in.
    /// A Session in a Child worktree has the child's.
    pub worktree: &'a Path,
    /// The root worktree, canonical, when the Session works in a Child
    /// worktree; `None` in the root. Such a Session writes only its own
    /// worktree and the root's `.context/`: the rest of the root and its
    /// sibling children, the other folders beside its own, are refused
    /// (ADR 0207).
    pub root: Option<&'a Path>,
    /// The resolved Claude Code `projects` folders whose memory files may not
    /// be written, none while the Harness keeps its own memory.
    pub memory_folders: &'a [PathBuf],
    /// The Session's Connectors set to Ask first or Off (ADR 0145).
    pub connectors: &'a [ConnectorRule],
}

impl Moment<'_> {
    /// Whether the classifier runs: Plan Mode, or the Workspace Read only
    /// (ADR 0109: Read only runs Plan Mode's classifier on every call).
    #[must_use]
    pub const fn classifying(&self) -> bool {
        self.plan || matches!(self.mode, PermissionMode::ReadOnly)
    }
}

/// One tool call, as a driver reported it.
#[derive(Debug, Clone, Copy)]
pub struct Call<'a> {
    /// The tool, in Claude Code's names (every driver reports them, ADR
    /// 0087, 0089): `Bash`, `Write`, `mcp__server__tool`.
    pub tool: &'a str,
    /// Its input.
    pub input: &'a Value,
    /// It comes from one of the Harness's own sub-agents (Claude Code's
    /// `agent_id` is set): a native sub-agent never submits a plan or asks
    /// the user.
    pub sub_agent: bool,
}

/// The gate's answer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Gate {
    /// Let it through: the Permission mode and the Harness's own rules
    /// still apply after.
    Pass,
    /// Refuse it.
    Refuse(Refusal),
    /// The user's Stop holds: refuse it with nothing recorded and no Steer,
    /// which would start more work.
    Stopped,
    /// The call's Connector is set to Ask first (ADR 0145): the user
    /// approves it, whatever the Permission mode.
    AskFirst {
        /// The Connector.
        server: String,
    },
    /// A planning root submitted its plan through Claude Code's own
    /// `ExitPlanMode`: the daemon saves it and ends the turn.
    SubmitPlan {
        /// Its title, when the input names one.
        title: Option<String>,
        /// The plan, as Markdown.
        plan: String,
    },
}

/// A refusal: the code the timeline records and the app words (ADR 0115),
/// and the sentence the model reads.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Refusal {
    /// Why, as a code.
    pub code: RefuseReason,
    /// What the model is told, in English, ending with what to do instead.
    pub message: String,
}

impl Refusal {
    /// The gate couldn't judge the call, so it is blocked: the daemon's
    /// answer when the Session's [`Moment`] can't be read.
    #[must_use]
    pub fn unreachable() -> Self {
        Self::new(RefuseReason::Unreachable, reason::UNREACHABLE)
    }

    /// `tool` writes `target`, under the linked directory `dir`, which the
    /// chat may read but never change.
    #[must_use]
    pub fn linked(tool: &str, target: &Path, dir: &Path) -> Self {
        Self::new(
            RefuseReason::LinkedDirectory,
            format!(
                "`{tool}` writes `{}`, under the linked directory `{}`, which this chat may read \
                 but never change. Make the change in the workspace, or tell the user what should \
                 change there.",
                target.display(),
                dir.display()
            ),
        )
    }

    /// Refuses a native memory write, naming the save tool in `spelling`.
    #[must_use]
    pub fn harness_memory(spelling: Spelling) -> Self {
        Self::new(
            RefuseReason::HarnessMemory,
            format!(
                "Ensemblr keeps one memory for every agent. Save this with `{}` instead of a file.",
                spelling.tool("save_memory")
            ),
        )
    }

    /// `tool` writes `target`, outside the Child worktree `worktree` the
    /// Session works in, where only the root's `context` is open to it.
    #[must_use]
    pub fn other_worktree(tool: &str, target: &Path, worktree: &Path, context: &Path) -> Self {
        Self::new(
            RefuseReason::OtherWorktree,
            format!(
                "`{tool}` writes `{}`, outside your child worktree `{}`. You write only there, \
                 and scratch files may also go under the root's `{}/`. Report what should change \
                 elsewhere, and your orchestrator makes the change.",
                target.display(),
                worktree.display(),
                context.display()
            ),
        )
    }

    /// `tool` writes `target`, which the disk resolves outside the planning
    /// Session's scratch folders ([`in_scratch`]): a link in `.context/`
    /// leads elsewhere.
    #[must_use]
    pub fn outside_scratch(tool: &str, target: &Path) -> Self {
        Self::new(
            RefuseReason::PlanMode,
            format!(
                "`{tool}` writes `{}`, outside `.context/` once its links are followed. While \
                 Plan Mode is on, only scratch files under `.context/` change, never through a \
                 link and never in `.context/plans/`.",
                target.display()
            ),
        )
    }

    /// `launch` starts a Harness CLI from a shell: agents start other agents
    /// only as Ensemblr Sessions (ADR 0235). `spelling` names the control
    /// tools as the caller holds them.
    #[must_use]
    pub fn harness_launch(spelling: Spelling, launch: &HarnessLaunch) -> Self {
        Self::new(
            RefuseReason::HarnessLaunch,
            reason::HARNESS_LAUNCH
                .replace("{launch}", &launch.label)
                .replace("{start}", &spelling.tool("start_conversation"))
                .replace("{models}", &spelling.tool("list_models")),
        )
    }

    /// The refusal of `command`, a shell command line, while AFK is on:
    /// `None` unless AFK's history deny list holds it (ADR 0197). The gate
    /// asks it of an agent's own shell, and the daemon of what a control
    /// call queues or types.
    #[must_use]
    pub fn afk_history(command: &str) -> Option<Self> {
        shell::afk_denial(command).map(|denial| {
            Self::new(
                RefuseReason::AfkHistory,
                format!("{} {}", denial.message, reason::AFK_HISTORY),
            )
        })
    }

    fn new(code: RefuseReason, message: impl Into<String>) -> Self {
        Self {
            code,
            message: message.into(),
        }
    }
}

/// The folder of a worktree its Sessions' scratch files go in.
const CONTEXT_DIR: &str = ".context";
/// The folder under [`CONTEXT_DIR`] the daemon keeps plans in: `PLAN_DIR`.
const PLANS: &str = "plans";

/// Pi's tools the trust list never clears (its schema): the trust list
/// clears only a tool nothing else knows.
const NEVER_TRUSTED: &[&str] = &["bash", "edit", "write", "powershell", "mcp", "mcpScript"];

/// Judges `call` in `moment`. Total: what it can't classify while
/// classifying is refused. Under 1 µs typical. It allocates only to read
/// what it must: a shell command it classifies, or a write's path while
/// the Session has linked directories or works in a Child worktree; a pass
/// of anything else allocates
/// nothing.
#[must_use]
pub fn gate(moment: &Moment<'_>, call: &Call<'_>) -> Gate {
    gate_with_display_name(moment, call, None, &[])
}

/// Judges `call` in `moment`, using `display_name` only in Codex's refusal text
/// and `resolved`, the paths the call writes as the disk has them, against the
/// memory folders only. Ensemblr's control tools are judged by
/// [`control_call`].
#[must_use]
pub fn gate_with_display_name(
    moment: &Moment<'_>,
    call: &Call<'_>,
    display_name: Option<&str>,
    resolved: &[PathBuf],
) -> Gate {
    if moment.stopped && !call.sub_agent {
        return Gate::Stopped;
    }
    let kind = match kind(call.tool, call.input) {
        ToolKind::Control if tool::control(call.tool) || moment.spelling == Spelling::Bare => {
            return control_call(moment, call);
        }
        ToolKind::Control => ToolKind::Unknown { name: call.tool },
        kind => kind,
    };
    let connector = crate::connector::of(moment, call);
    if let Some(rule) = connector.filter(|rule| rule.setting == ConnectorSetting::Off) {
        return Gate::Refuse(crate::connector::off(rule));
    }
    if let Some(refusal) = write_refusal(moment, call, kind, resolved) {
        return Gate::Refuse(refusal);
    }
    if let Some(gate) = plan_gate(moment, call, kind) {
        return gate;
    }
    if let Some(refusal) = shell_refusal(moment, call, kind, display_name) {
        return Gate::Refuse(refusal);
    }
    match connector {
        Some(rule) => crate::connector::ask_first(moment, rule),
        None => Gate::Pass,
    }
}

/// Returns a refusal for write `kind` from `call` when `moment` protects
/// its linked directories, other worktrees or native memory, the last also
/// by the call's `resolved` paths.
fn write_refusal(
    moment: &Moment<'_>,
    call: &Call<'_>,
    kind: ToolKind<'_>,
    resolved: &[PathBuf],
) -> Option<Refusal> {
    let ToolKind::Write { path, from } = kind else {
        return None;
    };
    linked(moment, call.tool, [path, from])
        .or_else(|| other_worktree(moment, call.tool, [path, from]))
        .or_else(|| {
            let spelled = [path, from].into_iter().flatten().map(Path::new);
            spelled
                .chain(resolved.iter().map(PathBuf::as_path))
                .any(|path| {
                    moment.memory_folders.iter().any(|projects| {
                        ensemblr_core::permission::in_claude_memory(path, moment.worktree, projects)
                    })
                })
                .then(|| Refusal::harness_memory(moment.spelling))
        })
}

/// The verdict on a plan tool: entering Plan Mode is refused, leaving it is
/// [`plan_exit`]'s; `None` for any other tool.
fn plan_gate(moment: &Moment<'_>, call: &Call<'_>, kind: ToolKind<'_>) -> Option<Gate> {
    match kind {
        ToolKind::PlanEnter => Some(Gate::Refuse(Refusal::new(
            RefuseReason::PlanEnter,
            reason::PLAN_ENTER,
        ))),
        ToolKind::PlanExit { plan, title } => Some(plan_exit(moment, call, plan, title)),
        _ => None,
    }
}

/// The first refusal for a Harness CLI launch, Plan Mode and Read only, AFK and
/// the compute queue, in that order, for `kind` in `moment`.
fn shell_refusal(
    moment: &Moment<'_>,
    call: &Call<'_>,
    kind: ToolKind<'_>,
    display_name: Option<&str>,
) -> Option<Refusal> {
    harness_launched(call, kind)
        .map(|launch| Refusal::harness_launch(moment.spelling, &launch))
        .or_else(|| {
            moment
                .classifying()
                .then(|| classify(moment, call, kind, display_name))
                .flatten()
        })
        .or_else(|| moment.afk.then(|| afk(call, kind)).flatten())
        .or_else(|| queue_refusal(moment, call, kind))
}

/// The refusal for a heavy shell command that must go through the compute
/// queue, if `call`, of kind `kind` in `moment`, runs one.
fn queue_refusal(moment: &Moment<'_>, call: &Call<'_>, kind: ToolKind<'_>) -> Option<Refusal> {
    command_lines(call, kind).find_map(|command| {
        shell::heavy(command, moment.queue).map(|found| queued(moment, &found, command))
    })
}

/// The verdict on `call`, one of Ensemblr's own control tools, in
/// `moment`: it passes, the control layer judging it, except
/// `exit_plan_mode` from a descendant and a native sub-agent's save or
/// deletion for all repositories. A native sub-agent calls under its root's
/// Session, which the control layer can't tell apart: it would submit the
/// root's plan, and write with the root's right to all repositories. Its
/// native `ExitPlanMode` is refused the same way ([`plan_exit`]).
fn control_call(moment: &Moment<'_>, call: &Call<'_>) -> Gate {
    if call.tool.ends_with("ensemblr_exit_plan_mode") && descends(moment, call) {
        return Gate::Refuse(Refusal::new(RefuseReason::Descendant, reason::DESCENDANT));
    }
    let writes = ["ensemblr_save_memory", "ensemblr_delete_memory"]
        .iter()
        .any(|tool| call.tool.ends_with(tool));
    if writes && call.sub_agent && call.input["place"] == "all" {
        return Gate::Refuse(Refusal::new(
            RefuseReason::Descendant,
            reason::MEMORY_DESCENDANT,
        ));
    }
    Gate::Pass
}

/// `ExitPlanMode`: a planning root's plan, or a refusal.
fn plan_exit(
    moment: &Moment<'_>,
    call: &Call<'_>,
    plan: Option<&str>,
    title: Option<&str>,
) -> Gate {
    if !moment.plan {
        return Gate::Refuse(Refusal::new(
            RefuseReason::NotPlanning,
            reason::NOT_PLANNING,
        ));
    }
    if descends(moment, call) {
        return Gate::Refuse(Refusal::new(RefuseReason::Descendant, reason::DESCENDANT));
    }
    match plan.filter(|plan| !plan.trim().is_empty()) {
        Some(plan) => Gate::SubmitPlan {
            title: title.map(str::to_owned),
            plan: plan.to_owned(),
        },
        None => Gate::Refuse(held(
            moment,
            call,
            RefuseReason::PlanMode,
            "`ExitPlanMode` needs the whole plan in its `plan` input.",
        )),
    }
}

/// Returns a refusal if `kind` may write in `moment`, using `call` for policy
/// and `display_name` only for Codex's unvouched-tool message.
fn classify(
    moment: &Moment<'_>,
    call: &Call<'_>,
    kind: ToolKind<'_>,
    display_name: Option<&str>,
) -> Option<Refusal> {
    let code = if moment.plan {
        RefuseReason::PlanMode
    } else {
        RefuseReason::ReadOnly
    };
    let tool = call.tool;
    match kind {
        ToolKind::Read
        | ToolKind::Web
        | ToolKind::OwnTasks
        | ToolKind::StopShell
        | ToolKind::SubAgent
        | ToolKind::Control
        | ToolKind::PlanExit { .. }
        | ToolKind::PlanEnter => None,
        ToolKind::Question => (moment.plan && descends(moment, call))
            .then(|| Refusal::new(RefuseReason::Descendant, reason::DESCENDANT)),
        ToolKind::Write {
            path: Some(path),
            from: None,
        } if scratch(moment, path) => None,
        ToolKind::Write { path, .. } => {
            let what = path.map_or(Cow::Borrowed("a file"), |path| {
                Cow::Owned(format!("`{path}`"))
            });
            Some(held(moment, call, code, format!("`{tool}` writes {what}.")))
        }
        ToolKind::Shell { command: None } => Some(held(
            moment,
            call,
            code,
            format!("Ensemblr can't read the command `{tool}` would run."),
        )),
        ToolKind::Shell {
            command: Some(command),
        } => shell::read_only(command)
            .err()
            .map(|denial| held(moment, call, code, denial.message)),
        ToolKind::Worktree => Some(held(
            moment,
            call,
            code,
            format!(
                "`{tool}` moves the session to another worktree. To work in a worktree of its own, \
                 start a sub-agent with `{}` and `worktree: \"new\"`.",
                moment.spelling.tool("start_conversation")
            ),
        )),
        ToolKind::Mcp { name } => match tool::runs_code(name, call.input) {
            Some(running) => ran(moment, call, running, code),
            None if trusted(moment, name) => None,
            None => Some(unvouched(moment, call, name, display_name)),
        },
        ToolKind::Unknown { name } if trusted(moment, name) => None,
        ToolKind::Unknown { name } => Some(unvouched(moment, call, name, display_name)),
    }
}

/// The shell command lines `call`, of kind `kind`, runs: its own command
/// when it is a shell tool, or the shell code context-mode's tools run for
/// it.
fn command_lines<'a>(call: &Call<'a>, kind: ToolKind<'a>) -> impl Iterator<Item = &'a str> {
    let own = match kind {
        ToolKind::Shell { command } => command,
        _ => None,
    };
    let code = match own {
        Some(_) => Vec::new(),
        None => match tool::runs_code(call.tool, call.input) {
            Some(Code::Shell(commands)) => commands,
            Some(Code::Other) | None => Vec::new(),
        },
    };
    own.into_iter().chain(code)
}

/// The Harness CLI `call`, of kind `kind`, starts from a shell.
fn harness_launched(call: &Call<'_>, kind: ToolKind<'_>) -> Option<HarnessLaunch> {
    command_lines(call, kind).find_map(shell::harness_launch)
}

/// The refusal of `name`, a tool Ensemblr knows nothing of and nobody
/// vouched for, using `display_name` only in Codex's message.
fn unvouched(
    moment: &Moment<'_>,
    call: &Call<'_>,
    name: &str,
    display_name: Option<&str>,
) -> Refusal {
    let cause = if moment.harness == HarnessId::Codex {
        let name = codex_tool_label(display_name.unwrap_or(name));
        format!("Ensemblr can't vouch for `{name}` as read-only.")
    } else {
        format!(
            "Ensemblr can't vouch for `{name}` as read-only; if it only reads, the user can trust \
             it in Ensemblr's settings."
        )
    };
    held(moment, call, RefuseReason::Unvouched, cause)
}

/// The verdict on `code`, what one of context-mode's tools runs: shell code
/// passes only if each of its command lines is one the read-only shell
/// classifier vouches for; code in another language is refused with
/// `reason`.
fn ran(
    moment: &Moment<'_>,
    call: &Call<'_>,
    code: Code<'_>,
    reason: RefuseReason,
) -> Option<Refusal> {
    match code {
        Code::Shell(lines) => lines
            .into_iter()
            .find_map(|line| shell::read_only(line).err())
            .map(|denial| held(moment, call, reason, denial.message)),
        Code::Other => Some(held(
            moment,
            call,
            reason,
            format!(
                "Ensemblr vouches only for shell code as read-only, and `{}` runs another \
                 language.",
                call.tool
            ),
        )),
    }
}

/// Whether a write of `path` is a scratch file Plan Mode lets through: Plan
/// Mode is on, the Workspace isn't Read only, and the path, as written,
/// lies in the Session's scratch folders ([`in_scratch`]).
fn scratch(moment: &Moment<'_>, path: &str) -> bool {
    moment.plan
        && moment.mode != PermissionMode::ReadOnly
        && in_scratch(
            moment.worktree,
            moment.root,
            &lexical(&moment.worktree.join(path)),
        )
}

/// Whether `target`, an absolute path, is a scratch file a planning Session
/// in `worktree` may write: under its `.context/`, or under the `root`
/// worktree's when `worktree` is one of its Child worktrees (ADR 0207), but
/// never `.context/` itself or what lies in `.context/plans/`, which hold
/// the plans the user reviews. A case-insensitive disk (macOS's) opens
/// `PLANS` and `planſ` as that folder, so `plans` is matched in any case
/// and a first folder that isn't plain ASCII is refused. The daemon asks
/// it again of the path as the disk resolves it, which a link would hide
/// from the gate.
#[must_use]
pub fn in_scratch(worktree: &Path, root: Option<&Path>, target: &Path) -> bool {
    [Some(worktree), root].into_iter().flatten().any(|tree| {
        target
            .strip_prefix(tree.join(CONTEXT_DIR))
            .ok()
            .and_then(|rest| rest.components().next())
            .and_then(|first| first.as_os_str().to_str())
            .is_some_and(|first| first.is_ascii() && !first.eq_ignore_ascii_case(PLANS))
    })
}

/// The most characters of a Codex tool name to quote in a refusal.
const MAX_CODEX_TOOL_LABEL: usize = 256;

/// Returns a bounded label for `name`, a tool name from outside Ensemblr,
/// for display only: its first 256 characters without control characters,
/// without the invisible formatting characters such as a bidi override, which
/// can reverse how the text around it reads, and without backticks, which
/// could break the quoted name in a refusal.
#[must_use]
pub fn codex_tool_label(name: &str) -> String {
    name.chars()
        .take(MAX_CODEX_TOOL_LABEL)
        .filter(|character| !is_hidden(*character) && !character.is_control() && *character != '`')
        .collect()
}

/// Whether the trust list clears `name` on the caller's Harness, or, on
/// Claude Code, its MCP server's own read-only annotation.
/// Uses `moment` for the Harness and trust lists and returns whether trust applies.
fn trusted(moment: &Moment<'_>, name: &str) -> bool {
    let listed = moment.trusted.iter().any(|trusted| trusted == name);
    match moment.harness {
        HarnessId::ClaudeCode | HarnessId::Fake => {
            let mcp = name.starts_with("mcp__");
            let annotated = moment.annotated.iter().any(|tool| tool == name);
            (listed && (mcp || name == "Skill")) || (mcp && annotated)
        }
        HarnessId::Pi => listed && !NEVER_TRUSTED.contains(&name),
        HarnessId::Muse => listed && (name.starts_with("mcp__") || name == "Skill"),
        HarnessId::Codex => false,
    }
}

/// While AFK is on: the refusal of `call`, of kind `kind`, when it is a
/// question, runs a command on the history deny list, or is a user MCP tool
/// named for merging.
fn afk(call: &Call<'_>, kind: ToolKind<'_>) -> Option<Refusal> {
    match kind {
        ToolKind::Question => Some(Refusal::new(RefuseReason::Afk, reason::AFK_QUESTION)),
        ToolKind::Mcp { name } if merge_named(name) => Some(Refusal::new(
            RefuseReason::AfkHistory,
            format!(
                "`{name}` merges a pull or merge request. {}",
                reason::AFK_HISTORY
            ),
        )),
        _ => command_lines(call, kind).find_map(Refusal::afk_history),
    }
}

/// A user MCP tool named for merging a pull or merge request (best
/// effort): a word holding `merge` (or `accept`) beside `pull`, `pr` or
/// `mr`, or beside a `merge request` that isn't the noun of another verb
/// (`list_merge_requests` reads; `accept_merge_request` and
/// `merge_merge_request` merge).
fn merge_named(name: &str) -> bool {
    let has = |word: &str, part: &str| {
        word.as_bytes()
            .windows(part.len())
            .any(|window| window.eq_ignore_ascii_case(part.as_bytes()))
    };
    let is = |word: &str, names: &[&str]| names.iter().any(|name| word.eq_ignore_ascii_case(name));
    let nouns = ["mergerequest", "mergerequests"];
    let mut found: Vec<&str> = words(name).collect();
    let pair = found.windows(2).rposition(|pair| {
        matches!(pair, [first, second]
                if is(first, &["merge"]) && is(second, &["request", "requests"]))
    });
    if let Some(at) = pair {
        found.drain(at..at + 2);
    }
    let named = pair.is_some()
        || found.iter().any(|word| {
            is(
                word,
                &[
                    "pull",
                    "pulls",
                    "pr",
                    "prs",
                    "pullrequest",
                    "pullrequests",
                    "mr",
                    "mrs",
                ],
            ) || is(word, &nouns)
        });
    let merging = found
        .iter()
        .any(|word| (has(word, "merge") && !is(word, &nouns)) || is(word, &["accept"]));
    named && merging
}

/// `name`'s words, split at what isn't a letter or a digit and where a
/// lowercase letter meets an uppercase one.
fn words(name: &str) -> impl Iterator<Item = &str> {
    let mut rest = name;
    std::iter::from_fn(move || {
        rest = rest.trim_start_matches(|letter: char| !letter.is_ascii_alphanumeric());
        let bytes = rest.as_bytes();
        if bytes.is_empty() {
            return None;
        }
        let end = bytes
            .windows(2)
            .position(|pair| {
                matches!(pair, [before, at] if !at.is_ascii_alphanumeric()
                    || (at.is_ascii_uppercase() && before.is_ascii_lowercase()))
            })
            .map_or(bytes.len(), |before| before + 1);
        let (word, after) = rest.split_at(end);
        rest = after;
        Some(word)
    })
}

/// The refusal of a heavy command outside the queue.
fn queued(moment: &Moment<'_>, found: &HeavyMatch, command: &str) -> Refusal {
    Refusal::new(
        RefuseReason::ComputeQueue,
        format!(
            "`{}` is a heavy command, and heavy commands run through Ensemblr's compute queue so \
             the machine stays usable: call `{}` with `command` set to this command line \
             instead: {command}",
            found.label,
            moment.spelling.tool("run_queued"),
        ),
    )
}

/// The refusal of a write under one of the Session's linked directories.
fn linked(moment: &Moment<'_>, tool: &str, paths: [Option<&str>; 2]) -> Option<Refusal> {
    if moment.linked.is_empty() {
        return None;
    }
    paths.into_iter().flatten().find_map(|path| {
        let target = lexical(&moment.worktree.join(path));
        let dir = moment
            .linked
            .iter()
            .find(|dir| target.starts_with(lexical(dir)))?;
        Some(Refusal::linked(tool, &target, dir))
    })
}

/// The refusal of a write from a Session in a Child worktree into the root,
/// outside its `.context/`, or into a sibling child: a folder beside its
/// own, `<root>/worktrees/<repo>/<workspace>/<child>` (ADR 0205, 0207).
fn other_worktree(moment: &Moment<'_>, tool: &str, paths: [Option<&str>; 2]) -> Option<Refusal> {
    let root = moment.root?;
    paths.into_iter().flatten().find_map(|path| {
        let target = lexical(&moment.worktree.join(path));
        in_other_worktree(moment.worktree, root, &target).then(|| {
            Refusal::other_worktree(tool, &target, moment.worktree, &root.join(".context"))
        })
    })
}

/// Whether `target`, an absolute path, is one a Session in the Child
/// worktree `worktree` of the root worktree `root` may not write: in the
/// root outside its `.context/`, or in a sibling child, a folder beside
/// `worktree` (ADR 0207). The daemon asks it again of the path as the disk
/// resolves it, which a symlink or `~` would hide from the gate.
#[must_use]
pub fn in_other_worktree(worktree: &Path, root: &Path, target: &Path) -> bool {
    let in_root = target.starts_with(root) && !target.starts_with(root.join(".context"));
    let in_sibling = worktree
        .parent()
        .is_some_and(|siblings| target.starts_with(siblings) && !target.starts_with(worktree));
    in_root || in_sibling
}

/// The caller is a planning descendant: a native sub-agent, or a Session
/// below the root.
fn descends(moment: &Moment<'_>, call: &Call<'_>) -> bool {
    call.sub_agent || moment.role != Role::Root
}

/// A refusal while classifying: `cause`, then what to do instead.
fn held(
    moment: &Moment<'_>,
    call: &Call<'_>,
    code: RefuseReason,
    cause: impl AsRef<str>,
) -> Refusal {
    let cause = cause.as_ref();
    let message = if !moment.plan {
        format!("{cause} {}", reason::READ_ONLY)
    } else if descends(moment, call) {
        format!("{cause} {}", reason::DESCENDANT)
    } else {
        format!("{cause} {}", escape_hatch(moment.spelling))
    };
    Refusal::new(code, message)
}

/// Names the control tool in the caller's spelling and explains the fallback.
pub(crate) fn escape_hatch(spelling: Spelling) -> String {
    let exit = format!(
        "`{}`, or, if you don't have that tool, by ending your turn with the whole plan as \
         your final message",
        spelling.tool("exit_plan_mode")
    );
    reason::ESCAPE_HATCH.replace("{exit}", &exit)
}

#[cfg(test)]
mod tests;
