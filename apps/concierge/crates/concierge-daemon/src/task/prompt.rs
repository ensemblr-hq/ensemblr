//! What a Task's `claude` is told about Concierge and about the Task, after
//! Claude Code's own system prompt (ADR 0014, ADR 0036).
//!
//! The text every Task at one Access level shares comes first and the
//! Task's own values come last, so the prompt cache stays valid from one
//! Task to the next. It points at `concierge --help` rather than copying
//! it, so it can't drift from the terminal client.

use std::path::{Path, PathBuf};

use concierge_core::{
    AccessLevel, ApprovalMode, Automation, Grant, Harness, Project, Run, RunCause, Task, Trigger,
    TriggerKind,
};
use concierge_protocol::AgentSettings;
use ensemblr_base::memory::{BACKGROUND, Note, block};
use ensemblr_bridge::ops::SharedMemory;

use crate::agents::SERVER_NAME;

/// What a Task's `claude` is told beyond the Task itself.
#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct Surroundings<'a> {
    /// The command that runs Concierge's terminal client: `concierge`, or
    /// its full path when the login shell's `PATH` doesn't find it. `None`
    /// when the daemon has none next to it.
    pub(crate) terminal_client: Option<&'a Path>,
    /// The Run the Task is, when an Automation started it.
    pub(crate) run: Option<&'a RunOrigin>,
    /// The Memory of the Task's Project, when it is in one (ADR 0090).
    pub(crate) memory: Option<Memory<'a>>,
    /// The Folders the Task reaches but only reads, at the paths its
    /// `claude` gets them with `--add-dir` (ADR 0093).
    pub(crate) read_only: &'a [PathBuf],
    /// Ensemblr's root while Ensemblr is installed: no Task writes it.
    pub(crate) ensemblr_root: Option<EnsemblrRoot<'a>>,
    /// The names of the linked Ensemblr Projects the Task's token reaches:
    /// their agents are in its reach.
    pub(crate) ensemblr_reached: &'a [String],
    /// The names of the linked Ensemblr Projects no token reaches now.
    pub(crate) ensemblr_unreached: &'a [String],
    /// Whether it starts agents, or is one.
    pub(crate) agents: Agents,
}

/// What a Harness is told about agents (ADR 0325).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) enum Agents {
    /// Nothing: it has no tools to start one.
    #[default]
    None,
    /// How it starts them, under these settings.
    Starts(AgentSettings),
    /// That it is one.
    Started,
}

/// Ensemblr's root, as a Task is told of it.
#[derive(Debug, Clone, Copy)]
pub(crate) struct EnsemblrRoot<'a> {
    /// The directory of Ensemblr's Projects' clones and Workspaces.
    pub(crate) path: &'a Path,
    /// Where the Task reads the linked Projects: each one's clone and its
    /// Workspaces' directory that it reaches (ADR 0187).
    pub(crate) reads: &'a [ensemblr_bridge::ops::EnsemblrProject],
}

/// A Project's Memory, as a Task is told of it.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Memory<'a> {
    /// The directory every Harness reads and adds to.
    pub(crate) directory: &'a Path,
    /// The start of its index, `MEMORY.md`, when there is one.
    pub(crate) index: Option<&'a str>,
}

/// The Run a Task is and the Automation that started it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct RunOrigin {
    pub(crate) run: Run,
    /// The Automation as it is now, or `None` once it's deleted.
    pub(crate) automation: Option<Automation>,
}

