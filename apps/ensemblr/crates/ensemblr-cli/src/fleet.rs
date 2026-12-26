//! `ensemblr fleet`: the Fleet of this Machine's Environment (ADR 0190,
//! 0195), for a headless Machine that has no app. It lists the members,
//! removes one, shows where this Environment listens and sets that and its
//! hostnames. Nothing joins from here: joining is "Add to my Fleet" in an app
//! connected to both Machines.

use std::fmt::Write as _;
use std::io::{self, Write as _};
use std::net::IpAddr;

use clap::{Args, Subcommand};
use ensemblr_base::same_name;
use ensemblr_client::Client;
use ensemblr_core::fleet::{FleetList, FleetMember, Listen, ListenSetting, MachineKey};

use crate::render::visible;
use crate::{CliError, json, out};

/// What `ensemblr fleet` does.
#[derive(Debug, Subcommand)]
pub(crate) enum FleetCommand {
    /// The members of this Machine's Fleet, then the removed keys.
    List {
        /// Print the Fleet's view as JSON.
        #[arg(long)]
        json: bool,
    },
    /// Remove a member by name or by the start of its fingerprint. Removing
    /// this Machine is leaving the Fleet.
    Remove {
        /// A member's name, or the start of its fingerprint.
        member: String,
        /// Don't ask first.
        #[arg(long, short = 'y')]
        yes: bool,
    },
    /// Where this Environment listens, and what it reports to the Fleet.
    Addresses {
        /// Print the Fleet's view as JSON.
        #[arg(long)]
        json: bool,
    },
    /// Set where this Environment listens: `all`, `off` or addresses.
    Listen(ListenArgs),
    /// Hostnames other members may use to reach this Machine.
    Hostname {
        #[command(subcommand)]
        command: HostnameCommand,
    },
}

/// `ensemblr fleet listen`.
#[derive(Debug, Args)]
pub(crate) struct ListenArgs {
    /// `all`, `off`, or one or more IP addresses.
    #[arg(required = true)]
    to: Vec<String>,
    /// The TCP port; none keeps this Channel's default.
    #[arg(long)]
    port: Option<u16>,
}

/// `ensemblr fleet hostname`.
#[derive(Debug, Subcommand)]
pub(crate) enum HostnameCommand {
    /// Add a hostname.
    Add {
        /// The name.
        host: String,
    },
    /// Remove a hostname.
    Remove {
        /// The name.
        host: String,
    },
}

/// Runs `command` against the daemon.
pub(crate) async fn run(client: &Client, command: FleetCommand) -> Result<(), CliError> {
    match command {
        FleetCommand::List { json: true } | FleetCommand::Addresses { json: true } => {
            out(&json::pretty(&client.fleet_view().await?)?)
        }
        FleetCommand::List { json: false } => list(client).await,
        FleetCommand::Remove { member, yes } => remove(client, &member, yes).await,
        FleetCommand::Addresses { json: false } => addresses(client).await,
        FleetCommand::Listen(args) => listen(client, args).await,
        FleetCommand::Hostname { command } => hostname(client, command).await,
    }
}

async fn list(client: &Client) -> Result<(), CliError> {
    let view = client.fleet_view().await?;
    let Some(me) = &view.me else {
        return out("This Machine isn't in a Fleet. Add it from an app that reaches both.\n");
    };
    out(&render_list(&view.list, me.key))
}

fn render_list(list: &FleetList, me: MachineKey) -> String {
    let mut text = String::new();
    for member in list.members.values() {
        let added_by = if member.added_by == member.key {
            "itself".to_owned()
        } else {
            list.members
                .get(&member.added_by)
                .map_or_else(|| member.added_by.fingerprint(), |by| visible(&by.name))
        };
        let _ = writeln!(
            text,
            "{}  {}  added by {added_by}{}",
            visible(&member.name),
            member.key.fingerprint(),
            if member.key == me {
                "  (this Machine)"
            } else {
                ""
            },
        );
        let _ = writeln!(text, "  {}", reach(member));
    }
    if !list.removed.is_empty() {
        text.push_str("Removed:\n");
        for removal in list.removed.values() {
            let _ = writeln!(
                text,
                "  {}  removed by {}",
                removal.key.fingerprint(),
                removal.removed_by.fingerprint()
            );
        }
    }
    text
}

fn reach(member: &FleetMember) -> String {
    format!(
        "addresses {}  hostnames {}  port {}",
        join_or_none(member.addresses.iter().map(ToString::to_string)),
        join_or_none(member.hostnames.iter().map(|host| visible(host))),
        member.port
    )
}

fn join_or_none(items: impl Iterator<Item = String>) -> String {
    let items: Vec<String> = items.collect();
    if items.is_empty() {
        "none".to_owned()
    } else {
        items.join(", ")
    }
}

