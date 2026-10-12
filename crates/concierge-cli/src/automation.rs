//! Automations and their Runs on the command line.

use std::convert::Infallible;
use std::fmt::Write as _;
use std::path::PathBuf;
use std::process::ExitCode;
use std::str::FromStr;

use clap::{Args, Subcommand, ValueEnum};
use concierge_client::{AutomationInfo, AutomationSpec, Client, RunCause, RunInfo, TriggerSpec};
use concierge_core::{
    AccessLevel, ApprovalMode, AutomationId, Grant, NEW_AUTOMATION_ACCESS_LEVEL, ProjectId,
};

use crate::connectors::{limit_automation, resolve_names, unlimit_automation};
use crate::project::{ProjectRef, absolute};
use crate::{CliError, Level, attach_task, out, render};

/// How many Runs `concierge automation runs` shows.
const RUNS_SHOWN: u32 = 20;

/// What to do with an Automation.
#[derive(Debug, Subcommand)]
pub(crate) enum AutomationCommand {
    /// List Automations and when they last ran.
    List,
    /// Make an Automation.
    Create {
        #[command(flatten)]
        fields: Fields,
        #[command(flatten)]
        trigger: TriggerArguments,
    },
    /// Change an Automation. Only what you name changes.
    Edit {
        /// The Automation: its slug, its name, its id, or the start of its id.
        automation: AutomationRef,
        #[command(flatten)]
        fields: Fields,
        #[command(flatten)]
        trigger: TriggerArguments,
        #[command(flatten)]
        removals: Removals,
    },
    /// Enable an Automation, so its Trigger starts Runs again. A schedule
    /// doesn't catch up on the Runs it missed while disabled.
    Enable {
        /// The Automation: its slug, its name, its id, or the start of its id.
        automation: AutomationRef,
    },
    /// Disable an Automation: its Trigger starts no Runs until it's enabled
    /// again. `run-now` still starts one.
    Disable {
        /// The Automation: its slug, its name, its id, or the start of its id.
        automation: AutomationRef,
    },
    /// Delete an Automation. Its Runs stay.
    Delete {
        /// The Automation: its slug, its name, its id, or the start of its id.
        automation: AutomationRef,
    },
    /// List an Automation's latest Runs.
    Runs {
        /// The Automation: its slug, its name, its id, or the start of its
        /// id. A deleted Automation's Runs are named by its whole id.
        automation: AutomationRef,
    },
    /// Start a Run now, whatever the Automation's Trigger is.
    RunNow {
        /// The Automation: its slug, its name, its id, or the start of its id.
        automation: AutomationRef,
        /// Follow the Run's Task until it's idle.
        #[arg(long)]
        follow: bool,
    },
    /// Show the URL and the secret of an Automation's webhook.
    Secret {
        /// The Automation: its slug, its name, its id, or the start of its id.
        automation: AutomationRef,
        /// Make up a new secret first. The old one stops working.
        #[arg(long)]
        rotate: bool,
    },
}

/// What an Automation's Runs are made of, as flags.
#[derive(Debug, Default, Args)]
pub(crate) struct Fields {
    /// Its name. Required when making one.
    #[arg(long)]
    name: Option<String>,
    /// What each Run starts with. Required when making one.
    #[arg(long)]
    prompt: Option<String>,
    /// The Project each Run's Task belongs to: its name, its id, or the
    /// start of its id.
    #[arg(long, value_name = "PROJECT")]
    project: Option<ProjectRef>,
    /// Attach a Folder to each Run's Task. Repeat it for more. On `edit`
    /// the Folders named replace the Automation's own Folders.
    #[arg(long = "folder", value_name = "DIR", value_parser = absolute)]
    folders: Vec<PathBuf>,
    /// Each Run's Access level. Folder access when making one, unless named.
    #[arg(long, value_enum)]
    access: Option<Level>,
    /// Let each Run act without asking first (Approval mode Auto).
    #[arg(long)]
    auto: bool,
    /// Ask before each write, shell command and outbound action (Approval
    /// mode Ask, the default for a new Automation).
    #[arg(long, conflicts_with = "auto")]
    ask: bool,
    /// Switch a Grant on for each Run. Repeat it for more.
    #[arg(long = "grant", value_enum)]
    grants: Vec<GrantName>,
    /// Let each Run use only this Connector (an MCP server, by its name or
    /// its title, as `concierge connectors` shows). Repeat it for more; every
    /// other Connector is Off for the Automation. Without it, its Runs
    /// follow the defaults. On `edit` the ones named replace what it was
    /// limited to.
    #[arg(long = "connector", value_name = "NAME")]
    connectors: Vec<String>,
}