/// The text appended to the system prompt of `task`'s `claude`. `project`
/// is the Task's Project and `scratch` its Scratch.
pub(crate) fn system_prompt(
    task: &Task,
    project: Option<&Project>,
    scratch: &Path,
    surroundings: Surroundings<'_>,
) -> String {
    let level = task.access().level();
    let client = usable_client(level, surroundings.terminal_client).map(shell_word);
    let mut paragraphs = vec![concierge(task.harness().agent())];
    paragraphs.push(match &client {
        Some(client) => terminal_client(client),
        None => UNREACHABLE.to_owned(),
    });
    paragraphs.push(SCRATCH.to_owned());
    paragraphs.push(skills(client.as_deref()));
    // How an answer draws a chart (ADR 0132), the same line Ensemblr gives.
    paragraphs.push(ensemblr_chart::INSTRUCTIONS.to_owned());
    paragraphs.extend(agents(task.harness(), surroundings.agents));
    paragraphs.push(values(task, project, scratch, surroundings));
    // Claude Code loads the Memory itself, through `autoMemoryDirectory`.
    if task.harness() != Harness::ClaudeCode
        && let Some(memory) = surroundings.memory
    {
        paragraphs.push(memory_paragraph(memory));
    }
    paragraphs.join("\n\n")
}

/// What the agent on `harness` is told about the agents it can start, or
/// about being one, as `agents` says; `None` when there is nothing to say.
fn agents(harness: Harness, agents: Agents) -> Option<String> {
    let settings = match agents {
        Agents::None => return None,
        Agents::Started => return Some(AN_AGENT.to_owned()),
        Agents::Starts(settings) => settings,
    };
    let reach = if settings.cross_harness {
        "They run on any Harness this computer has (Claude Code, Codex, Pi or Muse Code), and \
         `list_harnesses` says which ones and their models."
            .to_owned()
    } else {
        format!(
            "They run on {harness}, as this Task does: the user turned the other Harnesses off \
             for this. `list_harnesses` lists the models."
        )
    };
    let which = match (settings.native.of(harness), settings.cross_harness) {
        (Some(true), true) => format!(
            "For help on {harness} use its own subagents. Use these tools for another Harness, \
             or a model you pick."
        ),
        (Some(true), false) => format!(
            "For help use {harness}'s own subagents, and these tools when you want to pick the \
             model."
        ),
        (Some(false) | None, _) => "Use these tools for every agent you start.".to_owned(),
    };
    Some(format!(
        "You can start agents in this Task with the `{SERVER_NAME}` tools. {reach} {which} An \
         agent has this Task's Access level, Folders and Scratch, and doesn't see this \
         conversation, so its prompt has to say everything it needs. Its answer comes to you, \
         not to the user. Never start a Harness from a shell instead."
    ))
}

/// What an agent is told about being one.
const AN_AGENT: &str = "You are an agent in this Task: its own agent gave you one piece of the \
     work, and what you write goes there, not to the user. Your last message is your answer, and \
     the only one that is read, so put everything asked for in it. What you left running in the \
     background stops with it, so wait for that first. Others may be working in the \
     Task's Scratch and Folders too: change only what your work needs. You can't start agents \
     yourself.";

/// Ensemblr's all-repositories `memories` as the block a Task reads, their
/// texts included, or `None` for none of them.
pub(crate) fn shared_block(memories: &[SharedMemory]) -> Option<String> {
    let notes: Vec<Note<'_>> = memories
        .iter()
        .map(|memory| Note {
            name: &memory.name,
            kind: &memory.kind,
            description: &memory.description,
            text: memory.text.as_deref(),
        })
        .collect();
    block(&[("All repositories in Ensemblr", &notes)])
}

/// What the Task is told about Concierge Skills, and how it makes one:
/// with the terminal client run as `client`, whose `--help` gives the
/// format, or, without one, by drafting it for the user to add (ADR 0090).
fn skills(client: Option<&str>) -> String {
    match client {
        Some(client) => format!(
            "Concierge Skills reach every Task, whichever agent runs it. Save one the user asks \
             for with `{client} skill save`."
        ),
        None => "Concierge Skills reach every Task, whichever agent runs it, and this Task can't \
             change them. For one the user asks for, write a `SKILL.md` in the Scratch that \
             starts with front matter between two `---` lines holding `name:` (lowercase \
             letters, digits and single hyphens) and `description:` (when to use it), then the \
             instructions, and tell the user to open it from the Task's Outputs and choose Add \
             to Skills."
            .to_owned(),
    }
}

