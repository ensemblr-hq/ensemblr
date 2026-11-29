//! Where things live (ADR 0097), as plain data: the Accounts this Machine
//! is signed in to and how the app names them, by their Alias when they
//! have one (ADR 0100), the Default Account, the
//! groups the sidebar shows once there are two Accounts, what leaves the
//! Machine when it signs out of one, what a move says, and the warning a
//! message gets for taking another Account's files.

pub(crate) mod groups;

use std::collections::BTreeSet;

use concierge_client::{AccountEntry, ReachWarning};
use concierge_core::{AccountChoice, AccountId};
use ensemblr_lang::Msg;

use crate::words::{msg, tr, tr_with};

/// What the line under This Machine only says in a picker.
pub(crate) const THIS_MACHINE_DETAIL: Msg = msg("composer-placement-this-machine-detail");

/// What a group, a picker or a mark calls a thing whose Account this
/// Machine has left, until the daemon stops listing it.
const UNKNOWN_ACCOUNT: Msg = msg("composer-placement-unknown-account");

/// The composer chip's tooltip.
pub(crate) const CHIP_TOOLTIP: Msg = msg("composer-placement-chip-tooltip");

/// One Account, as the app names it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct KnownAccount {
    pub(crate) id: AccountId,
    pub(crate) email: String,
    pub(crate) server: String,
    /// The Alias the user gave it on this Machine.
    pub(crate) alias: Option<String>,
}

impl KnownAccount {
    /// The Accounts of a status the daemon sent, in its order.
    pub(crate) fn from_entries(entries: &[AccountEntry]) -> Vec<Self> {
        entries
            .iter()
            .map(|entry| Self {
                id: entry.account,
                email: entry.email.clone(),
                server: entry.server.clone(),
                alias: entry.alias.clone(),
            })
            .collect()
    }
}

/// The Accounts this Machine is signed in to, earliest first, and the
/// Default Account, as the daemon last said.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct Accounts {
    known: Vec<KnownAccount>,
    default: Option<AccountChoice>,
}

impl Accounts {
    #[cfg(test)]
    pub(crate) const fn new(known: Vec<KnownAccount>, default: Option<AccountChoice>) -> Self {
        Self { known, default }
    }

    pub(crate) fn set_known(&mut self, known: Vec<KnownAccount>) {
        self.known = known;
    }

    pub(crate) const fn set_default(&mut self, default: Option<AccountChoice>) {
        self.default = default;
    }

    /// The Accounts, earliest signed in first.
    pub(crate) fn known(&self) -> &[KnownAccount] {
        &self.known
    }

    /// Whether the user has anywhere to choose between: at least one
    /// Account, beside This Machine only. With none, nothing in the app
    /// mentions Accounts outside Settings.
    pub(crate) fn offers_choice(&self) -> bool {
        !self.known.is_empty()
    }

    /// Whether the sidebar groups by Account: once there are two.
    pub(crate) fn groups_sidebar(&self) -> bool {
        self.known.len() > 1
    }

    /// Whether a new Chat offers a choice of Account, in the Composer and
    /// the Quick panel: once there are two. With one, new Chats go to the
    /// Default Account, which Settings changes (ADR 0099).
    pub(crate) fn offers_chat_choice(&self) -> bool {
        self.known.len() > 1
    }

    fn get(&self, account: AccountId) -> Option<&KnownAccount> {
        self.known.iter().find(|known| known.id == account)
    }

    /// Where new Chats start: the Default Account the daemon named, This
    /// Machine only for one the Machine has left, and the first Account,
    /// or This Machine only, until the daemon says (ADR 0097).
    pub(crate) fn default_choice(&self) -> AccountChoice {
        match self.default {
            Some(AccountChoice::Account(account)) if self.get(account).is_none() => {
                AccountChoice::ThisMachineOnly
            }
            Some(choice) => choice,
            None => self
                .known
                .first()
                .map_or(AccountChoice::ThisMachineOnly, |first| {
                    AccountChoice::Account(first.id)
                }),
        }
    }

    /// Every place a thing can live, as pickers list them: the Accounts,
    /// then This Machine only.
    pub(crate) fn choices(&self) -> Vec<AccountChoice> {
        self.known
            .iter()
            .map(|known| AccountChoice::Account(known.id))
            .chain([AccountChoice::ThisMachineOnly])
            .collect()
    }

    /// `choices` without `except`: where a thing can move.
    pub(crate) fn others(&self, except: AccountChoice) -> Vec<AccountChoice> {
        self.choices()
            .into_iter()
            .filter(|choice| *choice != except)
            .collect()
    }