/// What `edit` can take away.
#[derive(Debug, Default, Args)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "one flag per kind of thing `edit` can take away"
)]
pub(crate) struct Removals {
    /// Take the Automation out of its Project.
    #[arg(long, conflicts_with = "project")]
    no_project: bool,
    /// Detach all of the Automation's own Folders.
    #[arg(long, conflicts_with = "folders")]
    no_folders: bool,
    /// Switch every Grant off.
    #[arg(long, conflicts_with = "grants")]
    no_grants: bool,
    /// Drop the limit on Connectors: its Runs follow the defaults again.
    #[arg(long, conflicts_with = "connectors")]
    all_connectors: bool,
}

/// When an Automation runs: exactly one of these.
#[derive(Debug, Default, Args)]
#[command(next_help_heading = "Trigger (name one)")]
#[group(multiple = false)]
pub(crate) struct TriggerArguments {
    /// On a schedule: five fields (minute, hour, day of month, month,
    /// weekday), such as "0 9 * * MON".
    #[arg(long, value_name = "EXPR")]
    schedule: Option<String>,
    /// When something changes in this Folder.
    #[arg(long, value_name = "DIR", value_parser = absolute)]
    watch: Option<PathBuf>,
    /// When its local webhook is called.
    #[arg(long)]
    webhook: bool,
    /// When you log in or the machine wakes.
    #[arg(long)]
    login: bool,
    /// When you run `concierge run <automation>`.
    #[arg(long)]
    terminal: bool,
}

impl TriggerArguments {
    /// The Trigger these name, or `None` if none is named.
    fn named(self) -> Option<TriggerSpec> {
        if let Some(cron) = self.schedule {
            Some(TriggerSpec::Schedule { cron })
        } else if let Some(path) = self.watch {
            Some(TriggerSpec::WatchedFolder { path })
        } else if self.webhook {
            Some(TriggerSpec::LocalWebhook)
        } else if self.login {
            Some(TriggerSpec::LoginOrWake)
        } else if self.terminal {
            Some(TriggerSpec::TerminalCommand)
        } else {
            None
        }
    }
}

/// The Grants a flag can switch on.
#[derive(Debug, Clone, Copy, ValueEnum)]
pub(crate) enum GrantName {
    /// Claude drives the user's browser.
    BrowserControl,
    /// Claude drives the user's desktop.
    ComputerUse,
}

impl From<GrantName> for Grant {
    fn from(grant: GrantName) -> Self {
        match grant {
            GrantName::BrowserControl => Self::BrowserControl,
            GrantName::ComputerUse => Self::ComputerUse,
        }
    }
}

/// An Automation as the user typed it: its slug (`hows-it-going` for
/// `How's it going`), its name, its id, or the start of its id.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct AutomationRef(String);

impl FromStr for AutomationRef {
    type Err = Infallible;

    fn from_str(text: &str) -> Result<Self, Self::Err> {
        Ok(Self(text.trim().to_owned()))
    }
}

impl AutomationRef {
    /// The Automation this names. A whole id needs no asking, so a deleted
    /// Automation's Runs can still be listed.
    pub(crate) async fn resolve(&self, client: &Client) -> Result<AutomationId, CliError> {
        if let Ok(id) = self.0.to_ascii_lowercase().parse() {
            return Ok(id);
        }
        self.pick(&client.list_automations().await?)
    }

    /// An Automation whose slug is what was typed wins over one whose name
    /// matches, ignoring case, which wins over one whose id starts with it.
    /// No two Automations share a slug, so only a name or the start of an
    /// id can match several.
    fn pick(&self, automations: &[AutomationInfo]) -> Result<AutomationId, CliError> {
        if self.0.is_empty() {
            return Err(CliError::Usage(
                "name an Automation by its slug, name or id".to_owned(),
            ));
        }
        let prefix = self.0.to_ascii_lowercase();
        let tests: [&dyn Fn(&AutomationInfo) -> bool; 3] = [
            &|automation| automation.slug == self.0,
            &|automation| automation.spec.name.eq_ignore_ascii_case(&self.0),
            &|automation| automation.id.to_string().starts_with(&prefix),
        ];
        let matching = tests
            .iter()
            .map(|test| {
                automations
                    .iter()
                    .filter(|automation| test(automation))
                    .collect::<Vec<_>>()
            })
            .find(|matching| !matching.is_empty())
            .unwrap_or_default();
        match matching.as_slice() {
            [automation] => Ok(automation.id),
            [] => Err(CliError::Usage(format!(
                "no Automation has the slug or name {} or an id that starts with it; \
                 `concierge automation list` lists them",
                self.0
            ))),
            several => Err(CliError::Usage(format!(
                "{} Automations match {}: {}; name one by its slug",
                several.len(),
                self.0,
                several
                    .iter()
                    .map(|automation| automation.slug.as_str())
                    .collect::<Vec<_>>()
                    .join(", ")
            ))),
        }
    }
}

