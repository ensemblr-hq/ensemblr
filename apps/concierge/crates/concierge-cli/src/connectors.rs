//! `concierge connectors`: every MCP server Claude Code would load, and
//! which Tasks may use each, whatever the Access level (ADR 0056).

use std::fmt::Write as _;

use clap::{Args, Subcommand};
use concierge_client::{
    Client, ConnectorChangeSpec, ConnectorInfo, ConnectorScope, ConnectorStatus, ConnectorsReport,
};
use concierge_core::{ConnectorName, ConnectorOrigin, ConnectorSetting, Harness};
use ensemblr_base::same_name;

use crate::automation::AutomationRef;
use crate::project::ProjectRef;
use crate::task_ref::TaskRef;
use crate::{CliError, out, render};

/// What a Connector that runs on this computer can do, said wherever one
/// isn't Off.
const RUNS_HERE_WARNING: &str = "Runs on this computer with your permissions. Tasks at any Access \
    level can use it to reach your files.";

/// What to say when Claude Code has loaded no MCP server yet.
const NONE_YET: &str = "No Connectors yet. Concierge lists the MCP servers Claude Code loads once \
    a Task has started, and the apps of your Codex account once Codex reports them.\n";

/// What `concierge connectors` shows, and the command that changes it.
#[derive(Debug, Args)]
pub(crate) struct ConnectorsArgs {
    #[command(flatten)]
    scope: ScopeArgs,
    /// Also list each Connector's tools.
    #[arg(long, short = 'v')]
    tools: bool,
    #[command(subcommand)]
    command: Option<ConnectorsCommand>,
}

/// What to do with the Connectors. Without a command, list them.
#[derive(Debug, Subcommand)]
enum ConnectorsCommand {
    /// Choose what Tasks may do with a Connector: `allowed`, `ask` (ask
    /// first, every call, even in Auto), `off`, or `default` to follow the
    /// layer below (for the defaults that is Allowed). Use `--others` in
    /// place of NAME to set it for every Connector the scope doesn't name.
    /// For a Task, a change that only opens Connectors up waits for the
    /// turn to end, and any other change stops its agent at once. The next
    /// message starts the agent again with the change.
    Set(SetArgs),
}

/// What `connectors set` takes.
#[derive(Debug, Args)]
struct SetArgs {
    #[command(flatten)]
    scope: ScopeArgs,
    /// Change every Connector the scope doesn't name, instead of one.
    #[arg(long)]
    others: bool,
    /// Take a NAME this computer hasn't seen, for a Connector of another
    /// Machine. Without it, such a name is refused as a typo.
    #[arg(long, conflicts_with = "others")]
    unseen: bool,
    /// `NAME SETTING`, or just `SETTING` with `--others`. NAME is the whole
    /// name (`plugin:hm:mailspring`) or its title when only one Connector
    /// has it (`mailspring`, any case). SETTING is `allowed`, `ask`, `off`
    /// or `default`.
    #[arg(num_args = 1..=2, required = true, value_names = ["NAME", "SETTING"])]
    words: Vec<String>,
}

/// Whose say about Connectors a command reads or changes. Without any
/// flag, the defaults for every Task.
#[derive(Debug, Default, Args)]
#[command(next_help_heading = "Scope (name one)")]
#[group(multiple = false)]
pub(crate) struct ScopeArgs {
    /// What this Project says: its name, its id, or the start of its id.
    #[arg(long, value_name = "PROJECT")]
    project: Option<ProjectRef>,
    /// What this Automation says: its slug, its name, its id, or the start
    /// of its id.
    #[arg(long, value_name = "AUTOMATION")]
    automation: Option<AutomationRef>,
    /// What this Task says: its id, or the start of it.
    #[arg(long, value_name = "TASK")]
    task: Option<TaskRef>,
}

impl ScopeArgs {
    /// The one scope flag given before or after the subcommand, so
    /// `connectors --task T set …` and `connectors set … --task T` agree.
    ///
    /// `other` holds the flags at the other place. Returns whichever of the
    /// two names a scope, or neither.
    ///
    /// # Errors
    ///
    /// Both name one, which would drop the second.
    fn merge(self, other: Self) -> Result<Self, CliError> {
        match (self.is_named(), other.is_named()) {
            (true, true) => Err(CliError::Usage(
                "name only one of --project, --automation and --task".to_owned(),
            )),
            (false, _) => Ok(other),
            (true, false) => Ok(self),
        }
    }

    /// Whether a scope flag was given.
    fn is_named(&self) -> bool {
        self.project.is_some() || self.automation.is_some() || self.task.is_some()
    }