    /// The name a picker, a group heading or a chip gives `choice`: the
    /// Account's Alias, or else its email address, or its server's host
    /// when another Account has the same address.
    pub(crate) fn name(&self, choice: AccountChoice) -> String {
        let AccountChoice::Account(account) = choice else {
            return tr("composer-placement-this-machine-only").to_owned();
        };
        let Some(known) = self.get(account) else {
            return UNKNOWN_ACCOUNT.get().to_owned();
        };
        if let Some(alias) = &known.alias {
            return alias.clone();
        }
        let shared = self
            .known
            .iter()
            .filter(|other| other.email == known.email)
            .count()
            > 1;
        if shared {
            host(&known.server).to_owned()
        } else {
            known.email.clone()
        }
    }

    /// The line under `choice` in a picker: the server's host, with the
    /// email address when an Alias names the Account, or what This Machine
    /// only means.
    pub(crate) fn detail(&self, choice: AccountChoice) -> String {
        match choice {
            AccountChoice::ThisMachineOnly => THIS_MACHINE_DETAIL.get().to_owned(),
            AccountChoice::Account(account) => self.get(account).map_or_else(
                || tr("composer-placement-account-gone").to_owned(),
                |known| match known.alias {
                    Some(_) => tr_with(
                        "composer-placement-detail-alias",
                        &[
                            ("email", known.email.as_str().into()),
                            ("host", host(&known.server).into()),
                        ],
                    ),
                    None => tr_with(
                        "composer-placement-detail-syncs",
                        &[("host", host(&known.server).into())],
                    ),
                },
            ),
        }
    }

    /// The server `choice` syncs through, as a host, or `None` for This
    /// Machine only and an Account the Machine has left.
    pub(crate) fn host(&self, choice: AccountChoice) -> Option<&str> {
        choice
            .account()
            .and_then(|account| self.get(account))
            .map(|known| host(&known.server))
    }
}

/// `server` without its scheme or a trailing slash: `sync.example.com`.
pub(crate) fn host(server: &str) -> &str {
    let bare = server
        .strip_prefix("https://")
        .or_else(|| server.strip_prefix("http://"))
        .unwrap_or(server);
    bare.trim_end_matches('/')
}

/// Whether the Composer shows the Account chip: the Machine has two
/// Accounts to choose between, the Task has had no message, and this
/// Account may write to it.
pub(crate) fn offers_account(can_change: bool, can_write: bool, accounts: &Accounts) -> bool {
    can_change && can_write && accounts.offers_chat_choice()
}

/// The place after `current` among `choices`, round to the first: what the
/// Quick panel's chip moves to on a click.
pub(crate) fn next_account(current: AccountChoice, choices: &[AccountChoice]) -> AccountChoice {
    choices
        .iter()
        .position(|choice| *choice == current)
        .map_or_else(
            || choices.first().copied(),
            |at| choices.get((at + 1) % choices.len()).copied(),
        )
        .unwrap_or(current)
}

/// The things of one Account on this Machine: what signing out removes, and
/// what "Move them first" moves.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) struct Leaving {
    pub(crate) projects: usize,
    /// Tasks outside a Project; a Project's go with it.
    pub(crate) tasks: usize,
    /// Automations outside a Project.
    pub(crate) automations: usize,
    pub(crate) skills: usize,
}

impl Leaving {
    pub(crate) const fn is_empty(&self) -> bool {
        self.projects + self.tasks + self.automations + self.skills == 0
    }
}

/// `count` of a kind of thing, as "1 Project" or "3 Projects". `kind` is one
/// of "project", "task", "automation" and "skill".
fn counted(count: usize, kind: Kind) -> String {
    let args = [("count", count.into())];
    match kind {
        Kind::Project => tr_with("composer-placement-count-project", &args),
        Kind::Task => tr_with("composer-placement-count-task", &args),
        Kind::Automation => tr_with("composer-placement-count-automation", &args),
        Kind::Skill => tr_with("composer-placement-count-skill", &args),
    }
}

/// What `counted` counts.
#[derive(Clone, Copy)]
enum Kind {
    Project,
    Task,
    Automation,
    Skill,
}

/// `parts` as "a, b and c".
fn listed(parts: &[String]) -> String {
    match parts {
        [] => String::new(),
        [one] => one.clone(),
        [rest @ .., last] => tr_with(
            "composer-placement-list-end",
            &[
                ("rest", rest.join(", ").into()),
                ("last", last.as_str().into()),
            ],
        ),
    }
}

