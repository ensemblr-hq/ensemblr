//! Binding the listener per `ListenSetting`, retrying a taken port, and this
//! Machine's own entry's addresses (ADR 0190, 0195).
//!
//! `All` is one dual-stack socket on `[::]` with `IPV6_V6ONLY` off, so IPv4
//! arrives on it too, or `0.0.0.0` where IPv6 is off. `Addresses` binds each
//! address. `Off` binds nothing. A bind that fails (the port is taken) is
//! kept in words for `FleetView::listen_problem` and tried again every 30
//! seconds.

use std::io;
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr};
use std::sync::Arc;
use std::time::Duration;

use ensemblr_core::fleet::{Listen, ListenSetting};
use tokio::net::{TcpListener, TcpSocket};
use tokio::task::JoinHandle;
use tokio::time::{MissedTickBehavior, interval};

use super::{Fleet, accept, requests};
use crate::shared::Shared;
use crate::state::lock;

/// How often a taken port is tried again.
const RETRY: Duration = Duration::from_secs(30);

/// How often this Machine's own addresses are read again (ADR 0195, D7).
const ADDRESSES: Duration = Duration::from_secs(60);

/// What listens now.
#[derive(Debug, Default)]
pub(super) struct Listeners {
    tasks: Vec<JoinHandle<()>>,
    stopping: bool,
    /// Where they are bound.
    pub(super) bound: Vec<SocketAddr>,
    /// Why something isn't, while it isn't.
    pub(super) problem: Option<String>,
}

/// Ends every accept loop and waits for each, so the ports are free to bind
/// again before this returns. Permanent shutdown prevents any new binding.
pub(super) async fn stop(fleet: &Fleet, shutdown: bool) {
    let tasks = {
        let mut held = lock(&fleet.listeners);
        held.stopping |= shutdown;
        held.bound.clear();
        held.problem = None;
        std::mem::take(&mut held.tasks)
    };
    for task in &tasks {
        task.abort();
    }
    for task in tasks {
        let _ended = task.await;
    }
}

/// Binds again per the setting, for a Machine that holds its key; for one
/// that doesn't it only stops. Call it under the Fleet's change lock.
pub(super) async fn rebind(shared: &Arc<Shared>) {
    let fleet = &shared.fleet;
    stop(fleet, false).await;
    let Some(secret) = fleet.secret() else {
        return;
    };
    let setting = fleet.setting();
    let mut held = lock(&fleet.listeners);
    if held.stopping {
        return;
    }
    let (listeners, problem) = bind(&setting, shared.config.product.fleet_port());
    if let Some(problem) = &problem {
        tracing::warn!(%problem, "the Fleet's listener isn't fully up");
    }
    held.bound = listeners
        .iter()
        .filter_map(|listener| listener.local_addr().ok())
        .collect();
    held.problem = problem;
    held.tasks = listeners
        .into_iter()
        .map(|listener| {
            tokio::spawn(accept::run(
                Arc::clone(shared),
                listener,
                Arc::clone(&secret),
            ))
        })
        .collect();
    for address in &held.bound {
        tracing::info!(%address, "listening for the Fleet");
    }
}

/// The sockets `setting` asks for, and why some couldn't be bound.
fn bind(setting: &ListenSetting, default_port: u16) -> (Vec<TcpListener>, Option<String>) {
    let port = setting.port.unwrap_or(default_port);
    match &setting.mode {
        Listen::Off => (Vec::new(), None),
        Listen::All => match all(port) {
            Ok(listener) => (vec![listener], None),
            Err(error) => (
                Vec::new(),
                Some(format!("couldn't listen on port {port}: {error}")),
            ),
        },
        Listen::Addresses(addresses) => {
            let mut port = port;
            let mut listeners = Vec::new();
            let mut problems = Vec::new();
            for ip in addresses {
                match one(SocketAddr::new(*ip, port)) {
                    Ok(listener) => {
                        // Port 0 asks for any: the rest follow the first.
                        if port == 0
                            && let Ok(bound) = listener.local_addr()
                        {
                            port = bound.port();
                        }
                        listeners.push(listener);
                    }
                    Err(error) => problems.push(format!("couldn't listen on {ip}:{port}: {error}")),
                }
            }
            let problem = (!problems.is_empty()).then(|| problems.join("; "));
            (listeners, problem)
        }
    }
}