    /// The scope these name, looking each one up.
    ///
    /// `client` asks the daemon. Returns the scope, the defaults when no
    /// flag names one.
    ///
    /// # Errors
    ///
    /// Nothing matches what was typed, or the daemon refuses.
    async fn resolve(&self, client: &Client) -> Result<ConnectorScope, CliError> {
        if let Some(project) = &self.project {
            Ok(ConnectorScope::Project {
                project: project.resolve(client).await?,
            })
        } else if let Some(automation) = &self.automation {
            Ok(ConnectorScope::Automation {
                automation: automation.resolve(client).await?,
            })
        } else if let Some(task) = &self.task {
            Ok(ConnectorScope::Task {
                task: task.resolve(client).await?,
            })
        } else {
            Ok(ConnectorScope::Defaults)
        }
    }
}

/// What `connectors set` changes.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Target {
    /// One Connector, by the name Claude Code has for it.
    Named(String),
    /// Every Connector the scope doesn't name.
    Others,
}

/// A name the user typed, as the Connector it stands for.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Picked {
    name: String,
    /// Whether this computer has seen a Connector by that name.
    known: bool,
}

/// Lists the Connectors, or changes one and shows what it now is. `args` picks
/// the scope and the operation, which `client` asks the daemon to carry out.
///
/// # Errors
///
/// The scope or a name can't be resolved, a setting isn't one, or the daemon
/// can't be asked or refuses.
pub(crate) async fn connectors(client: &Client, args: ConnectorsArgs) -> Result<(), CliError> {
    match args.command {
        None => {
            let scope = args.scope.resolve(client).await?;
            let report = client.connectors(scope).await?;
            out(&listing(&report, scope, args.tools));
            Ok(())
        }
        Some(ConnectorsCommand::Set(set)) => {
            let scope = args.scope.merge(set.scope)?.resolve(client).await?;
            let (target, setting) = parse_words(&set.words, set.others)?;
            set_one(client, scope, target, setting, set.unseen).await
        }
    }
}

/// Changes one entry of what `scope` says, and shows what it says now.
async fn set_one(
    client: &Client,
    scope: ConnectorScope,
    target: Target,
    setting: Option<ConnectorSetting>,
    unseen: bool,
) -> Result<(), CliError> {
    let (connector, shown) = match &target {
        Target::Named(typed) => {
            let catalog = client.connectors(ConnectorScope::Defaults).await?;
            let picked = pick_name(&catalog, typed, unseen)?;
            if !picked.known {
                eprintln!(
                    "{}: this computer hasn't seen a Connector by that name. It applies if one \
                     with exactly that name turns up, as on another Machine.",
                    render::visible(&picked.name)
                );
            }
            (Some(picked.name.clone()), Target::Named(picked.name))
        }
        Target::Others => (None, Target::Others),
    };
    client
        .set_connectors(
            scope,
            false,
            vec![ConnectorChangeSpec { connector, setting }],
        )
        .await?;
    let report = client.connectors(scope).await?;
    out(&entry(&report, scope, &shown));
    let agent = agent_of(client, scope).await?;
    eprintln!("{}", when_it_applies(scope, agent));
    Ok(())
}

/// Who runs the Task `scope` names, archived or not; "Claude" when the
/// scope isn't a Task, or names one the daemon no longer lists.
async fn agent_of(client: &Client, scope: ConnectorScope) -> Result<&'static str, CliError> {
    let ConnectorScope::Task { task } = scope else {
        return Ok(Harness::ClaudeCode.agent());
    };
    let tasks = client.list_tasks(true).await?;
    Ok(tasks
        .iter()
        .find(|info| info.id == task)
        .map_or(Harness::ClaudeCode, |info| info.harness)
        .agent())
}

/// When a change to what `scope` says reaches a Task, whose agent is
/// `agent`.
fn when_it_applies(scope: ConnectorScope, agent: &str) -> String {
    match scope {
        ConnectorScope::Task { .. } => format!(
            "Opening Connectors up waits for the turn to end; any other change stops {agent} in \
             this Task at once. Your next message starts it again."
        ),
        _ => "A Task's agent takes it the next time it starts.".to_owned(),
    }
}

