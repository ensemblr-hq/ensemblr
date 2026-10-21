//! Automations and their Runs on the command line.

use std::convert::Infallible;
use std::fmt::Write as _;
use std::path::PathBuf;
use std::process::ExitCode;
use std::str::FromStr;

use clap::{Args, Subcommand, ValueEnum};
use concierge_client::{
    AutomationInfo, AutomationSpec, Client, RunCause, RunInfo, RunMachinesSpec, RunNow,
    TriggerSpec, run_machines_note, run_now_asked,
};
use concierge_core::{
    AccessLevel, ApprovalMode, AutomationId, Grant, NEW_AUTOMATION_ACCESS_LEVEL, ProjectId,
};

use crate::connectors::{limit_to, resolve_names};
use crate::project::{ProjectRef, absolute};
use crate::{CliError, Level, attach_task, never_ask, out, render};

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
#[expect(
    clippy::struct_excessive_bools,
    reason = "one flag per Approval mode, `--yes` and `--unseen`"
)]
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
    /// Make a Folder Read only for each Run's Task: one given with
    /// --folder, or one of its Project's. Repeat it for more. On `edit`
    /// the Folders named replace the Automation's Read only Folders.
    #[arg(long = "read-only", value_name = "DIR", value_parser = absolute)]
    read_only: Vec<PathBuf>,
    /// Each Run's Access level. Folder access when making one, unless named.
    #[arg(long, value_enum)]
    access: Option<Level>,
    /// Let each Run act without asking first, except before a permanent
    /// delete (Approval mode Auto).
    #[arg(long)]
    auto: bool,
    /// Ask before each write, shell command and outbound action (Approval
    /// mode Ask, the default for a new Automation).
    #[arg(long, conflicts_with = "auto")]
    ask: bool,
    /// Never ask, permanent deletes included (Approval mode Never ask). Asks
    /// you to confirm first.
    #[arg(long, conflicts_with_all = ["auto", "ask"])]
    never_ask: bool,
    /// Confirm Never ask without being asked, as a script must.
    #[arg(long, requires = "never_ask")]
    yes: bool,
    /// Switch a Grant on for each Run. Repeat it for more.
    #[arg(long = "grant", value_enum)]
    grants: Vec<GrantName>,
    /// Let each Run use only this Connector (an MCP server, by its name or
    /// its title, as `concierge connectors` shows). Repeat it for more; every
    /// other Connector is Off for the Automation. This replaces everything
    /// the Automation says about Connectors, whatever `concierge connectors
    /// set --automation` chose before. Without it, `create` leaves its Runs
    /// following the defaults and `edit` leaves its Connectors as they are.
    #[arg(long = "connector", value_name = "NAME")]
    connectors: Vec<String>,
    /// Take a `--connector` name this computer hasn't seen, for a Connector
    /// of another Machine. Without it, such a name is refused as a typo.
    #[arg(long, requires = "connectors")]
    unseen: bool,
    /// Run it on this Machine of the Account: its name, its id, or the
    /// start of its id, as `concierge account` shows. Repeat it for more;
    /// each one fires the Trigger on its own. A new Automation runs on this
    /// Machine alone unless named; on `edit` the Machines named replace its
    /// own.
    #[arg(
        long = "machine",
        value_name = "MACHINE",
        conflicts_with = "every_machine"
    )]
    machines: Vec<String>,
    /// Run it on every Machine of the Account, those that sign in later too.
    /// Each one fires the Trigger on its own.
    #[arg(long)]
    every_machine: bool,
}

