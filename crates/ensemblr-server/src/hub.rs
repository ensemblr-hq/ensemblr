//! Which push sockets each Machine has open, so the server can reach them.

use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, PoisonError};

use ensemblr_base::MachineId;
use ensemblr_sync::wire::Push;
use tokio::sync::{mpsc, watch};

/// The most push sockets one Machine keeps open. A daemon needs one; a
/// few more cover a restart whose old socket hasn't closed yet. Joining
/// past it drops the oldest.
pub(crate) const MAX_SOCKETS_PER_MACHINE: usize = 4;
/// How many messages wait for one socket. A push only says "go ask", so a
/// socket this far behind loses nothing its Machine won't pull when it
/// connects again: it is dropped.
pub(crate) const QUEUE: usize = 64;

/// What the hub tells a socket.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Command {
    /// Its Machine was signed out: push that, then close.
    SignedOut,
    /// Send this message, already JSON, down the socket. One copy is shared
    /// by every socket it goes to.
    Push(Arc<str>),
}

/// One open socket, as the hub knows it.
#[derive(Debug)]
struct Socket {
    id: u64,
    commands: mpsc::Sender<Command>,
}

/// Every open push socket, by Machine, and the signal that the server is
/// stopping.
#[derive(Debug)]
pub(crate) struct Hub {
    sockets: Mutex<HashMap<MachineId, Vec<Socket>>>,
    next_id: AtomicU64,
    stopping: watch::Sender<bool>,
}

impl Default for Hub {
    fn default() -> Self {
        Self {
            sockets: Mutex::default(),
            next_id: AtomicU64::new(0),
            stopping: watch::Sender::new(false),
        }
    }
}

impl Hub {
    /// Adds a socket for `machine`. It hears its commands on the receiver
    /// and leaves with [`Hub::leave`] under the id. A socket the hub drops,
    /// the oldest past [`MAX_SOCKETS_PER_MACHINE`] or one whose queue
    /// filled, finds its receiver closed.
    pub(crate) fn join(&self, machine: MachineId) -> (u64, mpsc::Receiver<Command>) {
        let id = self.next_id.fetch_add(1, Ordering::Relaxed);
        let (commands, receiver) = mpsc::channel(QUEUE);
        let mut sockets = self.sockets.lock().unwrap_or_else(PoisonError::into_inner);
        let open = sockets.entry(machine).or_default();
        if open.len() >= MAX_SOCKETS_PER_MACHINE {
            open.remove(0);
        }
        open.push(Socket { id, commands });
        (id, receiver)
    }

    /// Removes the socket `id` of `machine`.
    pub(crate) fn leave(&self, machine: MachineId, id: u64) {
        let mut sockets = self.sockets.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(open) = sockets.get_mut(&machine) {
            open.retain(|socket| socket.id != id);
            if open.is_empty() {
                sockets.remove(&machine);
            }
        }
    }

    /// Tells every socket of `machine` that it was signed out.
    pub(crate) fn sign_out(&self, machine: MachineId) {
        let open = self
            .sockets
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .remove(&machine)
            .unwrap_or_default();
        for socket in open {
            // A socket that already closed has nobody left to tell, and one
            // too far behind to hear it ends anyway as its sender drops.
            let _ = socket.commands.try_send(Command::SignedOut);
        }
    }

    /// Pushes `message` down every open socket of each of `machines`. A
    /// Machine with no socket open hears of it when it next asks, and so
    /// does one whose socket fell [`QUEUE`] messages behind: that socket is
    /// dropped.
    pub(crate) fn push(&self, machines: &[MachineId], message: &Push) {
        let Ok(text) = serde_json::to_string(message) else {
            return;
        };
        let text: Arc<str> = text.into();
        let mut sockets = self.sockets.lock().unwrap_or_else(PoisonError::into_inner);
        for machine in machines {
            let Some(open) = sockets.get_mut(machine) else {
                continue;
            };
            open.retain(|socket| {
                socket
                    .commands
                    .try_send(Command::Push(Arc::clone(&text)))
                    .is_ok()
            });
            if open.is_empty() {
                sockets.remove(machine);
            }
        }
    }