/// The target and the setting `connectors set`'s words name. A setting of
/// `None` is `default`: follow the layer below.
fn parse_words(
    words: &[String],
    others: bool,
) -> Result<(Target, Option<ConnectorSetting>), CliError> {
    match (words, others) {
        ([setting], true) => Ok((Target::Others, parse_setting(setting)?)),
        (_, true) => Err(CliError::Usage(
            "--others takes no NAME: concierge connectors set --others <allowed|ask|off|default>"
                .to_owned(),
        )),
        ([name, setting], false) => Ok((Target::Named(name.clone()), parse_setting(setting)?)),
        _ => Err(CliError::Usage(
            "name the Connector and what to do with it: concierge connectors set <NAME> \
             <allowed|ask|off|default>"
                .to_owned(),
        )),
    }
}

/// A setting as typed, or `None` for `default`.
fn parse_setting(word: &str) -> Result<Option<ConnectorSetting>, CliError> {
    let lower = word.trim().to_lowercase();
    if lower == "default" {
        return Ok(None);
    }
    let lower = if lower == "ask-first" { "ask" } else { &lower };
    ConnectorSetting::from_word(lower).map(Some).ok_or_else(|| {
        CliError::Usage(format!(
            "\"{}\" isn't a setting; use allowed, ask, off or default",
            render::visible(word)
        ))
    })
}

/// How many of the closest titles a refused name suggests.
const SUGGESTIONS: usize = 3;

/// The Connector `typed` names among `catalog`: its whole name, then its
/// whole name in any case, then its title in any case. A name nothing
/// matches is refused as a typo, with the closest titles, unless `unseen`
/// takes it for a Connector of another Machine that could have it.
///
/// Returns the name and whether this computer has seen it.
///
/// # Errors
///
/// Nothing matches and `unseen` doesn't take it, or several match.
fn pick_name(catalog: &ConnectorsReport, typed: &str, unseen: bool) -> Result<Picked, CliError> {
    let typed = typed.trim();
    let tests: [&dyn Fn(&str) -> bool; 3] = [
        &|name| name == typed,
        &|name| same_name(name, typed),
        &|name| same_name(ConnectorName::title_of(name), typed),
    ];
    for test in tests {
        let matching: Vec<&str> = catalog
            .connectors
            .iter()
            .map(|info| info.name.as_str())
            .filter(|name| test(name))
            .collect();
        match matching.as_slice() {
            [] => {}
            [name] => {
                return Ok(Picked {
                    name: (*name).to_owned(),
                    known: true,
                });
            }
            several => {
                return Err(CliError::Usage(format!(
                    "{} Connectors match {}: {}; type the whole name",
                    several.len(),
                    render::visible(typed),
                    several
                        .iter()
                        .map(|name| render::visible(name))
                        .collect::<Vec<_>>()
                        .join(", ")
                )));
            }
        }
    }
    let name = ConnectorName::new(typed).map_err(|error| CliError::Usage(error.to_string()))?;
    if !unseen {
        return Err(CliError::Usage(unknown_name(catalog, typed)));
    }
    Ok(Picked {
        name: name.as_str().to_owned(),
        known: false,
    })
}

/// Why `typed`, which no Connector in `catalog` has, is refused: the
/// closest titles, and how to name a Connector of another Machine.
fn unknown_name(catalog: &ConnectorsReport, typed: &str) -> String {
    let closest = closest(catalog, typed);
    let mut text = format!(
        "this computer has no Connector called {}",
        render::visible(typed)
    );
    if closest.is_empty() {
        text.push('.');
    } else {
        // Writing to a String can't fail.
        let _infallible = write!(text, "; did you mean {}?", closest.join(", "));
    }
    text.push_str(
        " See `concierge connectors` for the names, or add --unseen to name a Connector of another \
         Machine.",
    );
    text
}

/// The Connectors in `catalog` whose title or name is closest to `typed`,
/// closest first, as "title (name)".
fn closest(catalog: &ConnectorsReport, typed: &str) -> Vec<String> {
    let typed = typed.to_lowercase();
    let near = (typed.chars().count() / 3).max(2);
    let mut scored: Vec<(usize, &str)> = catalog
        .connectors
        .iter()
        .filter_map(|info| {
            let title = ConnectorName::title_of(&info.name).to_lowercase();
            let name = info.name.to_lowercase();
            let distance = distance(&typed, &title).min(distance(&typed, &name));
            let contains = title.contains(&typed) || (!title.is_empty() && typed.contains(&title));
            (distance <= near || contains).then_some((distance, info.name.as_str()))
        })
        .collect();
    scored.sort_unstable();
    scored
        .into_iter()
        .take(SUGGESTIONS)
        .map(|(_, name)| {
            let title = ConnectorName::title_of(name);
            if title == name {
                render::visible(name)
            } else {
                format!("{} ({})", render::visible(title), render::visible(name))
            }
        })
        .collect()
}

