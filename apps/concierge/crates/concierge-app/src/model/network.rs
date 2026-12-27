//! Settings' Network section as plain data (ADR 0017, ADR 0048): the lists
//! of hosts it edits, what is wrong with or worth knowing about an entry
//! as it is typed, the hosts a Task's proxy refused that nothing reaches
//! yet, and the lines the pane says.

use concierge_client::{NetworkSettings, ServerException, ServerHosts};
use concierge_core::{HostAdvice, HostPattern};
use ensemblr_lang::Msg;

pub(crate) use ensemblr_ui::paths::shown_path;

use crate::words::{msg, tr_with};

/// The line at the top of the pane: what the list is for and when a change
/// takes hold.
pub(crate) const APPLIES_TO: Msg = msg("settings-m-network-applies-to");

/// What no list can do.
pub(crate) const PORTS_NOTE: Msg = msg("settings-m-network-ports-note");

/// Why a host on this computer can stay blocked after it was added.
pub(crate) const LOCALHOST_NOTE: Msg = msg("settings-m-network-localhost-note");

/// Who gets the user's own hosts.
pub(crate) const YOUR_HOSTS_LINE: Msg = msg("settings-m-network-your-hosts-line");

/// Who gets a Connector's hosts.
pub(crate) const SERVERS_LINE: Msg = msg("settings-m-network-servers-line");

/// What the built-in hosts are.
pub(crate) const BUILT_IN_LINE: Msg = msg("settings-m-network-built-in-line");

/// What the hosts a Task's proxy refused are doing in Settings.
pub(crate) const REFUSED_LINE: Msg = msg("settings-m-network-refused-line");

/// What an invalid settings file stops, and how to mend it: the alert's
/// words, with what is wrong with the file under them.
pub(crate) const PROBLEM_NOTE: Msg = msg("settings-m-network-problem-note");

/// What the field shows while it is empty.
pub(crate) const PLACEHOLDER: Msg = msg("settings-m-network-placeholder");

/// One list of hosts the section edits.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub(crate) enum HostList {
    /// The user's own hosts, under `network.allow`. Folder access reaches
    /// them.
    Allow,
    /// The hosts of the MCP server with this name. Every level below Home
    /// access reaches them.
    Server(String),
}

impl HostList {
    /// The hosts it holds in `settings`: none for a server `settings`
    /// doesn't have.
    pub(crate) fn hosts<'a>(&self, settings: &'a NetworkSettings) -> &'a [String] {
        match self {
            Self::Allow => &settings.allow,
            Self::Server(name) => settings
                .servers
                .iter()
                .find(|server| server.name == *name)
                .map_or(&[], |server| server.hosts.as_slice()),
        }
    }
}

/// Who reaches a built-in host.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Reacher {
    EveryLevel,
    FolderAccess,
}

/// What the text typed for `list` comes to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Entry {
    /// Nothing typed.
    Blank,
    /// Text that can't be added, and why. `backticked` parts are hosts.
    Refused(String),
    /// A host that can be added, as it will be saved, and what is worth
    /// knowing first.
    Ready {
        /// The host, normalised.
        host: String,
        /// What to know before adding it, most important first.
        hints: Vec<Hint>,
    },
}

/// Something worth knowing about an entry that doesn't stop it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Hint {
    pub(crate) text: String,
    /// Whether it lets through more than the user likely meant.
    pub(crate) warning: bool,
}

/// Returns `advice` as the app's language words it.
fn advice_text(advice: &HostAdvice) -> String {
    match advice {
        HostAdvice::ApexNotCovered { apex } => {
            tr_with("settings-m-network-apex", &[("apex", apex.as_str().into())])
        }
        HostAdvice::SharedService { service } => tr_with(
            "settings-m-network-shared-service",
            &[("service", service.as_str().into())],
        ),
        HostAdvice::TopLevelDomain { domain } => tr_with(
            "settings-m-network-top-level",
            &[("domain", domain.as_str().into())],
        ),
    }
}

/// What adding `text` to `list` would do.
pub(crate) fn check(settings: &NetworkSettings, list: &HostList, text: &str) -> Entry {
    if text.trim().is_empty() {
        return Entry::Blank;
    }
    let pattern = match text.parse::<HostPattern>() {
        Ok(pattern) => pattern,
        Err(error) => {
            return Entry::Refused(tr_with(
                "settings-m-network-invalid",
                &[("host", error.text.as_str().into())],
            ));
        }
    };
    if let Some(why) = already_reached(settings, list, &pattern) {
        return Entry::Refused(why);
    }
    let hints = pattern
        .advice()
        .into_iter()
        .filter(|advice| match advice {
            HostAdvice::ApexNotCovered { apex } => !reaches(settings, list, apex),
            HostAdvice::SharedService { .. } | HostAdvice::TopLevelDomain { .. } => true,
        })
        .map(|advice| Hint {
            warning: !matches!(advice, HostAdvice::ApexNotCovered { .. }),
            text: advice_text(&advice),
        })
        .collect();
    Entry::Ready {
        host: pattern.to_string(),
        hints,
    }
}