/// Carries out an Automation command.
pub(crate) async fn automation(
    client: &Client,
    command: AutomationCommand,
) -> Result<ExitCode, CliError> {
    match command {
        AutomationCommand::List => list(client).await,
        AutomationCommand::Create { fields, trigger } => create(client, fields, trigger).await,
        AutomationCommand::Edit {
            automation,
            fields,
            trigger,
            removals,
        } => edit(client, &automation, fields, trigger, &removals).await,
        AutomationCommand::Enable { automation } => set_enabled(client, &automation, true).await,
        AutomationCommand::Disable { automation } => set_enabled(client, &automation, false).await,
        AutomationCommand::Delete { automation } => delete(client, &automation).await,
        AutomationCommand::Runs { automation } => runs(client, &automation).await,
        AutomationCommand::RunNow { automation, follow } => {
            let id = automation.resolve(client).await?;
            return started(client, client.run_automation_now(id).await?, follow).await;
        }
        AutomationCommand::Secret { automation, rotate } => {
            secret(client, &automation, rotate).await
        }
    }?;
    Ok(ExitCode::SUCCESS)
}

async fn list(client: &Client) -> Result<(), CliError> {
    let automations = client.list_automations().await?;
    out(&automation_table(&automations, render::now_millis()));
    Ok(())
}

async fn create(
    client: &Client,
    mut fields: Fields,
    trigger: TriggerArguments,
) -> Result<(), CliError> {
    let connectors = std::mem::take(&mut fields.connectors);
    // Looked up first, so a name that's wrong leaves no Automation behind.
    let names = limit_names(client, &connectors).await?;
    let made = client
        .create_automation(new_spec(client, fields, trigger).await?)
        .await?;
    let id = made.id;
    out(&automation_table(&[made], render::now_millis()));
    if let Some(names) = names {
        limit_automation(client, id, &names).await?;
    }
    Ok(())
}

async fn edit(
    client: &Client,
    automation: &AutomationRef,
    mut fields: Fields,
    trigger: TriggerArguments,
    removals: &Removals,
) -> Result<(), CliError> {
    let id = automation.resolve(client).await?;
    let connectors = std::mem::take(&mut fields.connectors);
    let names = limit_names(client, &connectors).await?;
    let current = current_spec(client, id).await?;
    let project = match &fields.project {
        Some(project) => Some(project.resolve(client).await?),
        None => None,
    };
    let spec = edited_spec(current, fields, project, trigger, removals);
    let updated = client.update_automation(id, spec).await?;
    out(&automation_table(&[updated], render::now_millis()));
    if let Some(names) = names {
        limit_automation(client, id, &names).await?;
    } else if removals.all_connectors {
        unlimit_automation(client, id).await?;
    }
    Ok(())
}

/// The Connectors `--connector` limits an Automation to, as their names,
/// or `None` when none is named.
async fn limit_names(
    client: &Client,
    connectors: &[String],
) -> Result<Option<Vec<String>>, CliError> {
    if connectors.is_empty() {
        Ok(None)
    } else {
        resolve_names(client, connectors).await.map(Some)
    }
}

/// Turns the Automation on or off, and says what being off means.
async fn set_enabled(
    client: &Client,
    automation: &AutomationRef,
    enabled: bool,
) -> Result<(), CliError> {
    let id = automation.resolve(client).await?;
    let changed = client.set_automation_enabled(id, enabled).await?;
    let off = !changed.enabled;
    out(&automation_table(&[changed], render::now_millis()));
    if off {
        eprintln!(
            "Its Trigger starts no Runs until `concierge automation enable`; \
             `concierge automation run-now` still starts one."
        );
    }
    Ok(())
}

async fn delete(client: &Client, automation: &AutomationRef) -> Result<(), CliError> {
    client
        .delete_automation(automation.resolve(client).await?)
        .await?;
    Ok(())
}