/// What a Codex or Pi Task is told about its Project's `memory`, which
/// Claude Code's auto-memory keeps in the same form.
fn memory_paragraph(memory: Memory<'_>) -> String {
    let index = memory.index.unwrap_or("(empty)");
    format!(
        "The Project's Memory, shared by every Task in it whichever agent runs it, is in {}. \
         Read the files there that bear on the work. Save what a later Task should know, such \
         as who the user is and how they like to work, decisions about the Project and where \
         things are, as one Markdown file per memory. Each starts with front matter between \
         two `---` lines holding `name:`, `description:` (one line a later Task decides \
         relevance by) and `type:` (user, feedback, project or reference), and gets one line \
         in `MEMORY.md`: `- [Title](file.md) — one-line hook`. Update or remove a memory that \
         turns out wrong, and don't save what the Project's files or the conversation already \
         show. {BACKGROUND} `MEMORY.md` now:\n{index}",
        memory.directory.display()
    )
}

/// What Concierge is, in the terms the user sees, told to `agent`.
fn concierge(agent: &str) -> String {
    format!(
        "You are working in a Task in Concierge, a desktop app that gives {agent} work outside \
         code repositories. A Project groups Tasks that share Folders, Instructions and Memory. \
         An Automation is a saved Task that its Trigger (a schedule, a change in a watched \
         Folder, a local webhook, the user logging in or the machine waking, or a terminal \
         command) starts as a Run."
    )
}

/// What a Task is told instead of the terminal client when it can't use
/// one: below Full access, or with no client to offer.
const UNREACHABLE: &str = "This Task can't drive Concierge itself. When the user wants an \
     Automation made, or a Task or Project changed, tell them to do it in the Concierge app.";

/// Where Claude saves its files, so they land where the daemon looks for
/// Outputs (ADR 0014), and where it keeps the ones only it needs, so they
/// stay out of them (ADR 0057).
const SCRATCH: &str = "Save the files you make in the Task's Scratch, a private directory, \
     unless the user asks for another place, and tell the user where they are. Keep files only \
     you need, such as snapshots, logs and one-off scripts, in the Scratch's `.work` folder: the \
     user isn't shown it, nor any folder whose name starts with a dot. Point a tool that lets \
     you choose its output folder, as Playwright does, at `.work`.";

/// The paragraph that offers the terminal client, run as `client`.
fn terminal_client(client: &str) -> String {
    format!(
        "`{client}`, Concierge's terminal client, drives the app: Tasks, Projects, Automations \
         and their Runs. `{client} --help`, and `--help` after any command, say how. Make an \
         Automation with `{client} automation create`, not with cron or a systemd timer."
    )
}

/// The terminal client a Task at `level` can use. Below Full access the
/// sandbox hides the daemon's socket and refuses Unix sockets (ADR 0017),
/// so the client couldn't reach the daemon and isn't offered.
fn usable_client(level: AccessLevel, client: Option<&Path>) -> Option<&Path> {
    client.filter(|_| level == AccessLevel::FullAccess)
}

/// The Task's own values, one per line.
fn values(
    task: &Task,
    project: Option<&Project>,
    scratch: &Path,
    surroundings: Surroundings<'_>,
) -> String {
    let level = task.access().level();
    let mode = task.approval_mode();
    let project = project.map_or_else(
        || "none".to_owned(),
        |project| format!("{} (id {})", quoted(project.name().as_str()), project.id()),
    );
    let grants: Vec<&str> = task
        .access()
        .working_on(task.harness())
        .grants()
        .iter()
        .map(grant)
        .collect();
    let grants = if grants.is_empty() {
        "none".to_owned()
    } else {
        grants.join(", ")
    };
    let mut lines = vec![
        "This Task:".to_owned(),
        format!("- Task id: {}", task.id()),
        format!("- Project: {project}"),
        format!(
            "- Access level: {level}. {}",
            reach(level, mode, task.harness())
        ),
        format!("- Approval mode: {mode}. {}", approval(mode)),
        format!("- Grants: {grants}"),
        format!("- Scratch: {}", scratch.display()),
    ];
    if !surroundings.read_only.is_empty() {
        lines.push(read_only(surroundings.read_only));
    }
    if let Some(root) = surroundings.ensemblr_root {
        lines.push(ensemblr_root(root));
    }
    if !surroundings.ensemblr_reached.is_empty() {
        lines.push(ensemblr_reached(surroundings.ensemblr_reached));
    }
    if !surroundings.ensemblr_unreached.is_empty() {
        lines.push(format!(
            "- You can't reach these Linked Ensemblr Projects right now — {}.",
            quoted_names(surroundings.ensemblr_unreached)
        ));
    }
    if let Some(run) = surroundings.run {
        lines.push(format!("- Run: {}", describe_run(run)));
    }
    lines.join("\n")
}