/// How many characters must be added, removed or replaced to turn `a`
/// into `b`.
fn distance(a: &str, b: &str) -> usize {
    let b: Vec<char> = b.chars().collect();
    let mut previous: Vec<usize> = (0..=b.len()).collect();
    for (i, left) in a.chars().enumerate() {
        let mut current = Vec::with_capacity(b.len() + 1);
        current.push(i + 1);
        for (right, pair) in b.iter().zip(previous.windows(2)) {
            let &[diagonal, above] = pair else {
                continue;
            };
            let added = current.last().map_or(above, |before| before + 1);
            current.push(
                (diagonal + usize::from(left != *right))
                    .min(above + 1)
                    .min(added),
            );
        }
        previous = current;
    }
    previous.last().copied().unwrap_or_default()
}

/// The names `--connector` takes, each as the Connector it stands for,
/// each once. A name this computer hasn't seen is refused unless `unseen`.
pub(crate) async fn resolve_names(
    client: &Client,
    typed: &[String],
    unseen: bool,
) -> Result<Vec<String>, CliError> {
    let catalog = client.connectors(ConnectorScope::Defaults).await?;
    let mut names: Vec<String> = Vec::new();
    for text in typed {
        let picked = pick_name(&catalog, text, unseen)?;
        if !picked.known {
            eprintln!(
                "{}: this computer hasn't seen a Connector by that name.",
                render::visible(&picked.name)
            );
        }
        if !names.contains(&picked.name) {
            names.push(picked.name);
        }
    }
    Ok(names)
}

/// The changes that leave an Automation only `names`: each Allowed, every
/// other Connector Off.
pub(crate) fn limit_to(names: &[String]) -> Vec<ConnectorChangeSpec> {
    names
        .iter()
        .map(|name| ConnectorChangeSpec {
            connector: Some(name.clone()),
            setting: Some(ConnectorSetting::Allowed),
        })
        .chain([ConnectorChangeSpec {
            connector: None,
            setting: Some(ConnectorSetting::Off),
        }])
        .collect()
}

/// What a scope is called in a sentence: `None` for the defaults.
const fn scope_noun(scope: ConnectorScope) -> Option<&'static str> {
    match scope {
        ConnectorScope::Defaults => None,
        ConnectorScope::Project { .. } => Some("Project"),
        ConnectorScope::Automation { .. } => Some("Automation"),
        ConnectorScope::Task { .. } => Some("Task"),
    }
}

/// Who gets the effective setting, in the line that shows it.
const fn gets_label(scope: ConnectorScope) -> &'static str {
    match scope {
        ConnectorScope::Defaults => "Setting",
        ConnectorScope::Project { .. } => "Its Tasks get",
        ConnectorScope::Automation { .. } => "Its Runs get",
        ConnectorScope::Task { .. } => "This Task gets",
    }
}

/// What a scope says about one Connector.
enum Says {
    /// It names the Connector.
    Named(ConnectorSetting),
    /// It names others, but not this one.
    Others(ConnectorSetting),
    /// It says nothing about it.
    Nothing,
}

fn says(report: &ConnectorsReport, name: &str) -> Says {
    if let Some(named) = report.named.iter().find(|named| named.name == name) {
        Says::Named(named.setting)
    } else if let Some(setting) = report.others {
        Says::Others(setting)
    } else {
        Says::Nothing
    }
}

/// Every Connector, then what the scope says about names this computer
/// hasn't seen and about every other Connector.
fn listing(report: &ConnectorsReport, scope: ConnectorScope, tools: bool) -> String {
    let mut text = String::new();
    if report.connectors.is_empty() {
        text.push_str(NONE_YET);
    }
    for info in &report.connectors {
        block(&mut text, info, report, scope, tools);
        text.push('\n');
    }
    let unseen: Vec<_> = report
        .named
        .iter()
        .filter(|named| !report.connectors.iter().any(|info| info.name == named.name))
        .collect();
    if let Some(noun) = scope_noun(scope) {
        if !unseen.is_empty() {
            // Writing to a String can't fail.
            let _infallible = writeln!(
                text,
                "The {noun} also names Connectors this computer hasn't seen:"
            );
            for named in unseen {
                let _infallible = writeln!(
                    text,
                    "  {}: {}",
                    render::visible(&named.name),
                    named.setting
                );
            }
            text.push('\n');
        }
        let _infallible = writeln!(
            text,
            "The {noun} says about Connectors it doesn't name: {}",
            report.others.map_or_else(
                || "nothing, so each gets what it would without a choice here".to_owned(),
                |s| { s.to_string() }
            )
        );
    } else if let Some(setting) = report.others {
        let _infallible = writeln!(text, "Connectors not named here: {setting}");
    }
    text.push_str(
        "Change one with `concierge connectors set <NAME> <allowed|ask|off|default>`, and add \
         --project, --automation or --task to change it for one of those.\n",
    );
    text
}