async fn runs(client: &Client, automation: &AutomationRef) -> Result<(), CliError> {
    let id = automation.resolve(client).await?;
    let runs = client.automation_runs(id, RUNS_SHOWN).await?;
    out(&run_table(&runs, render::now_millis()));
    Ok(())
}

async fn secret(client: &Client, automation: &AutomationRef, rotate: bool) -> Result<(), CliError> {
    let id = automation.resolve(client).await?;
    let info = if rotate {
        client.rotate_webhook_secret(id).await?
    } else {
        current_info(client, id).await?
    };
    out(&webhook_lines(&info)?);
    Ok(())
}

/// `concierge run <automation>`: the terminal-command Trigger.
pub(crate) async fn run_from_terminal(
    client: &Client,
    automation: &AutomationRef,
    follow: bool,
) -> Result<ExitCode, CliError> {
    let id = automation.resolve(client).await?;
    started(client, client.trigger_automation(id).await?, follow).await
}

/// Says which Task the Run is, and follows it if asked to. Without
/// `follow`, stdout holds just the Task's id.
async fn started(client: &Client, run: RunInfo, follow: bool) -> Result<ExitCode, CliError> {
    if follow {
        eprintln!("Task {}", run.task);
        attach_task(client, run.task, false).await
    } else {
        out(&format!("{}\n", run.task));
        Ok(ExitCode::SUCCESS)
    }
}

/// The spec a new Automation starts with: everything the flags name, and
/// the same defaults as `concierge chat` for the rest.
async fn new_spec(
    client: &Client,
    fields: Fields,
    trigger: TriggerArguments,
) -> Result<AutomationSpec, CliError> {
    let name = fields
        .name
        .ok_or_else(|| CliError::Usage("name it with --name".to_owned()))?;
    let prompt = fields
        .prompt
        .ok_or_else(|| CliError::Usage("say what each Run does with --prompt".to_owned()))?;
    let trigger = trigger.named().ok_or_else(|| {
        CliError::Usage(
            "say when it runs: one of --schedule, --watch, --webhook, --login or --terminal"
                .to_owned(),
        )
    })?;
    let project = match &fields.project {
        Some(project) => Some(project.resolve(client).await?),
        None => None,
    };
    Ok(AutomationSpec {
        name,
        prompt,
        project,
        folders: fields.folders,
        access: fields
            .access
            .map_or(NEW_AUTOMATION_ACCESS_LEVEL, AccessLevel::from),
        grants: fields.grants.into_iter().map(Grant::from).collect(),
        approval_mode: if fields.auto {
            ApprovalMode::Auto
        } else {
            ApprovalMode::Ask
        },
        trigger,
    })
}

/// `current` with what the flags name replaced. `project` is the one
/// `--project` named, already looked up.
fn edited_spec(
    current: AutomationSpec,
    fields: Fields,
    named_project: Option<ProjectId>,
    trigger: TriggerArguments,
    removals: &Removals,
) -> AutomationSpec {
    let project = match (named_project, removals.no_project) {
        (Some(project), _) => Some(project),
        (None, true) => None,
        (None, false) => current.project,
    };
    let folders = if removals.no_folders {
        Vec::new()
    } else if fields.folders.is_empty() {
        current.folders
    } else {
        fields.folders
    };
    let grants = if removals.no_grants {
        Vec::new()
    } else if fields.grants.is_empty() {
        current.grants
    } else {
        fields.grants.into_iter().map(Grant::from).collect()
    };
    let approval_mode = if fields.auto {
        ApprovalMode::Auto
    } else if fields.ask {
        ApprovalMode::Ask
    } else {
        current.approval_mode
    };
    AutomationSpec {
        name: fields.name.unwrap_or(current.name),
        prompt: fields.prompt.unwrap_or(current.prompt),
        project,
        folders,
        access: fields.access.map_or(current.access, AccessLevel::from),
        grants,
        approval_mode,
        trigger: trigger.named().unwrap_or(current.trigger),
    }
}

async fn current_info(client: &Client, id: AutomationId) -> Result<AutomationInfo, CliError> {
    client
        .list_automations()
        .await?
        .into_iter()
        .find(|automation| automation.id == id)
        .ok_or_else(|| CliError::Usage(format!("there's no Automation {id}")))
}

async fn current_spec(client: &Client, id: AutomationId) -> Result<AutomationSpec, CliError> {
    Ok(current_info(client, id).await?.spec)
}