/// The line that names the Folders the Task only reads, `folders`, and
/// says where its files go instead (ADR 0093).
fn read_only(folders: &[PathBuf]) -> String {
    let folders: Vec<String> = folders
        .iter()
        .map(|folder| quoted(&folder.display().to_string()))
        .collect();
    format!(
        "- Read-only Folders: {}. You can read them, but every write to them fails, through \
         your file tools and from a shell, so put new files in the Scratch or in a Folder you \
         can write.",
        folders.join(", ")
    )
}

/// The line that says the Task never changes Ensemblr's Workspaces under
/// `root` itself, and where it reads the linked Projects.
fn ensemblr_root(root: EnsemblrRoot<'_>) -> String {
    let path = quoted(&root.path.display().to_string());
    let read_only = format!(
        "- Ensemblr: the Ensemblr Workspaces under {path} are read-only: you can read their \
         files, but never write them. Concierge changes them only through Ensemblr's agents."
    );
    let reads: Vec<String> = root.reads.iter().filter_map(where_read).collect();
    if reads.is_empty() {
        return read_only;
    }
    format!(
        "{read_only} Read their files with your own tools, and never write them: {}.",
        reads.join("; ")
    )
}

/// The line that offers Ensemblr's tools for the Projects `names` only.
fn ensemblr_reached(names: &[String]) -> String {
    format!(
        "- You can create Workspaces and start or steer agents with Ensemblr's tools in these \
         Projects only — {}.",
        quoted_names(names)
    )
}

/// `names`, each quoted, in one list.
fn quoted_names(names: &[String]) -> String {
    let names: Vec<String> = names.iter().map(|name| quoted(name)).collect();
    names.join(", ")
}

/// Where the Task reads the linked `project`, or `None` where nowhere.
fn where_read(project: &ensemblr_bridge::ops::EnsemblrProject) -> Option<String> {
    let name = quoted(&project.name);
    let shown = |path: &PathBuf| quoted(&path.display().to_string());
    match (&project.checkout, &project.workspaces) {
        (Some(checkout), Some(workspaces)) => Some(format!(
            "{name} is cloned at {} and its Workspaces are in {}",
            shown(checkout),
            shown(workspaces)
        )),
        (Some(checkout), None) => Some(format!("{name} is cloned at {}", shown(checkout))),
        (None, Some(workspaces)) => {
            Some(format!("{name}'s Workspaces are in {}", shown(workspaces)))
        }
        (None, None) => None,
    }
}

/// What `level` lets a Task on `harness` in `mode` reach, as the sentences of
/// its Access level line. At Sandboxed only Codex, Pi and Muse Code keep a
/// shell tool, whose every command the user is asked about unless `mode` is
/// Never ask, which refuses it (ADR 0087, ADR 0324): told that running
/// commands isn't part of the level, some models skip the commands they were
/// asked to run. Only a provider that searches on its own servers gives a
/// search there.
fn reach(level: AccessLevel, mode: ApprovalMode, harness: Harness) -> String {
    match level {
        AccessLevel::Sandboxed => {
            let asks = matches!(harness, Harness::Codex | Harness::Pi | Harness::Muse)
                && matches!(mode, ApprovalMode::Ask | ApprovalMode::Auto);
            let commands = if asks {
                "It has a contained shell, where Concierge asks the user about each command when \
                 you call it."
            } else {
                "Running commands isn't part of this level."
            };
            format!(
                "The Task reaches files only in the Scratch and, in a Project, that Project's own \
                 directory and Memory. {commands} Web search works only where the model's provider \
                 runs it. Opening a page from this computer fails because of the sandbox. That \
                 doesn't mean the site is down."
            )
        }
        AccessLevel::FolderAccess => {
            "A contained shell, the Task's Folders, and the network through an allowlist."
                .to_owned()
        }
        AccessLevel::HomeAccess => {
            "The home directory except secrets, a contained shell, and open network.".to_owned()
        }
        AccessLevel::FullAccess => "It acts as the user, with no containment.".to_owned(),
    }
}