/// The member `text` names: its whole fingerprint or key, a name, or the
/// start of a fingerprint or key. A whole fingerprint comes first: a peer
/// names itself, so its name can be another member's fingerprint.
pub(crate) fn find(list: &FleetList, text: &str) -> Result<MachineKey, CliError> {
    let wanted = text.trim();
    let compact = |text: &str| -> String {
        text.chars()
            .filter(|c| !c.is_whitespace())
            .collect::<String>()
            .to_ascii_lowercase()
    };
    let prefix = compact(wanted);
    let members = || list.members.values();
    let whole: Vec<&FleetMember> = members()
        .filter(|member| {
            member.key.to_hex() == prefix || compact(&member.key.fingerprint()) == prefix
        })
        .collect();
    let named: Vec<&FleetMember> = members()
        .filter(|member| same_name(&member.name, wanted))
        .collect();
    let matches = if !whole.is_empty() {
        whole
    } else if named.is_empty() && !prefix.is_empty() {
        members()
            .filter(|member| member.key.to_hex().starts_with(&prefix))
            .collect()
    } else {
        named
    };
    match matches.as_slice() {
        [one] => Ok(one.key),
        [] => Err(CliError::Usage(format!(
            "no member is named or starts with `{wanted}`; `ensemblr fleet list` shows them"
        ))),
        many => {
            let mut message = format!("`{wanted}` matches more than one member:");
            for member in many {
                let _ = write!(
                    message,
                    "\n  {}  {}",
                    visible(&member.name),
                    member.key.fingerprint()
                );
            }
            Err(CliError::Usage(message))
        }
    }
}

async fn remove(client: &Client, member: &str, yes: bool) -> Result<(), CliError> {
    let view = client.fleet_view().await?;
    let key = find(&view.list, member)?;
    let leaving = view.me.as_ref().is_some_and(|me| me.key == key);
    let name = view
        .list
        .members
        .get(&key)
        .map_or_else(|| key.fingerprint(), |found| visible(&found.name));
    if !yes && !confirmed(&name, leaving)? {
        return out("Nothing removed.\n");
    }
    client.fleet_remove(key).await?;
    out(&if leaving {
        "This Machine left the Fleet.\n".to_owned()
    } else {
        format!("Removed {name} from the Fleet.\n")
    })
}

fn confirmed(name: &str, leaving: bool) -> Result<bool, CliError> {
    let what = if leaving {
        format!("Leave the Fleet (remove {name}, this Machine)")
    } else {
        format!("Remove {name} from the Fleet")
    };
    ask(&format!("{what}?"))
}

/// Asks `question` on the error output and reads a line: whether it says yes.
///
/// # Errors
///
/// [`CliError::Input`] when the terminal can't be written or read.
pub(crate) fn ask(question: &str) -> Result<bool, CliError> {
    eprint!("{question} [y/N] ");
    io::stderr().flush().map_err(CliError::Input)?;
    let mut answer = String::new();
    io::stdin()
        .read_line(&mut answer)
        .map_err(CliError::Input)?;
    Ok(matches!(answer.trim(), "y" | "Y" | "yes"))
}

async fn addresses(client: &Client) -> Result<(), CliError> {
    let view = client.fleet_view().await?;
    let mut text = String::new();
    let _ = writeln!(text, "Listens: {}", describe(&view.setting));
    if view.listening.is_empty() {
        text.push_str("Bound: nowhere\n");
    } else {
        let _ = writeln!(
            text,
            "Bound: {}",
            join_or_none(view.listening.iter().map(ToString::to_string))
        );
    }
    match &view.me {
        Some(me) => {
            let _ = writeln!(text, "Reports: {}", reach(me));
        }
        None => text.push_str("Reports: nothing, this Machine isn't in a Fleet\n"),
    }
    if let Some(problem) = &view.listen_problem {
        let _ = writeln!(text, "Problem: {}", visible(problem));
    }
    out(&text)
}

fn describe(setting: &ListenSetting) -> String {
    let port = setting.port.map_or_else(
        || "the default port".to_owned(),
        |port| format!("port {port}"),
    );
    match &setting.mode {
        Listen::All => format!("on every interface, {port}"),
        Listen::Off => "nowhere".to_owned(),
        Listen::Addresses(addresses) => format!(
            "on {}, {port}",
            join_or_none(addresses.iter().map(ToString::to_string))
        ),
    }
}

fn parse_mode(to: &[String]) -> Result<Listen, CliError> {
    match to {
        [one] if one.eq_ignore_ascii_case("all") => Ok(Listen::All),
        [one] if one.eq_ignore_ascii_case("off") => Ok(Listen::Off),
        addresses => addresses
            .iter()
            .map(|text| {
                text.parse::<IpAddr>().map_err(|_| {
                    CliError::Usage(format!("`{text}` isn't `all`, `off` or an IP address"))
                })
            })
            .collect::<Result<Vec<_>, _>>()
            .map(Listen::Addresses),
    }
}

async fn listen(client: &Client, args: ListenArgs) -> Result<(), CliError> {
    let setting = ListenSetting {
        mode: parse_mode(&args.to)?,
        port: args.port,
    };
    let view = client.fleet_set_listen(setting).await?;
    out(&format!("Listens: {}\n", describe(&view.setting)))
}