/// The webhook's URL and secret, or why there are none.
fn webhook_lines(info: &AutomationInfo) -> Result<String, CliError> {
    let webhook = info.webhook.as_ref().ok_or_else(|| {
        CliError::Usage(format!(
            "“{}” has no webhook; it starts from {}",
            render::visible(&info.spec.name),
            trigger_words(&info.spec.trigger)
        ))
    })?;
    Ok(format!(
        "url     {}\nsecret  {}\n",
        webhook.url, webhook.secret
    ))
}

/// Automations as a table: id and name, what starts them, whether the
/// Trigger is armed, or "off" for one turned off, when they run next and
/// last, then their problem if they have one.
pub(crate) fn automation_table(automations: &[AutomationInfo], now: u64) -> String {
    if automations.is_empty() {
        return "No Automations yet. Make one with `concierge automation create --name … \
                --prompt … --schedule \"0 9 * * *\"`.\n"
            .to_owned();
    }
    let mut table = String::new();
    for automation in automations {
        let next = automation
            .next_run
            .map_or_else(|| "-".to_owned(), |at| until(at, now));
        let last = automation.last_run.map_or_else(
            || "never".to_owned(),
            |at| render::ago(now.saturating_sub(at)),
        );
        // Writing to a String can't fail.
        let _infallible = writeln!(
            table,
            "{}  {}  {}  {}  {}  next {next}  last {last}",
            automation.id,
            automation.slug,
            render::visible(&automation.spec.name),
            render::visible(&trigger_summary(&automation.spec.trigger)),
            armed_word(automation),
        );
        if let Some(problem) = &automation.problem {
            let _infallible = writeln!(table, "    ! {}", render::visible(problem));
        }
    }
    table
}

/// Whether `automation`'s Trigger is armed, in a word.
const fn armed_word(automation: &AutomationInfo) -> &'static str {
    match (automation.enabled, automation.armed) {
        (false, _) => "off",
        (true, true) => "armed",
        (true, false) => "not armed",
    }
}

/// Runs as a table: when, why, how it went, its Task and its title.
pub(crate) fn run_table(runs: &[RunInfo], now: u64) -> String {
    if runs.is_empty() {
        return "No Runs yet. `concierge automation run-now` starts one.\n".to_owned();
    }
    let mut table = String::new();
    for run in runs {
        let title = if run.task_deleted {
            "(task deleted)".to_owned()
        } else {
            run.title
                .as_deref()
                .map_or_else(|| "(untitled)".to_owned(), render::one_line)
        };
        let when = render::ago(now.saturating_sub(run.started));
        // Writing to a String can't fail.
        let _infallible = writeln!(
            table,
            "{}  {when:>8}  {:<16}  {:<17}  {title}",
            run.task,
            cause_word(run.cause),
            run.state.label(),
        );
    }
    table
}

const fn cause_word(cause: RunCause) -> &'static str {
    match cause {
        RunCause::RunNow => "run now",
        RunCause::Schedule => "schedule",
        RunCause::WatchedFolder => "watched Folder",
        RunCause::LocalWebhook => "webhook",
        RunCause::LoginOrWake => "login or wake",
        RunCause::TerminalCommand => "terminal",
    }
}

/// What starts an Automation, with its settings, on one line.
fn trigger_summary(trigger: &TriggerSpec) -> String {
    match trigger {
        TriggerSpec::Schedule { cron } => format!("schedule {cron:?}"),
        TriggerSpec::WatchedFolder { path } => format!("watching {}", path.display()),
        TriggerSpec::LocalWebhook => "webhook".to_owned(),
        TriggerSpec::LoginOrWake => "login or wake".to_owned(),
        TriggerSpec::TerminalCommand => "terminal command".to_owned(),
    }
}

/// What a Trigger is called in a sentence.
const fn trigger_words(trigger: &TriggerSpec) -> &'static str {
    match trigger {
        TriggerSpec::Schedule { .. } => "a schedule",
        TriggerSpec::WatchedFolder { .. } => "a watched Folder",
        TriggerSpec::LocalWebhook => "a webhook",
        TriggerSpec::LoginOrWake => "login or wake",
        TriggerSpec::TerminalCommand => "a terminal command",
    }
}