/// What `mode` asks the user about.
const fn approval(mode: ApprovalMode) -> &'static str {
    match mode {
        ApprovalMode::Ask => "The user approves each write, shell command and outbound action.",
        ApprovalMode::Auto => {
            "Anything inside the Access level goes ahead without asking, except permanent \
             deletes."
        }
        ApprovalMode::NeverAsk => {
            "Nothing stops to ask the user: anything inside the Access level goes ahead, \
             permanent deletes included, and anything outside it is refused."
        }
    }
}

/// `grant` and what it lets Claude use.
const fn grant(grant: Grant) -> &'static str {
    match grant {
        Grant::BrowserControl => "Browser control (the user's real, logged-in browser)",
        Grant::ComputerUse => {
            "Computer use (the screen, mouse and keyboard, with the user's consent each time)"
        }
    }
}

/// Which Automation started the Run, and why.
fn describe_run(origin: &RunOrigin) -> String {
    let automation = origin.automation.as_ref().map_or_else(
        || {
            format!(
                "an Automation deleted since (id {})",
                origin.run.automation()
            )
        },
        |automation| {
            format!(
                "the Automation {} (id {})",
                quoted(automation.name().as_str()),
                automation.id()
            )
        },
    );
    let trigger = origin.automation.as_ref().map(Automation::trigger);
    format!(
        "of {automation}, {}.",
        started_by(origin.run.cause(), trigger)
    )
}

/// Why a Run started: `cause`, with the details of `trigger`, the
/// Automation's Trigger now, when it is still of that kind. A webhook's
/// secret stays out.
fn started_by(cause: RunCause, trigger: Option<&Trigger>) -> String {
    let RunCause::Trigger(kind) = cause else {
        return "started by hand (\"Run now\")".to_owned();
    };
    match (kind, trigger) {
        (TriggerKind::Schedule, Some(Trigger::Schedule(schedule))) => {
            format!("started by its schedule, `{}`", schedule.cron())
        }
        (TriggerKind::Schedule, _) => "started by its schedule".to_owned(),
        (TriggerKind::WatchedFolder, Some(Trigger::WatchedFolder(folder))) => format!(
            "started by a change in its watched Folder, {}",
            quoted(&folder.path().display().to_string())
        ),
        (TriggerKind::WatchedFolder, _) => "started by a change in its watched Folder".to_owned(),
        (TriggerKind::LocalWebhook, _) => "started by a call to its local webhook".to_owned(),
        (TriggerKind::LoginOrWake, _) => {
            "started when the user logged in or the machine woke".to_owned()
        }
        (TriggerKind::TerminalCommand, _) => "started by a command from the terminal".to_owned(),
    }
}

/// `text`, which the user wrote, in double quotes with its line breaks and
/// other control characters escaped, so it can't pass for a line of the
/// prompt.
fn quoted(text: &str) -> String {
    format!("{text:?}")
}

/// `path` as one word for a POSIX shell: as it is when every character is
/// safe there, in single quotes otherwise.
fn shell_word(path: &Path) -> String {
    let text = path.display().to_string();
    let safe = |c: char| c.is_ascii_alphanumeric() || "/._-+:@%,=".contains(c);
    if !text.is_empty() && text.chars().all(safe) {
        return text;
    }
    format!("'{}'", text.replace('\'', r"'\''"))
}

#[cfg(test)]
mod tests;