/// `[::]:port` taking IPv4 too; `0.0.0.0:port` where IPv6 isn't there.
fn all(port: u16) -> io::Result<TcpListener> {
    match dual_stack(port) {
        Err(error) if error.kind() != io::ErrorKind::AddrInUse => {
            tracing::debug!(%error, "no dual-stack listener; trying IPv4 alone");
            one(SocketAddr::new(IpAddr::V4(Ipv4Addr::UNSPECIFIED), port))
        }
        result => result,
    }
}

fn dual_stack(port: u16) -> io::Result<TcpListener> {
    let socket = TcpSocket::new_v6()?;
    rustix::net::sockopt::set_ipv6_v6only(&socket, false).map_err(io::Error::from)?;
    socket.set_reuseaddr(true)?;
    socket.bind(SocketAddr::new(IpAddr::V6(Ipv6Addr::UNSPECIFIED), port))?;
    socket.listen(1024)
}

fn one(address: SocketAddr) -> io::Result<TcpListener> {
    let socket = if address.is_ipv4() {
        TcpSocket::new_v4()?
    } else {
        TcpSocket::new_v6()?
    };
    socket.set_reuseaddr(true)?;
    socket.bind(address)?;
    socket.listen(1024)
}

/// What this Machine's own entry says about its reach: the addresses it
/// listens on and its port, from the setting and what is bound. Returns
/// no addresses when nothing listens.
pub(super) fn reach(shared: &Shared) -> (Vec<IpAddr>, u16) {
    let fleet = &shared.fleet;
    let setting = fleet.setting();
    let bound = lock(&fleet.listeners).bound.clone();
    let port = bound.first().map_or_else(
        || setting.port.unwrap_or(shared.config.product.fleet_port()),
        SocketAddr::port,
    );
    let mut addresses = match setting.mode {
        Listen::Off => Vec::new(),
        Listen::Addresses(chosen) => bound_only(chosen, &bound),
        Listen::All if bound.is_empty() => Vec::new(),
        Listen::All => crate::environment::facts(shared)
            .addresses
            .into_iter()
            .filter(|address| !listed_out(address))
            .collect(),
    };
    addresses.sort();
    addresses.dedup();
    (addresses, port)
}

/// The chosen addresses some listener is bound to: one that failed to bind
/// isn't advertised.
fn bound_only(chosen: Vec<IpAddr>, bound: &[SocketAddr]) -> Vec<IpAddr> {
    chosen
        .into_iter()
        .filter(|address| bound.iter().any(|socket| socket.ip() == *address))
        .collect()
}

/// Whether an interface address stays out of the list: loopback and IPv6
/// link-local, which needs a scope the list can't carry.
fn listed_out(address: &IpAddr) -> bool {
    match address {
        IpAddr::V4(v4) => v4.is_loopback() || v4.is_unspecified(),
        IpAddr::V6(v6) => {
            v6.is_loopback() || v6.is_unspecified() || (v6.segments()[0] & 0xffc0) == 0xfe80
        }
    }
}

/// Which addresses are this Machine's own listeners now: what a member's entry
/// lists can be one too, as a container bridge's address is on both (ADR 0279).
pub(super) fn own(shared: &Shared) -> impl Fn(SocketAddr) -> bool + Send + use<> {
    let bound = lock(&shared.fleet.listeners).bound.clone();
    let local: Vec<IpAddr> = crate::environment::interfaces()
        .into_iter()
        .map(|(_, ip)| ip)
        .collect();
    move |address| reaches(&bound, &local, address)
}

/// Whether a connection to `address` lands on one of the listeners `bound`, on
/// a Machine whose interfaces have the addresses `local`. The port counts as
/// much as the address: loopback at another port can be a tunnel to a member.
fn reaches(bound: &[SocketAddr], local: &[IpAddr], address: SocketAddr) -> bool {
    let ip = address.ip().to_canonical();
    let here = ip.is_loopback() || ip.is_unspecified() || local.contains(&ip);
    bound.iter().any(|listener| {
        let any = listener.ip().is_unspecified() && (listener.is_ipv6() || ip.is_ipv4());
        listener.port() == address.port() && (listener.ip() == ip || any && here)
    })
}