/// `at` as a short "how long from now", or "now" when it is not ahead.
fn until(at: u64, now: u64) -> String {
    let minutes = at.saturating_sub(now) / 60_000;
    match minutes {
        0 => "now".to_owned(),
        1..60 => format!("in {minutes}m"),
        60..1440 => format!("in {}h", minutes / 60),
        _ => format!("in {}d", minutes / 1440),
    }
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use concierge_client::{
        AutomationSpec, RunCause, RunInfo, RunOutcome, RunState, TaskStatus, TriggerSpec,
        WebhookInfo,
    };
    use concierge_core::{AccessLevel, ApprovalMode, Grant, ProjectId};

    use super::{
        AutomationInfo, AutomationRef, Fields, Removals, TriggerArguments, automation_table,
        edited_spec, run_table, until, webhook_lines,
    };
    use crate::{CliError, Level};

    fn info(id: &str, name: &str) -> AutomationInfo {
        AutomationInfo {
            id: id.parse().unwrap(),
            slug: concierge_core::Slug::of(name).to_string(),
            spec: AutomationSpec {
                name: name.to_owned(),
                prompt: "Say hello".to_owned(),
                project: None,
                folders: Vec::new(),
                access: AccessLevel::FullAccess,
                grants: Vec::new(),
                approval_mode: ApprovalMode::Auto,
                trigger: TriggerSpec::Schedule {
                    cron: "0 9 * * MON".to_owned(),
                },
            },
            home_machine: "0190f0e2-6c1e-7b1a-9f00-0000000000aa".parse().unwrap(),
            enabled: true,
            armed: false,
            problem: None,
            next_run: Some(2 * 3_600_000),
            last_run: None,
            webhook: None,
        }
    }

    #[test]
    fn an_automation_is_named_by_its_name_before_the_start_of_an_id() {
        let automations = [
            info("0190f0e2-6c1e-7b1a-9f00-000000000001", "Receipts"),
            info("0290f0e2-6c1e-7b1a-9f00-000000000002", "0190"),
        ];
        let pick = |typed: &str| typed.parse::<AutomationRef>().unwrap().pick(&automations);

        assert_eq!(pick("receipts").unwrap(), automations[0].id);
        assert_eq!(pick("0190").unwrap(), automations[1].id);
        assert_eq!(pick("0290f0").unwrap(), automations[1].id);
        assert!(pick("Garden").is_err());
        assert!(pick("").is_err());
    }

    #[test]
    fn an_automation_is_named_by_its_slug_before_another_ones_name() {
        let mut second = info("0290f0e2-6c1e-7b1a-9f00-000000000002", "Receipts");
        second.slug = "receipts-2".to_owned();
        let mut third = info("0390f0e2-6c1e-7b1a-9f00-000000000003", "receipts-2");
        third.slug = "receipts-2-2".to_owned();
        let automations = [
            info("0190f0e2-6c1e-7b1a-9f00-000000000001", "How's it going"),
            second,
            third,
        ];
        let pick = |typed: &str| typed.parse::<AutomationRef>().unwrap().pick(&automations);

        assert_eq!(pick("hows-it-going").unwrap(), automations[0].id);
        assert_eq!(pick("receipts-2").unwrap(), automations[1].id);
        assert_eq!(pick("receipts-2-2").unwrap(), automations[2].id);
        assert!(pick("hows").is_err());
    }

    #[test]
    fn two_automations_with_one_name_are_told_apart_by_their_slugs() {
        let mut second = info("0290f0e2-6c1e-7b1a-9f00-000000000002", "receipts");
        second.slug = "receipts-2".to_owned();
        let automations = [
            info("0190f0e2-6c1e-7b1a-9f00-000000000001", "Receipts"),
            second,
        ];
        let pick = |typed: &str| typed.parse::<AutomationRef>().unwrap().pick(&automations);

        assert_eq!(pick("receipts").unwrap(), automations[0].id);
        assert_eq!(pick("receipts-2").unwrap(), automations[1].id);
        match pick("Receipts") {
            Err(CliError::Usage(message)) => {
                assert!(message.contains("receipts, receipts-2"), "{message}");
            }
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn the_table_says_what_starts_each_automation_and_when_it_runs_next() {
        let table = automation_table(
            &[info("0190f0e2-6c1e-7b1a-9f00-000000000001", "Receipts")],
            0,
        );

        assert_eq!(
            table,
            "0190f0e2-6c1e-7b1a-9f00-000000000001  receipts  Receipts  \
             schedule \"0 9 * * MON\"  not armed  next in 2h  last never\n"
        );
        assert!(automation_table(&[], 0).starts_with("No Automations yet."));
    }

    #[test]
    fn the_table_says_whether_the_trigger_is_armed_and_what_is_wrong_when_it_is_not() {
        let mut watching = info("0190f0e2-6c1e-7b1a-9f00-000000000001", "Receipts");
        watching.armed = true;
        let mut stuck = info("0190f0e2-6c1e-7b1a-9f00-000000000002", "Backup");
        stuck.problem = Some("The schedule has no next run.".to_owned());

        let table = automation_table(&[watching, stuck], 0);

        let lines: Vec<&str> = table.lines().collect();
        assert!(lines[0].contains("  armed  next"), "{table}");
        assert!(lines[1].contains("  not armed  next"), "{table}");
        assert_eq!(lines[2], "    ! The schedule has no next run.");
    }

    #[test]
    fn the_table_says_off_for_an_automation_turned_off() {
        let mut off = info("0190f0e2-6c1e-7b1a-9f00-000000000001", "Receipts");
        off.enabled = false;
        off.next_run = None;

        let table = automation_table(&[off], 0);

        assert!(table.contains("  off  next -"), "{table}");
    }

    fn project() -> ProjectId {
        "0190f0e2-6c1e-7b1a-9f00-000000000101".parse().unwrap()
    }

    fn edit(fields: Fields, trigger: TriggerArguments, removals: &Removals) -> AutomationSpec {
        let mut current = info("0190f0e2-6c1e-7b1a-9f00-000000000001", "Receipts").spec;
        current.project = Some(project());
        current.folders = vec!["/home/me/Receipts".into()];
        current.grants = vec![Grant::BrowserControl];
        edited_spec(current, fields, None, trigger, removals)
    }

    #[test]
    fn an_edit_that_names_nothing_changes_nothing() {
        let spec = edit(
            Fields::default(),
            TriggerArguments::default(),
            &Removals::default(),
        );

        let mut expected = info("0190f0e2-6c1e-7b1a-9f00-000000000001", "Receipts").spec;
        expected.project = Some(project());
        expected.folders = vec!["/home/me/Receipts".into()];
        expected.grants = vec![Grant::BrowserControl];
        assert_eq!(spec, expected);
    }

    #[test]
    fn folders_named_on_an_edit_replace_the_automations_folders() {
        let spec = edit(
            Fields {
                folders: vec!["/home/me/Taxes".into()],
                ..Fields::default()
            },
            TriggerArguments::default(),
            &Removals::default(),
        );

        assert_eq!(spec.folders, [PathBuf::from("/home/me/Taxes")]);
    }

    #[test]
    fn an_edit_can_take_away_the_project_the_folders_and_the_grants() {
        let spec = edit(
            Fields::default(),
            TriggerArguments::default(),
            &Removals {
                no_project: true,
                no_folders: true,
                no_grants: true,
                all_connectors: false,
            },
        );

        assert_eq!(spec.project, None);
        assert_eq!(spec.folders, Vec::<PathBuf>::new());
        assert_eq!(spec.grants, Vec::<Grant>::new());
    }

    #[test]
    fn an_edit_changes_the_access_level_the_approval_mode_and_the_trigger_it_names() {
        let spec = edit(
            Fields {
                name: Some("Digest".to_owned()),
                access: Some(Level::Home),
                ask: true,
                ..Fields::default()
            },
            TriggerArguments {
                login: true,
                ..TriggerArguments::default()
            },
            &Removals::default(),
        );

        assert_eq!(spec.name, "Digest");
        assert_eq!(spec.access, AccessLevel::HomeAccess);
        assert_eq!(spec.approval_mode, ApprovalMode::Ask);
        assert_eq!(spec.trigger, TriggerSpec::LoginOrWake);
        assert_eq!(spec.prompt, "Say hello");
    }

    #[test]
    fn an_edit_that_names_a_project_moves_the_automation_into_it() {
        let other: ProjectId = "0190f0e2-6c1e-7b1a-9f00-000000000102".parse().unwrap();
        let mut current = info("0190f0e2-6c1e-7b1a-9f00-000000000001", "Receipts").spec;
        current.project = Some(project());

        let spec = edited_spec(
            current,
            Fields::default(),
            Some(other),
            TriggerArguments::default(),
            &Removals::default(),
        );

        assert_eq!(spec.project, Some(other));
    }

    #[test]
    fn a_webhook_automation_shows_its_url_and_secret() {
        let mut hook = info("0190f0e2-6c1e-7b1a-9f00-000000000001", "Hook");
        hook.spec.trigger = TriggerSpec::LocalWebhook;
        hook.webhook = Some(WebhookInfo {
            url: "http://127.0.0.1:7/hooks/x".to_owned(),
            secret: "s3cret".to_owned(),
        });

        assert_eq!(
            webhook_lines(&hook).unwrap(),
            "url     http://127.0.0.1:7/hooks/x\nsecret  s3cret\n"
        );
    }

    #[test]
    fn an_automation_without_a_webhook_says_what_starts_it_instead() {
        let Err(CliError::Usage(message)) =
            webhook_lines(&info("0190f0e2-6c1e-7b1a-9f00-000000000001", "Receipts"))
        else {
            panic!("expected a usage error");
        };

        assert!(message.contains("has no webhook"), "{message}");
        assert!(message.contains("a schedule"), "{message}");
    }

    fn run(task: &str, state: RunState, outcome: Option<RunOutcome>) -> RunInfo {
        RunInfo {
            id: "0190f0e2-6c1e-7b1a-9f00-000000000301".parse().unwrap(),
            automation: "0190f0e2-6c1e-7b1a-9f00-000000000201".parse().unwrap(),
            task: task.parse().unwrap(),
            cause: RunCause::Schedule,
            started: 0,
            title: Some("Sort receipts".to_owned()),
            task_deleted: false,
            status: TaskStatus::Idle,
            outcome,
            state,
        }
    }

    #[test]
    fn the_run_table_shows_the_state_the_daemon_resolved() {
        let table = run_table(
            &[
                run(
                    "0190f0e2-6c1e-7b1a-9f00-000000000001",
                    RunState::AwaitingApproval,
                    None,
                ),
                run(
                    "0190f0e2-6c1e-7b1a-9f00-000000000002",
                    RunState::Completed,
                    Some(RunOutcome::Completed),
                ),
            ],
            2 * 3_600_000,
        );

        let lines: Vec<&str> = table.lines().collect();
        assert!(
            lines[0].contains("  Awaiting approval  Sort receipts"),
            "{table}"
        );
        assert!(
            lines[1].contains("  Completed          Sort receipts"),
            "{table}"
        );
        assert!(run_table(&[], 0).starts_with("No Runs yet."));
    }

    #[test]
    fn the_run_table_names_a_run_whose_task_was_deleted() {
        let deleted = RunInfo {
            task_deleted: true,
            title: None,
            ..run(
                "0190f0e2-6c1e-7b1a-9f00-000000000001",
                RunState::Interrupted,
                None,
            )
        };

        let table = run_table(&[deleted], 0);

        assert!(
            table.contains("  Interrupted        (task deleted)"),
            "{table}"
        );
    }

    #[test]
    fn a_name_cant_repaint_the_terminal() {
        let table = automation_table(
            &[info(
                "0190f0e2-6c1e-7b1a-9f00-000000000001",
                "Receipts\u{1b}[2J",
            )],
            0,
        );

        assert!(!table.contains('\u{1b}'), "{table:?}");
    }

    #[test]
    fn a_time_ahead_reads_in_the_largest_whole_unit() {
        assert_eq!(until(10, 20), "now");
        assert_eq!(until(5 * 60_000, 0), "in 5m");
        assert_eq!(until(3 * 3_600_000, 0), "in 3h");
        assert_eq!(until(2 * 86_400_000, 0), "in 2d");
    }
    #[derive(Debug, clap::Parser)]
    struct Wrapper {
        #[command(subcommand)]
        command: super::AutomationCommand,
    }

    fn parsed(arguments: &[&str]) -> Result<Wrapper, clap::Error> {
        use clap::Parser as _;
        Wrapper::try_parse_from(std::iter::once("automation").chain(arguments.iter().copied()))
    }

    #[test]
    fn connector_repeats_and_all_connectors_conflicts_with_it_on_edit() {
        let made = parsed(&[
            "create",
            "--name",
            "Triage",
            "--prompt",
            "Go",
            "--terminal",
            "--connector",
            "mailspring",
            "--connector",
            "Slack",
        ])
        .unwrap();
        let super::AutomationCommand::Create { fields, .. } = made.command else {
            panic!("not a create");
        };

        assert_eq!(fields.connectors, ["mailspring", "Slack"]);
        assert!(parsed(&["edit", "triage", "--all-connectors"]).is_ok());
        assert!(
            parsed(&[
                "edit",
                "triage",
                "--connector",
                "mailspring",
                "--all-connectors"
            ])
            .is_err()
        );
        assert!(parsed(&["create", "--all-connectors"]).is_err());
    }
}
