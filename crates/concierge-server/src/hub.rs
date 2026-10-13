//! Which push sockets each Machine has open, so the server can reach them.

use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, PoisonError};

use concierge_core::MachineId;
use concierge_sync::wire::Push;
use tokio::sync::{mpsc, watch};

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
    commands: mpsc::UnboundedSender<Command>,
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
    /// and leaves with [`Hub::leave`] under the id.
    pub(crate) fn join(&self, machine: MachineId) -> (u64, mpsc::UnboundedReceiver<Command>) {
        let id = self.next_id.fetch_add(1, Ordering::Relaxed);
        let (commands, receiver) = mpsc::unbounded_channel();
        self.sockets
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .entry(machine)
            .or_default()
            .push(Socket { id, commands });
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
            // A socket that already closed has nobody left to tell.
            let _ = socket.commands.send(Command::SignedOut);
        }
    }

    /// Pushes `message` down every open socket of each of `machines`. A
    /// Machine with no socket open hears of it when it next asks.
    pub(crate) fn push(&self, machines: &[MachineId], message: &Push) {
        let Ok(text) = serde_json::to_string(message) else {
            return;
        };
        let text: Arc<str> = text.into();
        let sockets = self.sockets.lock().unwrap_or_else(PoisonError::into_inner);
        for open in machines.iter().filter_map(|machine| sockets.get(machine)) {
            for socket in open {
                // A socket that already closed has nobody left to tell.
                let _ = socket.commands.send(Command::Push(Arc::clone(&text)));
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
    use concierge_core::MachineId;
    use uuid::Uuid;

    use concierge_sync::wire::Push;

    use super::{Command, Hub};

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
    fn a_socket_that_left_hears_nothing() {
        let hub = Hub::default();
        let machine = MachineId::from_uuid(Uuid::from_u128(1));
        let (id, mut receiver) = hub.join(machine);
        hub.leave(machine, id);
        hub.sign_out(machine);
        assert!(receiver.try_recv().is_err());
    }
}