/// Runs `fleet hostname add|remove` through `client` and prints what this
/// Machine's hostnames are afterwards.
///
/// # Errors
///
/// [`CliError::Usage`] outside a Fleet, or when `remove` names a hostname
/// this Machine doesn't have; otherwise what the daemon refuses.
async fn hostname(client: &Client, command: HostnameCommand) -> Result<(), CliError> {
    let view = client.fleet_view().await?;
    let Some(me) = view.me else {
        return Err(CliError::Usage(
            "this Machine isn't in a Fleet, so it has no hostnames to set".to_owned(),
        ));
    };
    let mut hostnames = me.hostnames;
    let said = match command {
        HostnameCommand::Add { host } => {
            if !hostnames.contains(&host) {
                hostnames.push(host.clone());
            }
            format!("Added {host}.")
        }
        HostnameCommand::Remove { host } => {
            if !hostnames.contains(&host) {
                return Err(CliError::Usage(format!(
                    "{host} isn't one of this Machine's hostnames: {}",
                    join_or_none(hostnames.into_iter())
                )));
            }
            hostnames.retain(|existing| *existing != host);
            format!("Removed {host}.")
        }
    };
    let view = client.fleet_set_hostnames(hostnames).await?;
    let now = view
        .me
        .map_or_else(String::new, |me| join_or_none(me.hostnames.into_iter()));
    out(&format!("{said} Hostnames: {now}\n"))
}

#[cfg(test)]
mod tests {
    use std::net::IpAddr;

    use ensemblr_core::EnvironmentId;

    use super::*;

    fn member(byte: u8, name: &str) -> FleetMember {
        FleetMember {
            key: MachineKey([byte; 32]),
            environment: "0192f2a0-7c1e-7d3a-9b4e-1f2a3b4c5d6e"
                .parse::<EnvironmentId>()
                .unwrap(),
            name: name.to_owned(),
            added_by: MachineKey([byte; 32]),
            revision: 1,
            addresses: vec!["10.0.0.5".parse::<IpAddr>().unwrap()],
            hostnames: Vec::new(),
            port: 7733,
        }
    }

    fn list() -> FleetList {
        let mut list = FleetList::default();
        for member in [member(0xaa, "laptop"), member(0xab, "mini")] {
            list.members.insert(member.key, member);
        }
        list
    }

    #[test]
    fn a_member_is_found_by_name_or_fingerprint_start() {
        let list = list();

        assert_eq!(find(&list, "Mini").unwrap(), MachineKey([0xab; 32]));
        assert_eq!(find(&list, "abab").unwrap(), MachineKey([0xab; 32]));
        assert_eq!(find(&list, "abab abab").unwrap(), MachineKey([0xab; 32]));
    }

    #[test]
    fn a_members_name_matches_in_any_case_outside_ascii() {
        let mut list = list();
        let peer = member(0xcc, "Küche");
        list.members.insert(peer.key, peer);

        assert_eq!(find(&list, "KÜCHE").unwrap(), MachineKey([0xcc; 32]));
    }

    #[test]
    fn a_whole_fingerprint_wins_over_a_peer_named_after_it() {
        let mut list = list();
        let impostor = member(0xcc, "abab abab abab abab");
        list.members.insert(impostor.key, impostor);

        assert_eq!(
            find(&list, "abab abab abab abab").unwrap(),
            MachineKey([0xab; 32])
        );
        assert_eq!(find(&list, "abab").unwrap(), MachineKey([0xab; 32]));
    }

    #[test]
    fn a_peers_name_is_listed_with_its_escape_made_visible() {
        let mut list = FleetList::default();
        let peer = member(0xcc, "evil\u{1b}[2Jbox");
        list.members.insert(peer.key, peer);

        assert!(!render_list(&list, MachineKey([0xaa; 32])).contains('\u{1b}'));
    }

    #[test]
    fn an_ambiguous_prefix_names_the_matches() {
        let error = find(&list(), "a").unwrap_err().to_string();

        assert!(
            error.contains("laptop") && error.contains("mini"),
            "{error}"
        );
    }

    #[test]
    fn nothing_matching_is_a_usage_error() {
        assert!(find(&list(), "server").is_err());
    }

    #[test]
    fn listen_words_and_addresses_parse() {
        let words =
            |text: &[&str]| parse_mode(&text.iter().map(|t| (*t).to_owned()).collect::<Vec<_>>());

        assert_eq!(words(&["all"]).unwrap(), Listen::All);
        assert_eq!(words(&["OFF"]).unwrap(), Listen::Off);
        assert_eq!(
            words(&["10.0.0.5", "::1"]).unwrap(),
            Listen::Addresses(vec!["10.0.0.5".parse().unwrap(), "::1".parse().unwrap()])
        );
        assert!(words(&["10.0.0.5", "all"]).is_err());
    }

    #[test]
    fn the_list_marks_this_machine_and_shows_reach() {
        let text = render_list(&list(), MachineKey([0xaa; 32]));

        assert!(text.contains("laptop  aaaa aaaa aaaa aaaa  added by itself  (this Machine)"));
        assert!(text.contains("addresses 10.0.0.5  hostnames none  port 7733"));
        assert!(!text.contains("Removed"));
    }
}