/// Appends one Connector's lines to `text`: title, what it is and whether it
/// works, and the settings. `info` is the Connector, `report` what each layer
/// says, `scope` the layer asked about, and `tools` adds a line per tool.
///
/// Below the defaults it also says what the layers below give: the defaults,
/// or for a Task its Automation's or its Project's say over them. Writing to a
/// `String` can't fail, so each write's result is dropped.
fn block(
    text: &mut String,
    info: &ConnectorInfo,
    report: &ConnectorsReport,
    scope: ConnectorScope,
    tools: bool,
) {
    let title = ConnectorName::title_of(&info.name);
    if title == info.name {
        let _infallible = writeln!(text, "{}", render::visible(title));
    } else {
        let _infallible = writeln!(
            text,
            "{}  ({})",
            render::visible(title),
            render::visible(&info.name)
        );
    }
    let _infallible = writeln!(
        text,
        "  {}, {}, {}",
        info.kind,
        status_words(info),
        tool_count(info.tools.len())
    );
    if let Some(noun) = scope_noun(scope) {
        let _infallible = writeln!(text, "  Without a choice here: {}", info.inherited);
        let said = match says(report, &info.name) {
            Says::Named(setting) => setting.to_string(),
            Says::Others(setting) => {
                format!("{setting}, as for every Connector it doesn't name")
            }
            Says::Nothing => "nothing".to_owned(),
        };
        let _infallible = writeln!(text, "  {noun} says: {said}");
    }
    let _infallible = writeln!(text, "  {}: {}", gets_label(scope), info.effective);
    if info.kind.runs_here() && info.effective != ConnectorSetting::Off {
        let _infallible = writeln!(text, "  {RUNS_HERE_WARNING}");
    }
    if tools {
        for tool in &info.tools {
            let mut line = format!("    {}", render::visible(&tool.name));
            if tool.read_only {
                line.push_str(" [reads only]");
            }
            if tool.destructive {
                line.push_str(" [may destroy something]");
            }
            if let Some(description) = tool
                .description
                .as_deref()
                .and_then(|description| description.lines().find(|line| !line.trim().is_empty()))
            {
                let _infallible = write!(line, "  {}", render::visible(description.trim()));
            }
            let _infallible = writeln!(text, "{line}");
        }
    }
}

/// Whether a Connector works, in plain words.
fn status_words(info: &ConnectorInfo) -> String {
    match (info.status, info.error.as_deref()) {
        (ConnectorStatus::Connected, _) => "connected".to_owned(),
        (ConnectorStatus::NeedsSignIn, _) => "needs sign-in".to_owned(),
        (ConnectorStatus::Failed, Some(error)) if !error.trim().is_empty() => {
            format!("failed: {}", render::visible(error.trim()))
        }
        (ConnectorStatus::Failed, _) => "failed".to_owned(),
        (ConnectorStatus::Starting, _) => "still starting".to_owned(),
        (ConnectorStatus::Disabled, _) => {
            let codex = ConnectorName::new(&info.name)
                .is_ok_and(|name| name.origin() == ConnectorOrigin::Codex);
            format!(
                "turned off in {}",
                if codex { "Codex" } else { "Claude Code" }
            )
        }
    }
}

fn tool_count(count: usize) -> String {
    match count {
        0 => "no tools".to_owned(),
        1 => "1 tool".to_owned(),
        count => format!("{count} tools"),
    }
}

/// What `connectors set` changed, as it stands now.
fn entry(report: &ConnectorsReport, scope: ConnectorScope, target: &Target) -> String {
    let mut text = String::new();
    match target {
        Target::Named(name) => {
            if let Some(info) = report.connectors.iter().find(|info| &info.name == name) {
                block(&mut text, info, report, scope, false);
            } else {
                // Writing to a String can't fail.
                let _infallible = match says(report, name) {
                    Says::Named(setting) => writeln!(text, "{}: {setting}", render::visible(name)),
                    _ => writeln!(text, "{}: follows the default", render::visible(name)),
                };
            }
        }
        Target::Others => {
            let _infallible = writeln!(
                text,
                "Connectors not named: {}",
                report
                    .others
                    .map_or_else(|| "follow the default".to_owned(), |s| s.to_string())
            );
        }
    }
    text
}

#[cfg(test)]
mod tests;
