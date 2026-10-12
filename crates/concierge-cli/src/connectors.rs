//! `concierge connectors`: every MCP server Claude Code would load, and
//! which Tasks may use each, whatever the Access level (ADR 0056).

use std::fmt::Write as _;

use clap::{Args, Subcommand};
use concierge_client::{
    Client, ConnectorChangeSpec, ConnectorInfo, ConnectorScope, ConnectorStatus, ConnectorsReport,
};
use concierge_core::{ConnectorName, ConnectorSetting};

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
    a Task has started.\n";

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
    /// A Task's `claude` starts again with the change at its next message.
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
    /// These flags, or `other`'s where these name nothing, so
    /// `connectors --task T set …` and `connectors set … --task T` agree.
    fn or(self, other: Self) -> Self {
        Self {
            project: self.project.or(other.project),
            automation: self.automation.or(other.automation),
            task: self.task.or(other.task),
        }
    }

    /// The scope these name, looking each one up.
    async fn resolve(&self, client: &Client) -> Result<ConnectorScope, CliError> {
        let named = [
            self.project.is_some(),
            self.automation.is_some(),
            self.task.is_some(),
        ]
        .into_iter()
        .filter(|named| *named)
        .count();
        if named > 1 {
            return Err(CliError::Usage(
                "name only one of --project, --automation and --task".to_owned(),
            ));
        }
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

/// Lists the Connectors, or changes one and shows what it now is.
pub(crate) async fn connectors(client: &Client, args: ConnectorsArgs) -> Result<(), CliError> {
    match args.command {
        None => {
            let scope = args.scope.resolve(client).await?;
            let report = client.connectors(scope).await?;
            out(&listing(&report, scope, args.tools));
            Ok(())
        }
        Some(ConnectorsCommand::Set(set)) => {
            let scope = args.scope.or(set.scope).resolve(client).await?;
            let (target, setting) = parse_words(&set.words, set.others)?;
            set_one(client, scope, target, setting).await
        }
    }
}

/// Changes one entry of what `scope` says, and shows what it says now.
async fn set_one(
    client: &Client,
    scope: ConnectorScope,
    target: Target,
    setting: Option<ConnectorSetting>,
) -> Result<(), CliError> {
    let (connector, shown) = match &target {
        Target::Named(typed) => {
            let picked = pick_name(&client.connectors(ConnectorScope::Defaults).await?, typed)?;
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
    eprintln!("{}", when_it_applies(scope));
    Ok(())
}

/// When a change to what `scope` says reaches a Task.
const fn when_it_applies(scope: ConnectorScope) -> &'static str {
    match scope {
        ConnectorScope::Task { .. } => {
            "The Task's claude starts again with it at its next message."
        }
        _ => "A Task's claude takes it the next time it starts.",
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

/// The Connector `typed` names among `catalog`: its whole name, then its
/// whole name in any case, then its title in any case. A name nothing
/// matches is still taken when a Connector could have it, since an
/// Automation may be limited to a Connector of another Machine.
fn pick_name(catalog: &ConnectorsReport, typed: &str) -> Result<Picked, CliError> {
    let typed = typed.trim();
    let tests: [&dyn Fn(&str) -> bool; 3] = [
        &|name| name == typed,
        &|name| name.eq_ignore_ascii_case(typed),
        &|name| title_of(name).eq_ignore_ascii_case(typed),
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
    ConnectorName::new(typed)
        .map(|name| Picked {
            name: name.as_str().to_owned(),
            known: false,
        })
        .map_err(|error| CliError::Usage(error.to_string()))
}

/// The names `--connector` takes, each as the Connector it stands for,
/// each once.
pub(crate) async fn resolve_names(
    client: &Client,
    typed: &[String],
) -> Result<Vec<String>, CliError> {
    let catalog = client.connectors(ConnectorScope::Defaults).await?;
    let mut names: Vec<String> = Vec::new();
    for text in typed {
        let picked = pick_name(&catalog, text)?;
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
fn limit_to(names: &[String]) -> Vec<ConnectorChangeSpec> {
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

/// Limits an Automation's Runs to `names`, forgetting what it said before.
pub(crate) async fn limit_automation(
    client: &Client,
    automation: concierge_core::AutomationId,
    names: &[String],
) -> Result<(), CliError> {
    client
        .set_connectors(
            ConnectorScope::Automation { automation },
            true,
            limit_to(names),
        )
        .await?;
    eprintln!("Its Runs can use only: {}.", names.join(", "));
    Ok(())
}

/// Lets an Automation's Runs use every Connector again, forgetting what it
/// said before.
pub(crate) async fn unlimit_automation(
    client: &Client,
    automation: concierge_core::AutomationId,
) -> Result<(), CliError> {
    client
        .set_connectors(ConnectorScope::Automation { automation }, true, Vec::new())
        .await?;
    eprintln!("Its Runs follow the defaults for Connectors.");
    Ok(())
}

/// The title of a Connector by name, or the name when it isn't valid.
fn title_of(name: &str) -> &str {
    // `ConnectorName::title` borrows from the name it holds, so work on the
    // text itself.
    ConnectorName::new(name).map_or(name, |valid| {
        let start = name.len().saturating_sub(valid.title().len());
        name.get(start..).unwrap_or(name)
    })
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
                || "nothing, so they follow the default".to_owned(),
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

/// One Connector's lines: title, what it is and whether it works, and the
/// settings.
fn block(
    text: &mut String,
    info: &ConnectorInfo,
    report: &ConnectorsReport,
    scope: ConnectorScope,
    tools: bool,
) {
    // Writing to a String can't fail.
    let title = title_of(&info.name);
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
        let _infallible = writeln!(text, "  Default: {}", info.default);
        let said = match says(report, &info.name) {
            Says::Named(setting) => setting.to_string(),
            Says::Others(setting) => {
                format!("{setting}, as for every Connector it doesn't name")
            }
            Says::Nothing => "nothing, so it follows the default".to_owned(),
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
        (ConnectorStatus::Disabled, _) => "turned off in Claude Code".to_owned(),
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
mod tests {
    use clap::Parser;
    use concierge_client::{
        ConnectorInfo, ConnectorScope, ConnectorStatus, ConnectorTool, ConnectorsReport,
        NamedConnectorSetting,
    };
    use concierge_core::{ConnectorKind, ConnectorSetting, TaskId};

    use super::{
        ConnectorsArgs, ConnectorsCommand, Target, entry, limit_to, listing, parse_words, pick_name,
    };

    #[derive(Debug, Parser)]
    struct Wrapper {
        #[command(flatten)]
        connectors: ConnectorsArgs,
    }

    fn parse(arguments: &[&str]) -> Result<Wrapper, clap::Error> {
        Wrapper::try_parse_from(std::iter::once("connectors").chain(arguments.iter().copied()))
    }

    fn info(name: &str, kind: ConnectorKind) -> ConnectorInfo {
        ConnectorInfo {
            name: name.to_owned(),
            kind,
            status: ConnectorStatus::Connected,
            error: None,
            location: None,
            tools: vec![
                ConnectorTool {
                    name: "list_threads".to_owned(),
                    description: Some("List threads\nmore".to_owned()),
                    read_only: true,
                    destructive: false,
                },
                ConnectorTool {
                    name: "trash".to_owned(),
                    description: None,
                    read_only: false,
                    destructive: true,
                },
            ],
            default: ConnectorSetting::Allowed,
            inherited: ConnectorSetting::Allowed,
            effective: ConnectorSetting::Allowed,
            seen: 1,
        }
    }

    fn catalog() -> ConnectorsReport {
        ConnectorsReport {
            connectors: vec![
                info("plugin:hm:mailspring", ConnectorKind::ProgramOnThisComputer),
                info("claude.ai Slack", ConnectorKind::OnlineService),
                info("plugin:other:Slack", ConnectorKind::OnlineService),
            ],
            named: Vec::new(),
            others: None,
        }
    }

    fn picked(typed: &str) -> Result<(String, bool), String> {
        pick_name(&catalog(), typed)
            .map(|picked| (picked.name, picked.known))
            .map_err(|error| error.to_string())
    }

    #[test]
    fn a_scope_flag_before_or_after_set_names_the_same_scope() {
        let before = parse(&["--task", "ab12", "set", "mailspring", "off"]).unwrap();
        let after = parse(&["set", "mailspring", "off", "--task", "ab12"]).unwrap();

        let Some(ConnectorsCommand::Set(after_set)) = after.connectors.command else {
            panic!("not a set");
        };
        assert!(after_set.scope.task.is_some());
        assert!(before.connectors.scope.task.is_some());
    }

    #[test]
    fn two_scopes_conflict() {
        assert!(parse(&["--task", "ab12", "--project", "Home"]).is_err());
        assert!(
            parse(&[
                "set",
                "x",
                "off",
                "--task",
                "ab12",
                "--automation",
                "digest"
            ])
            .is_err()
        );
    }

    #[test]
    fn tools_can_be_asked_for_with_a_long_or_short_flag() {
        assert!(parse(&["--tools"]).unwrap().connectors.tools);
        assert!(parse(&["-v"]).unwrap().connectors.tools);
        assert!(!parse(&[]).unwrap().connectors.tools);
    }

    #[test]
    fn set_needs_something_to_set() {
        assert!(parse(&["set"]).is_err());
        assert!(parse(&["set", "--others", "off"]).is_ok());
    }

    #[test]
    fn set_words_are_a_name_and_a_setting_or_just_a_setting_for_others() {
        let words = |text: &[&str]| text.iter().map(ToString::to_string).collect::<Vec<_>>();

        assert_eq!(
            parse_words(&words(&["mailspring", "ask"]), false).unwrap(),
            (
                Target::Named("mailspring".to_owned()),
                Some(ConnectorSetting::AskFirst)
            )
        );
        assert_eq!(
            parse_words(&words(&["Off"]), true).unwrap(),
            (Target::Others, Some(ConnectorSetting::Off))
        );
        assert_eq!(
            parse_words(&words(&["default"]), true).unwrap(),
            (Target::Others, None)
        );
        assert_eq!(
            parse_words(&words(&["x", "ask-first"]), false).unwrap().1,
            Some(ConnectorSetting::AskFirst)
        );
        assert!(parse_words(&words(&["mailspring"]), false).is_err());
        assert!(parse_words(&words(&["mailspring", "off"]), true).is_err());
        assert!(parse_words(&words(&["mailspring", "sometimes"]), false).is_err());
    }

    #[test]
    fn a_whole_name_picks_that_connector_even_when_its_title_is_shared() {
        assert_eq!(
            picked("claude.ai Slack"),
            Ok(("claude.ai Slack".to_owned(), true))
        );
    }

    #[test]
    fn a_title_picks_the_connector_in_any_case() {
        assert_eq!(
            picked("Mailspring"),
            Ok(("plugin:hm:mailspring".to_owned(), true))
        );
        assert_eq!(
            picked("CLAUDE.AI SLACK"),
            Ok(("claude.ai Slack".to_owned(), true))
        );
    }

    #[test]
    fn a_title_two_connectors_share_is_ambiguous_and_lists_them() {
        let error = picked("slack").unwrap_err();

        assert!(error.contains("2 Connectors match slack"), "{error}");
        assert!(error.contains("claude.ai Slack"), "{error}");
        assert!(error.contains("plugin:other:Slack"), "{error}");
    }

    #[test]
    fn a_valid_name_nothing_matches_is_taken_as_unknown() {
        assert_eq!(
            picked("plugin:hm:ledger"),
            Ok(("plugin:hm:ledger".to_owned(), false))
        );
    }

    #[test]
    fn a_name_no_connector_can_have_is_refused() {
        let error = picked("   ").unwrap_err();

        assert!(error.contains("isn't a Connector's name"), "{error}");
    }

    #[test]
    fn the_list_shows_title_name_kind_status_and_tool_count() {
        let mut report = catalog();
        report.connectors[1].status = ConnectorStatus::NeedsSignIn;
        report.connectors[2].status = ConnectorStatus::Failed;
        report.connectors[2].error = Some("answered 502".to_owned());

        let shown = listing(&report, ConnectorScope::Defaults, false);

        assert!(
            shown.contains(
                "mailspring  (plugin:hm:mailspring)\n  Program on this computer, connected, 2 tools\n"
            ),
            "{shown}"
        );
        assert!(
            shown.contains("Online service, needs sign-in, 2 tools"),
            "{shown}"
        );
        assert!(
            shown.contains("Online service, failed: answered 502, 2 tools"),
            "{shown}"
        );
        assert!(!shown.contains("list_threads"), "{shown}");
    }

    #[test]
    fn a_program_on_this_computer_carries_the_warning_unless_it_is_off() {
        let mut report = catalog();
        let allowed = listing(&report, ConnectorScope::Defaults, false);
        report.connectors[0].default = ConnectorSetting::Off;
        report.connectors[0].effective = ConnectorSetting::Off;
        let off = listing(&report, ConnectorScope::Defaults, false);

        assert_eq!(
            allowed
                .matches("Runs on this computer with your permissions")
                .count(),
            1,
            "{allowed}"
        );
        assert!(
            allowed.contains("Tasks at any Access level can use it to reach your files."),
            "{allowed}"
        );
        assert!(!off.contains("Runs on this computer"), "{off}");
    }

    #[test]
    fn tools_are_listed_with_what_they_may_do_when_asked_for() {
        let shown = listing(&catalog(), ConnectorScope::Defaults, true);

        assert!(
            shown.contains("    list_threads [reads only]  List threads\n"),
            "{shown}"
        );
        assert!(
            shown.contains("    trash [may destroy something]\n"),
            "{shown}"
        );
    }

    #[test]
    fn a_scope_shows_what_it_says_by_name_for_the_rest_and_what_a_task_gets() {
        let task: TaskId = "00000000-0000-0000-0000-000000000007".parse().unwrap();
        let mut report = catalog();
        report.named = vec![
            NamedConnectorSetting {
                name: "plugin:hm:mailspring".to_owned(),
                setting: ConnectorSetting::AskFirst,
            },
            NamedConnectorSetting {
                name: "plugin:hm:ledger".to_owned(),
                setting: ConnectorSetting::Off,
            },
        ];
        report.others = Some(ConnectorSetting::Off);
        report.connectors[0].effective = ConnectorSetting::AskFirst;
        report.connectors[1].effective = ConnectorSetting::Off;

        let shown = listing(&report, ConnectorScope::Task { task }, false);

        assert!(shown.contains("  Task says: Ask first\n"), "{shown}");
        assert!(shown.contains("  This Task gets: Ask first\n"), "{shown}");
        assert!(
            shown.contains("  Task says: Off, as for every Connector it doesn't name\n"),
            "{shown}"
        );
        assert!(
            shown.contains("The Task also names Connectors this computer hasn't seen:\n  plugin:hm:ledger: Off\n"),
            "{shown}"
        );
        assert!(
            shown.contains("The Task says about Connectors it doesn't name: Off\n"),
            "{shown}"
        );
    }

    #[test]
    fn no_connectors_says_when_concierge_learns_them() {
        let shown = listing(
            &ConnectorsReport::default(),
            ConnectorScope::Defaults,
            false,
        );

        assert!(
            shown.starts_with("No Connectors yet. Concierge lists the MCP servers Claude Code loads once a Task has started."),
            "{shown}"
        );
    }

    #[test]
    fn a_change_is_shown_as_the_connector_it_made_or_as_a_line_for_a_name_unseen() {
        let mut report = catalog();
        report.connectors[0].effective = ConnectorSetting::Off;
        report.named = vec![NamedConnectorSetting {
            name: "plugin:hm:ledger".to_owned(),
            setting: ConnectorSetting::AskFirst,
        }];
        report.others = Some(ConnectorSetting::Off);
        let scope = ConnectorScope::Defaults;

        let known = entry(
            &report,
            scope,
            &Target::Named("plugin:hm:mailspring".to_owned()),
        );
        let unseen = entry(
            &report,
            scope,
            &Target::Named("plugin:hm:ledger".to_owned()),
        );
        let forgotten = entry(&report, scope, &Target::Named("plugin:hm:other".to_owned()));
        let others = entry(&report, scope, &Target::Others);

        assert!(known.contains("Setting: Off\n"), "{known}");
        assert_eq!(unseen, "plugin:hm:ledger: Ask first\n");
        assert_eq!(forgotten, "plugin:hm:other: follows the default\n");
        assert_eq!(others, "Connectors not named: Off\n");
    }

    #[test]
    fn limiting_an_automation_allows_the_named_connectors_and_turns_the_rest_off() {
        let changes = limit_to(&["a".to_owned(), "b".to_owned()]);

        assert_eq!(changes.len(), 3);
        assert_eq!(changes[0].connector.as_deref(), Some("a"));
        assert_eq!(changes[1].setting, Some(ConnectorSetting::Allowed));
        assert_eq!(changes[2].connector, None);
        assert_eq!(changes[2].setting, Some(ConnectorSetting::Off));
    }
}