/// Why adding `pattern` to `list` changes nothing, or `None` when it adds
/// a host.
fn already_reached(
    settings: &NetworkSettings,
    list: &HostList,
    pattern: &HostPattern,
) -> Option<String> {
    let host = pattern.to_string();
    for (listed, parsed) in patterns(list.hosts(settings)) {
        if parsed == *pattern {
            return Some(tr_with(
                "settings-m-network-already-in-list",
                &[("host", host.as_str().into())],
            ));
        }
        if parsed.covers(pattern) {
            return Some(tr_with(
                "settings-m-network-list-covers",
                &[("listed", listed.into()), ("host", host.as_str().into())],
            ));
        }
    }
    for (built_in, reacher) in built_in(settings, list) {
        let Ok(parsed) = built_in.parse::<HostPattern>() else {
            continue;
        };
        if parsed == *pattern {
            return Some(reached_by(reacher, &host, None));
        }
        if parsed.covers(pattern) {
            return Some(reached_by(reacher, &host, Some(built_in)));
        }
    }
    None
}

/// What it says that `reacher` reaches `host` already, through the built-in
/// host `through` when that is a wider pattern.
fn reached_by(reacher: Reacher, host: &str, through: Option<&str>) -> String {
    let host = ("host", host.into());
    match (reacher, through) {
        (Reacher::EveryLevel, None) => tr_with("settings-m-network-reached-every-level", &[host]),
        (Reacher::EveryLevel, Some(through)) => tr_with(
            "settings-m-network-reached-every-level-through",
            &[host, ("through", through.into())],
        ),
        (Reacher::FolderAccess, None) => {
            tr_with("settings-m-network-reached-folder-access", &[host])
        }
        (Reacher::FolderAccess, Some(through)) => tr_with(
            "settings-m-network-reached-folder-access-through",
            &[host, ("through", through.into())],
        ),
    }
}

/// Whether the level `list` applies at reaches `host` already.
fn reaches(settings: &NetworkSettings, list: &HostList, host: &str) -> bool {
    host.parse::<HostPattern>()
        .is_ok_and(|host| already_reached(settings, list, &host).is_some())
}

/// The built-in hosts the level `list` applies at reaches without it: the
/// user's own hosts go to Folder access, a server's to every level.
fn built_in<'a>(settings: &'a NetworkSettings, list: &HostList) -> Vec<(&'a str, Reacher)> {
    let every = settings
        .claude_hosts
        .iter()
        .map(|host| (host.as_str(), Reacher::EveryLevel));
    match list {
        HostList::Allow => every
            .chain(
                settings
                    .folder_access_hosts
                    .iter()
                    .map(|host| (host.as_str(), Reacher::FolderAccess)),
            )
            .collect(),
        HostList::Server(_) => every.collect(),
    }
}

/// Each of `hosts` with its pattern, skipping any that isn't one.
fn patterns(hosts: &[String]) -> impl Iterator<Item = (&str, HostPattern)> {
    hosts
        .iter()
        .filter_map(|host| Some((host.as_str(), host.parse().ok()?)))
}

/// The hosts in `refused` that Folder access doesn't reach yet, once each,
/// as they would be saved.
pub(crate) fn unreached(settings: &NetworkSettings, refused: &[String]) -> Vec<String> {
    let mut hosts: Vec<String> = Vec::new();
    for text in refused {
        if let Entry::Ready { host, .. } = check(settings, &HostList::Allow, text)
            && !hosts.contains(&host)
        {
            hosts.push(host);
        }
    }
    hosts
}

/// `settings` with `host` added at the end of `list`.
pub(crate) fn with_host(
    settings: &NetworkSettings,
    list: &HostList,
    host: &str,
) -> NetworkSettings {
    with_hosts(settings, list, |hosts| {
        hosts
            .iter()
            .cloned()
            .chain(std::iter::once(host.to_owned()))
            .collect()
    })
}

/// `settings` with `host` taken out of `list`.
pub(crate) fn without_host(
    settings: &NetworkSettings,
    list: &HostList,
    host: &str,
) -> NetworkSettings {
    with_hosts(settings, list, |hosts| {
        hosts.iter().filter(|kept| *kept != host).cloned().collect()
    })
}

fn with_hosts(
    settings: &NetworkSettings,
    list: &HostList,
    change: impl FnOnce(&[String]) -> Vec<String>,
) -> NetworkSettings {
    match list {
        HostList::Allow => NetworkSettings {
            allow: change(&settings.allow),
            ..settings.clone()
        },
        HostList::Server(name) => {
            let mut change = Some(change);
            let servers = settings
                .servers
                .iter()
                .map(|server| match change.take_if(|_| server.name == *name) {
                    Some(change) => ServerException {
                        hosts: change(&server.hosts),
                        ..server.clone()
                    },
                    None => server.clone(),
                })
                .collect();
            NetworkSettings {
                servers,
                ..settings.clone()
            }
        }
    }
}

/// What to send the daemon to go from `stored` to `wanted`: the whole of
/// the user's own hosts, and the hosts of each server that changed.
pub(crate) fn request(
    stored: &NetworkSettings,
    wanted: &NetworkSettings,
) -> (Vec<String>, Vec<ServerHosts>) {
    let servers = wanted
        .servers
        .iter()
        .filter(|server| {
            stored
                .servers
                .iter()
                .find(|before| before.name == server.name)
                .is_none_or(|before| before.hosts != server.hosts)
        })
        .map(|server| ServerHosts {
            name: server.name.clone(),
            hosts: server.hosts.clone(),
        })
        .collect();
    (wanted.allow.clone(), servers)
}

/// Whether the daemon can change the file `settings` came from.
pub(crate) const fn editable(settings: &NetworkSettings) -> bool {
    settings.file.is_some() && settings.read_only.is_none() && settings.problem.is_none()
}

#[cfg(test)]
mod tests;