/// What signing out removes from this Machine. When it is the Account's
/// `last` Machine the server doesn't keep them either, which
/// [`LAST_MACHINE`] says.
pub(crate) fn leaving_line(leaving: &Leaving, last: bool) -> String {
    if leaving.is_empty() {
        return tr("composer-placement-leaving-none").to_owned();
    }
    let parts: Vec<String> = [
        (leaving.projects, Kind::Project),
        (leaving.tasks, Kind::Task),
        (leaving.automations, Kind::Automation),
        (leaving.skills, Kind::Skill),
    ]
    .into_iter()
    .filter(|(count, _)| *count > 0)
    .map(|(count, kind)| counted(count, kind))
    .collect();
    let args = [("list", listed(&parts).into())];
    match (last, leaving.projects > 0) {
        (false, false) => tr_with("composer-placement-leaving-kept", &args),
        (false, true) => tr_with("composer-placement-leaving-kept-projects", &args),
        (true, false) => tr_with("composer-placement-leaving-last", &args),
        (true, true) => tr_with("composer-placement-leaving-last-projects", &args),
    }
}

/// The warning when this Machine is the Account's last.
pub(crate) const LAST_MACHINE: Msg = msg("composer-placement-last-machine");

/// The warning when the server's list of Machines hasn't been read, so this
/// one may be the Account's last.
pub(crate) const LAST_MACHINE_MAYBE: Msg = msg("composer-placement-last-machine-maybe");

/// What the sign-out dialog's title asks.
pub(crate) fn sign_out_question(account: &str) -> String {
    tr_with(
        "composer-placement-sign-out-question",
        &[("account", account.into())],
    )
}

/// The sign-out dialog's title once the sign-out failed.
pub(crate) fn sign_out_failed(account: &str) -> String {
    tr_with(
        "composer-placement-sign-out-failed",
        &[("account", account.into())],
    )
}

/// What kind of thing moves, for the move dialog's words.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum MovedKind {
    Project,
    Task,
    Automation,
    Skill,
}

/// What the move dialog says moves with the thing and what becomes of the
/// first copy. `from` is the host the thing syncs through now, `None` for
/// This Machine only, which has no server to remove it from.
pub(crate) fn move_line(kind: MovedKind, from: Option<&str>) -> String {
    let args = [("host", from.unwrap_or_default().into())];
    match (kind, from) {
        (MovedKind::Project, None) => tr_with("composer-placement-move-project", &args),
        (MovedKind::Project, Some(_)) => tr_with("composer-placement-move-project-removed", &args),
        (MovedKind::Automation, None) => tr_with("composer-placement-move-automation", &args),
        (MovedKind::Automation, Some(_)) => {
            tr_with("composer-placement-move-automation-removed", &args)
        }
        (MovedKind::Task | MovedKind::Skill, None) => String::new(),
        (MovedKind::Task | MovedKind::Skill, Some(_)) => {
            tr_with("composer-placement-move-removed", &args)
        }
    }
}

/// The move dialog's title.
pub(crate) fn move_question(name: &str) -> String {
    tr_with("composer-placement-move-question", &[("name", name.into())])
}

/// The move dialog's title once the move failed.
pub(crate) fn move_failed(name: &str) -> String {
    tr_with("composer-placement-move-failed", &[("name", name.into())])
}

/// The strip above the Composer for a message that takes files from other
/// Accounts' things to the Task's server: "This message takes 2 files from
/// ada@home.example to sync.work.example." `None` when no file does.
pub(crate) fn reach_line(warnings: &[Option<ReachWarning>], accounts: &Accounts) -> Option<String> {
    let warned: Vec<&ReachWarning> = warnings.iter().flatten().collect();
    let first = warned.first()?;
    let froms: BTreeSet<AccountChoice> = warned.iter().map(|warning| warning.from).collect();
    let (from, name) = match froms.iter().collect::<Vec<_>>().as_slice() {
        [AccountChoice::ThisMachineOnly] => ("machine", String::new()),
        [one] => ("account", accounts.name(**one)),
        _ => ("others", String::new()),
    };
    Some(tr_with(
        "composer-placement-reach",
        &[
            ("count", warned.len().into()),
            ("from", from.into()),
            ("name", name.into()),
            ("host", host(&first.server).into()),
        ],
    ))
}

/// `name` where room is short: an address keeps its own part and the first
/// label of its domain, the part that tells two Accounts apart
/// (`ada@home.example` is `ada@home`); an Alias stays as it is.
pub(crate) fn short_name(name: &str) -> String {
    match name.split_once('@') {
        Some((own, domain)) => {
            let label = domain.split('.').next().unwrap_or(domain);
            format!("{own}@{label}")
        }
        None => name.to_owned(),
    }
}

#[cfg(test)]
mod tests;