    /// A receiver that changes to `true` when the server stops.
    pub(crate) fn stopping(&self) -> watch::Receiver<bool> {
        self.stopping.subscribe()
    }

    /// Tells every socket the server is stopping.
    pub(crate) fn stop(&self) {
        self.stopping.send_replace(true);
    }
}

#[cfg(test)]
mod tests {
    use ensemblr_base::MachineId;
    use uuid::Uuid;

    use ensemblr_sync::wire::Push;

    use super::{Command, Hub, MAX_SOCKETS_PER_MACHINE, QUEUE};

    #[test]
    fn signing_out_reaches_every_socket_of_that_machine_only() {
        let hub = Hub::default();
        let ada = MachineId::from_uuid(Uuid::from_u128(1));
        let bob = MachineId::from_uuid(Uuid::from_u128(2));
        let (_, mut first) = hub.join(ada);
        let (_, mut second) = hub.join(ada);
        let (_, mut other) = hub.join(bob);
        hub.sign_out(ada);
        assert_eq!(first.try_recv(), Ok(Command::SignedOut));
        assert_eq!(second.try_recv(), Ok(Command::SignedOut));
        assert!(other.try_recv().is_err());
    }

    #[test]
    fn a_push_reaches_the_sockets_of_the_machines_named_and_no_others() {
        let hub = Hub::default();
        let ada = MachineId::from_uuid(Uuid::from_u128(1));
        let bob = MachineId::from_uuid(Uuid::from_u128(2));
        let cy = MachineId::from_uuid(Uuid::from_u128(3));
        let (_, mut first) = hub.join(ada);
        let (_, mut second) = hub.join(bob);
        let (_, mut third) = hub.join(cy);
        hub.push(&[ada, bob], &Push::Events);
        let events = Command::Push(r#"{"type":"events"}"#.into());
        assert_eq!(first.try_recv(), Ok(events.clone()));
        assert_eq!(second.try_recv(), Ok(events));
        assert!(third.try_recv().is_err());
    }

    #[test]
    fn a_socket_that_falls_a_queue_behind_is_dropped_and_its_receiver_ends() {
        let hub = Hub::default();
        let machine = MachineId::from_uuid(Uuid::from_u128(1));
        let (_, mut stuck) = hub.join(machine);
        for _ in 0..10_000 {
            hub.push(&[machine], &Push::Events);
        }
        let mut waiting = 0;
        while let Ok(command) = stuck.try_recv() {
            assert!(matches!(command, Command::Push(_)));
            waiting += 1;
        }
        assert_eq!(waiting, QUEUE, "no more than a queue waits");
        assert!(stuck.is_closed(), "the hub let go of the socket");
        // A socket that joins after is heard as usual.
        let (_, mut fresh) = hub.join(machine);
        hub.push(&[machine], &Push::Events);
        assert!(fresh.try_recv().is_ok());
    }

    #[test]
    fn a_machine_keeps_its_newest_sockets_and_the_oldest_past_the_cap_is_dropped() {
        let hub = Hub::default();
        let machine = MachineId::from_uuid(Uuid::from_u128(1));
        let mut receivers: Vec<_> = (0..=MAX_SOCKETS_PER_MACHINE)
            .map(|_| hub.join(machine).1)
            .collect();
        assert!(receivers[0].is_closed(), "the oldest was dropped");
        hub.push(&[machine], &Push::Events);
        for receiver in &mut receivers[1..] {
            assert!(receiver.try_recv().is_ok());
        }
    }

    #[test]
    fn a_socket_that_left_hears_nothing() {
        let hub = Hub::default();
        let machine = MachineId::from_uuid(Uuid::from_u128(1));
        let (id, mut receiver) = hub.join(machine);
        hub.leave(machine, id);
        hub.sign_out(machine);
        assert!(receiver.try_recv().is_err());
    }
}