/// Keeps a Machine's listener and its entry's addresses current: a taken port
/// is tried again every 30 s, the addresses are read again every 60 s.
pub(super) async fn maintain(shared: Arc<Shared>) {
    let mut retry = interval(RETRY);
    let mut addresses = interval(ADDRESSES);
    for ticks in [&mut retry, &mut addresses] {
        ticks.set_missed_tick_behavior(MissedTickBehavior::Delay);
        // The first tick is now: nothing to do yet.
        ticks.tick().await;
    }
    loop {
        tokio::select! {
            _ = retry.tick() => requests::retry(&shared).await,
            _ = addresses.tick() => requests::refresh(&shared).await,
        }
    }
}

#[cfg(test)]
mod tests {
    use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr};

    use ensemblr_core::fleet::{Listen, ListenSetting};

    use super::{bind, bound_only, listed_out, reaches};

    #[test]
    fn only_an_address_and_port_of_its_own_listener_reach_it() {
        let at = |address: &str| address.parse::<SocketAddr>().unwrap();
        let local = ["172.17.0.1".parse().unwrap()];
        let all = [at("[::]:4000")];
        for own in [
            "172.17.0.1:4000",
            "127.0.0.2:4000",
            "[::1]:4000",
            "0.0.0.0:4000",
        ] {
            assert!(reaches(&all, &local, at(own)), "{own}");
        }
        assert!(reaches(&all, &local, at("[::ffff:172.17.0.1]:4000")));
        for other in ["172.17.0.1:4001", "127.0.0.1:4001", "172.17.0.2:4000"] {
            assert!(!reaches(&all, &local, at(other)), "{other}");
        }
        assert!(!reaches(&[at("0.0.0.0:4000")], &local, at("[::1]:4000")));
        let chosen = [at("127.0.0.1:4000")];
        assert!(reaches(&chosen, &local, at("127.0.0.1:4000")));
        assert!(!reaches(&chosen, &local, at("172.17.0.1:4000")));
    }

    #[test]
    fn only_chosen_addresses_that_are_bound_are_advertised() {
        let a: IpAddr = "10.0.0.1".parse().unwrap();
        let b: IpAddr = "10.0.0.2".parse().unwrap();
        let bound = [SocketAddr::new(a, 4000)];
        assert_eq!(bound_only(vec![a, b], &bound), vec![a]);
    }

    #[tokio::test]
    async fn off_binds_nothing_and_a_chosen_address_binds_at_port_zero() {
        let (none, problem) = bind(
            &ListenSetting {
                mode: Listen::Off,
                port: None,
            },
            7363,
        );
        assert!(none.is_empty() && problem.is_none());

        let (bound, problem) = bind(
            &ListenSetting {
                mode: Listen::Addresses(vec![IpAddr::V4(Ipv4Addr::LOCALHOST)]),
                port: Some(0),
            },
            7363,
        );
        assert!(problem.is_none(), "{problem:?}");
        let address = bound[0].local_addr().unwrap();
        assert_eq!(address.ip(), IpAddr::V4(Ipv4Addr::LOCALHOST));
        assert_ne!(address.port(), 0);
    }

    #[tokio::test]
    async fn a_taken_port_is_a_problem_in_words_not_a_failure() {
        let taken = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = taken.local_addr().unwrap().port();
        let (bound, problem) = bind(
            &ListenSetting {
                mode: Listen::Addresses(vec![IpAddr::V4(Ipv4Addr::LOCALHOST)]),
                port: Some(port),
            },
            7363,
        );

        assert!(bound.is_empty());
        let problem = problem.unwrap();
        assert!(problem.contains(&format!("127.0.0.1:{port}")), "{problem}");
    }

    #[tokio::test]
    async fn all_listens_on_one_socket_that_takes_ipv4_and_ipv6() {
        let (bound, problem) = bind(
            &ListenSetting {
                mode: Listen::All,
                port: Some(0),
            },
            7363,
        );
        assert!(problem.is_none(), "{problem:?}");
        assert_eq!(bound.len(), 1);
        let port = bound[0].local_addr().unwrap().port();
        tokio::net::TcpStream::connect(SocketAddr::new(Ipv4Addr::LOCALHOST.into(), port))
            .await
            .unwrap();
    }

    #[test]
    fn loopback_and_link_local_addresses_stay_out_of_the_list() {
        assert!(listed_out(&IpAddr::V4(Ipv4Addr::LOCALHOST)));
        assert!(listed_out(&IpAddr::V6(Ipv6Addr::LOCALHOST)));
        assert!(listed_out(&"fe80::1".parse().unwrap()));
        assert!(!listed_out(&"192.168.1.20".parse().unwrap()));
        assert!(!listed_out(&"fd00::20".parse().unwrap()));
    }
}