impl Fields {
    /// The Approval mode a flag names, if one does.
    pub(crate) const fn requested_mode(&self) -> Option<ApprovalMode> {
        crate::flagged_mode(self.auto, self.ask, self.never_ask)
    }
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
    /// Drop the limit on Connectors: this replaces everything the
    /// Automation says about Connectors with nothing, so its Runs follow the
    /// defaults (and their Project's say) again.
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
            return match client.run_automation_now(id).await? {
                RunNow::Started(run) => started(client, run, follow).await,
                RunNow::Requested { machines } => {
                    out(&format!("{}\n", run_now_asked(&machines)));
                    Ok(ExitCode::SUCCESS)
                }
            };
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
    if !never_ask::confirm(fields.requested_mode(), fields.yes)? {
        return Ok(());
    }
    let connectors = std::mem::take(&mut fields.connectors);
    // Looked up first, so a name that's wrong leaves no Automation behind.
    let names = limit_names(client, &connectors, fields.unseen).await?;
    let machines = picked_machines(client, &fields).await?;
    let spec = AutomationSpec {
        machines,
        ..new_spec(client, fields, trigger).await?
    };
    // The limit is saved with the Automation, in one write, so no Run ever
    // starts without it.
    let made = match &names {
        Some(names) => {
            client
                .create_automation_with_connectors(spec, limit_to(names))
                .await?
        }
        None => client.create_automation(spec).await?,
    };
    out(&automation_table(&[made], render::now_millis()));
    if let Some(names) = names {
        limited(&names);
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
    if !never_ask::confirm(fields.requested_mode(), fields.yes)? {
        return Ok(());
    }
    let connectors = std::mem::take(&mut fields.connectors);
    let names = limit_names(client, &connectors, fields.unseen).await?;
    let current = current_spec(client, id).await?;
    let project = match &fields.project {
        Some(project) => Some(project.resolve(client).await?),
        None => None,
    };
    let machines = picked_machines(client, &fields).await?;
    let spec = edited_spec(current, fields, project, trigger, removals);
    let spec = AutomationSpec {
        machines: machines.or(spec.machines),
        ..spec
    };
    // What it says about Connectors changes in the same write as the rest.
    let changes = match &names {
        Some(names) => Some(limit_to(names)),
        None => removals.all_connectors.then(Vec::new),
    };
    let updated = match changes {
        Some(changes) => {
            client
                .update_automation_with_connectors(id, spec, changes)
                .await?
        }
        None => client.update_automation(id, spec).await?,
    };
    out(&automation_table(&[updated], render::now_millis()));
    if let Some(names) = names {
        limited(&names);
    } else if removals.all_connectors {
        eprintln!("Its Runs follow the defaults for Connectors.");
    }
    Ok(())
}

/// Says which Connectors an Automation's Runs are limited to.
fn limited(names: &[String]) {
    eprintln!("Its Runs can use only: {}.", names.join(", "));
}

/// The Connectors `--connector` limits an Automation to, as their names,
/// or `None` when none is named. `unseen` takes names this computer hasn't
/// seen.
async fn limit_names(
    client: &Client,
    connectors: &[String],
    unseen: bool,
) -> Result<Option<Vec<String>>, CliError> {
    if connectors.is_empty() {
        Ok(None)
    } else {
        resolve_names(client, connectors, unseen).await.map(Some)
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
    let approval_mode = fields.requested_mode().unwrap_or(ApprovalMode::Ask);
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
    // With a Project, a read-only Folder may be one of its; the daemon knows
    // which.
    if fields.project.is_none() {
        crate::project::check_among(&fields.read_only, &fields.folders)?;
    }
    let project = match &fields.project {
        Some(project) => Some(project.resolve(client).await?),
        None => None,
    };
    Ok(AutomationSpec {
        name,
        prompt,
        project,
        folders: fields.folders,
        read_only: fields.read_only,
        access: fields
            .access
            .map_or(NEW_AUTOMATION_ACCESS_LEVEL, AccessLevel::from),
        grants: fields.grants.into_iter().map(Grant::from).collect(),
        approval_mode,
        trigger,
        machines: None,
    })
}

/// The Run machines `fields` pick, looked up among the Account's, or
/// `None` when they pick none.
async fn picked_machines(
    client: &Client,
    fields: &Fields,
) -> Result<Option<RunMachinesSpec>, CliError> {
    if fields.every_machine {
        return Ok(Some(RunMachinesSpec::Every));
    }
    if fields.machines.is_empty() {
        return Ok(None);
    }
    let account = client.account().await?;
    let machines = fields
        .machines
        .iter()
        .map(|wanted| crate::account::find_machine(&account, wanted))
        .collect::<Result<Vec<_>, _>>()?;
    Ok(Some(RunMachinesSpec::Only { machines }))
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
    let requested_mode = fields.requested_mode();
    let project = match (named_project, removals.no_project) {
        (Some(project), _) => Some(project),
        (None, true) => None,
        (None, false) => current.project,
    };
    let read_only = if !fields.read_only.is_empty() {
        fields.read_only
    } else if removals.no_folders || !fields.folders.is_empty() {
        // Folders that are gone take their marks with them; a Project
        // Folder's mark stays.
        current
            .read_only
            .into_iter()
            .filter(|path| !current.folders.contains(path))
            .collect()
    } else {
        current.read_only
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
    let approval_mode = requested_mode.unwrap_or(current.approval_mode);
    AutomationSpec {
        name: fields.name.unwrap_or(current.name),
        prompt: fields.prompt.unwrap_or(current.prompt),
        project,
        folders,
        read_only,
        access: fields.access.map_or(current.access, AccessLevel::from),
        grants,
        approval_mode,
        trigger: trigger.named().unwrap_or(current.trigger),
        machines: current.machines,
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
        for folder in &automation.spec.read_only {
            let _infallible = writeln!(
                table,
                "    Read only: {}",
                render::visible(&folder.display().to_string())
            );
        }
        if let Some(machines) = run_machines_note(automation) {
            let _infallible = writeln!(table, "    {}", render::visible(&machines));
        }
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
mod tests;
