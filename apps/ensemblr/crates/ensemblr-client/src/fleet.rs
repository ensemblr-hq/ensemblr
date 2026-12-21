//! The Fleet through a [`Client`] (ADR 0190, 0195): one method for each
//! [`FleetRequest`], and the steps that span two Environments. Daemons never
//! talk to each other for the user (ADR 0189), so "Add to my Fleet" is the
//! app's, with a client for each side.

use ensemblr_protocol::{
    FleetList, FleetMember, FleetRequest, FleetResponse, FleetView, ListenSetting, MachineKey,
    Request, Response,
};

use crate::client::Client;
use crate::error::ClientError;

impl Client {
    async fn fleet_answer(&self, request: FleetRequest) -> Result<FleetResponse, ClientError> {
        match self.request(Request::Fleet(request)).await? {
            Response::Fleet(answer) => Ok(answer),
            _ => Err(ClientError::Unexpected),
        }
    }

    async fn fleet_view_of(&self, request: FleetRequest) -> Result<FleetView, ClientError> {
        match self.fleet_answer(request).await? {
            FleetResponse::View(view) => Ok(view),
            _ => Err(ClientError::Unexpected),
        }
    }

    /// This Environment's view of its Fleet: its own entry, the list, where
    /// it listens and the setting.
    ///
    /// # Errors
    ///
    /// A [`ClientError`] when the daemon can't be reached or refuses.
    pub async fn fleet_view(&self) -> Result<FleetView, ClientError> {
        self.fleet_view_of(FleetRequest::View).await
    }

    /// Makes this Machine's key if it has none, adds its entry and starts
    /// listening; answers its own entry. Joining twice changes nothing.
    ///
    /// # Errors
    ///
    /// A [`ClientError`] when the daemon can't be reached or refuses
    /// (`fleet` with `keyring`, for one).
    pub async fn fleet_join(&self) -> Result<FleetMember, ClientError> {
        match self.fleet_answer(FleetRequest::Join).await? {
            FleetResponse::Joined(member) => Ok(member),
            _ => Err(ClientError::Unexpected),
        }
    }

    /// Merges `list` into this Environment's; the daemon passes the result
    /// on when it changed and answers it.
    ///
    /// # Errors
    ///
    /// A [`ClientError`] when the daemon can't be reached or refuses
    /// (`fleet` with `not_joined`, for one).
    pub async fn fleet_merge(&self, list: FleetList) -> Result<FleetView, ClientError> {
        self.fleet_view_of(FleetRequest::Merge { list }).await
    }

    /// Removes `key` from this Environment's Fleet. Removing its own key is
    /// leaving.
    ///
    /// # Errors
    ///
    /// A [`ClientError`] when the daemon can't be reached or refuses
    /// (`fleet` with `unknown_member`, for one).
    pub async fn fleet_remove(&self, key: MachineKey) -> Result<FleetView, ClientError> {
        self.fleet_view_of(FleetRequest::Remove { key }).await
    }

    /// Sets where this Environment listens.
    ///
    /// # Errors
    ///
    /// A [`ClientError`] when the daemon can't be reached or refuses.
    pub async fn fleet_set_listen(&self, setting: ListenSetting) -> Result<FleetView, ClientError> {
        self.fleet_view_of(FleetRequest::SetListen { setting })
            .await
    }

    /// Sets this Environment's own hand-added hostnames.
    ///
    /// # Errors
    ///
    /// A [`ClientError`] when the daemon can't be reached or refuses
    /// (`fleet` with `bad_hostname`, for one).
    pub async fn fleet_set_hostnames(
        &self,
        hostnames: Vec<String>,
    ) -> Result<FleetView, ClientError> {
        self.fleet_view_of(FleetRequest::SetHostnames { hostnames })
            .await
    }
}

/// "Add to my Fleet": both Environments join, and each merges the other's
/// list. Answers `other`'s entry.
///
/// # Errors
///
/// A [`ClientError`] when either Environment can't be reached or refuses.
pub async fn join(own: &Client, other: &Client) -> Result<FleetMember, ClientError> {
    let own_entry = own.fleet_join().await?;
    let other_entry = other.fleet_join().await?;
    // Read after both joined, so each list holds its own Machine's entry.
    let own_view = own.fleet_view().await?;
    let other_view = other.fleet_view().await?;
    own.fleet_merge(other_view.list).await?;
    other.fleet_merge(own_view.list).await?;
    tracing::debug!(own = %own_entry.name, other = %other_entry.name, "joined");
    Ok(other_entry)
}

/// What an app does on each connection to a joined Environment: merge both
/// ways. Answers the merged list.
///
/// # Errors
///
/// A [`ClientError`] when either Environment can't be reached or refuses.
pub async fn compare(own: &Client, other: &Client) -> Result<FleetList, ClientError> {
    let own_view = own.fleet_view().await?;
    let other_view = other.fleet_view().await?;
    let merged = own.fleet_merge(other_view.list).await?;
    other.fleet_merge(own_view.list).await?;
    Ok(merged.list)
}

/// Removes `key` on every client given: the first success is enough, the
/// rest hurry it along. Answers the list after the removal.
///
/// # Errors
///
/// The last [`ClientError`] when every client fails.
pub async fn remove(clients: &[&Client], key: MachineKey) -> Result<FleetList, ClientError> {
    let mut answer = None;
    let mut last_error = None;
    for client in clients {
        match client.fleet_remove(key).await {
            Ok(view) => {
                answer.get_or_insert(view.list);
            }
            Err(error) => {
                tracing::debug!(%error, route = %client.route(), "fleet removal failed here");
                last_error = Some(error);
            }
        }
    }
    answer.ok_or_else(|| last_error.unwrap_or(ClientError::Unexpected))
}

#[cfg(test)]
mod tests {
    use std::net::IpAddr;
    use std::sync::Arc;

    use ensemblr_core::EnvironmentId;
    use ensemblr_protocol::frame::{read_message, write_message};
    use ensemblr_protocol::handshake::{Hello, HelloReply};
    use ensemblr_protocol::{
        ClientFrame, Failure, FleetFailure, ListenSetting, Outcome, PROTOCOL_VERSION, ServerFrame,
    };
    use tokio::io::{DuplexStream, ReadHalf, WriteHalf, split};
    use tokio::sync::{Mutex, mpsc};

    use super::*;
    use crate::dial::{Dial, Dialing, Reader, Writer};

    /// The Fleet half of a daemon: one list, one entry of its own.
    struct Fake {
        me: Option<FleetMember>,
        list: FleetList,
        mine: FleetMember,
        seen: Vec<FleetRequest>,
    }

    type Shared = Arc<Mutex<Fake>>;

    fn entry(byte: u8, name: &str) -> FleetMember {
        FleetMember {
            key: MachineKey([byte; 32]),
            environment: "0192f2a0-7c1e-7d3a-9b4e-1f2a3b4c5d6e"
                .parse::<EnvironmentId>()
                .unwrap(),
            name: name.to_owned(),
            added_by: MachineKey([byte; 32]),
            revision: 1,
            addresses: vec!["10.0.0.1".parse::<IpAddr>().unwrap()],
            hostnames: Vec::new(),
            port: 7733,
        }
    }

    fn view(fake: &Fake) -> FleetView {
        FleetView {
            me: fake.me.clone(),
            list: fake.list.clone(),
            listening: Vec::new(),
            setting: ListenSetting::default(),
            listen_problem: None,
        }
    }

    fn answer(fake: &mut Fake, request: FleetRequest) -> Outcome {
        fake.seen.push(request.clone());
        match request {
            FleetRequest::View => Outcome::Ok(Response::Fleet(FleetResponse::View(view(fake)))),
            FleetRequest::Join => {
                fake.me = Some(fake.mine.clone());
                fake.list.members.insert(fake.mine.key, fake.mine.clone());
                Outcome::Ok(Response::Fleet(FleetResponse::Joined(fake.mine.clone())))
            }
            FleetRequest::Merge { list } if fake.me.is_some() => {
                fake.list.members.extend(list.members);
                Outcome::Ok(Response::Fleet(FleetResponse::View(view(fake))))
            }
            FleetRequest::Remove { key } if fake.list.members.contains_key(&key) => {
                fake.list.members.remove(&key);
                Outcome::Ok(Response::Fleet(FleetResponse::View(view(fake))))
            }
            FleetRequest::Remove { key } => {
                Outcome::Err(Failure::Fleet(FleetFailure::UnknownMember { key }))
            }
            FleetRequest::Merge { .. } => Outcome::Err(Failure::Fleet(FleetFailure::NotJoined)),
            FleetRequest::SetListen { .. } | FleetRequest::SetHostnames { .. } => {
                Outcome::Ok(Response::Fleet(FleetResponse::View(view(fake))))
            }
            FleetRequest::Exchange { .. } | FleetRequest::Give { .. } => {
                Outcome::Err(Failure::Unsupported)
            }
        }
    }

    async fn serve(mut stream: DuplexStream, fake: Shared) {
        let _hello: Option<Hello> = read_message(&mut stream).await.unwrap();
        let welcome = HelloReply::Welcome {
            protocol: PROTOCOL_VERSION,
            daemon: "test".to_owned(),
            cutover_review_pending: false,
        };
        write_message(&mut stream, &welcome).await.unwrap();
        while let Some(frame) = read_message::<ClientFrame, _>(&mut stream)
            .await
            .unwrap_or(None)
        {
            let outcome = match frame.request {
                Request::Fleet(request) => answer(&mut *fake.lock().await, request),
                _ => Outcome::Ok(Response::Done),
            };
            let reply = ServerFrame::Response {
                id: frame.id,
                outcome,
            };
            if write_message(&mut stream, &reply).await.is_err() {
                return;
            }
        }
    }

    struct Route(mpsc::UnboundedSender<DuplexStream>);

    impl Dial for Route {
        fn dial(&self) -> Dialing<'_> {
            Box::pin(async move {
                let (near, far) = tokio::io::duplex(64 * 1024);
                self.0.send(far).unwrap();
                let (reader, writer): (ReadHalf<DuplexStream>, WriteHalf<DuplexStream>) =
                    split(near);
                Ok((Box::new(reader) as Reader, Box::new(writer) as Writer))
            })
        }

        fn describe(&self) -> String {
            "fake".to_owned()
        }
    }

    async fn environment(mine: FleetMember) -> (Client, Shared) {
        let fake = Arc::new(Mutex::new(Fake {
            me: None,
            list: FleetList::default(),
            mine,
            seen: Vec::new(),
        }));
        let (sender, mut incoming) = mpsc::unbounded_channel();
        let shared = fake.clone();
        tokio::spawn(async move {
            while let Some(stream) = incoming.recv().await {
                tokio::spawn(serve(stream, shared.clone()));
            }
        });
        let client = Client::dial(Arc::new(Route(sender)), "test").await.unwrap();
        (client, fake)
    }

    #[tokio::test]
    async fn joining_adds_each_machine_to_the_others_list() {
        let (own, own_fake) = environment(entry(1, "laptop")).await;
        let (other, other_fake) = environment(entry(2, "mini")).await;

        let found = join(&own, &other).await.unwrap();

        assert_eq!(found.name, "mini");
        for fake in [&own_fake, &other_fake] {
            let fake = fake.lock().await;
            assert_eq!(fake.list.members.len(), 2, "{:?}", fake.list);
        }
    }

    #[tokio::test]
    async fn joining_twice_changes_nothing() {
        let (own, own_fake) = environment(entry(1, "laptop")).await;
        let (other, _) = environment(entry(2, "mini")).await;

        join(&own, &other).await.unwrap();
        join(&own, &other).await.unwrap();

        assert_eq!(own_fake.lock().await.list.members.len(), 2);
    }

    #[tokio::test]
    async fn comparing_with_an_environment_that_hasnt_joined_is_refused() {
        let (own, _) = environment(entry(1, "laptop")).await;
        let (other, _) = environment(entry(2, "mini")).await;
        own.fleet_join().await.unwrap();

        let error = compare(&own, &other).await.unwrap_err();

        assert!(
            matches!(
                error,
                ClientError::Daemon(Failure::Fleet(FleetFailure::NotJoined))
            ),
            "{error:?}"
        );
    }

    #[tokio::test]
    async fn comparing_merges_both_ways_and_answers_the_merged_list() {
        let (own, own_fake) = environment(entry(1, "laptop")).await;
        let (other, other_fake) = environment(entry(2, "mini")).await;
        own.fleet_join().await.unwrap();
        other.fleet_join().await.unwrap();
        // A third Machine only the other side knows.
        other_fake
            .lock()
            .await
            .list
            .members
            .insert(MachineKey([3; 32]), entry(3, "server"));

        let merged = compare(&own, &other).await.unwrap();

        assert_eq!(merged.members.len(), 3);
        assert_eq!(own_fake.lock().await.list.members.len(), 3);
        assert_eq!(other_fake.lock().await.list.members.len(), 3);
    }

    #[tokio::test]
    async fn removing_takes_the_first_success_and_tells_the_rest() {
        let (own, own_fake) = environment(entry(1, "laptop")).await;
        let (other, other_fake) = environment(entry(2, "mini")).await;
        let key = MachineKey([9; 32]);
        for fake in [&own_fake, &other_fake] {
            fake.lock().await.list.members.insert(key, entry(9, "gone"));
        }

        let list = remove(&[&own, &other], key).await.unwrap();

        assert!(!list.members.contains_key(&key));
        assert!(!other_fake.lock().await.list.members.contains_key(&key));
    }

    #[tokio::test]
    async fn removing_succeeds_when_only_one_environment_knows_the_key() {
        let (own, _) = environment(entry(1, "laptop")).await;
        let (other, other_fake) = environment(entry(2, "mini")).await;
        let key = MachineKey([9; 32]);
        other_fake
            .lock()
            .await
            .list
            .members
            .insert(key, entry(9, "gone"));

        let list = remove(&[&own, &other], key).await.unwrap();

        assert!(!list.members.contains_key(&key));
    }

    #[tokio::test]
    async fn removing_fails_with_the_last_error_when_every_client_refuses() {
        let (own, _) = environment(entry(1, "laptop")).await;
        let key = MachineKey([9; 32]);

        let error = remove(&[&own], key).await.unwrap_err();

        assert!(
            matches!(
                error,
                ClientError::Daemon(Failure::Fleet(FleetFailure::UnknownMember { .. }))
            ),
            "{error:?}"
        );
    }

    #[tokio::test]
    async fn the_settings_requests_reach_the_daemon_as_written() {
        let (own, fake) = environment(entry(1, "laptop")).await;

        own.fleet_set_hostnames(vec!["a.example".to_owned()])
            .await
            .unwrap();
        own.fleet_set_listen(ListenSetting::default())
            .await
            .unwrap();

        let seen = fake.lock().await.seen.clone();
        assert_eq!(
            seen,
            vec![
                FleetRequest::SetHostnames {
                    hostnames: vec!["a.example".to_owned()]
                },
                FleetRequest::SetListen {
                    setting: ListenSetting::default()
                },
            ]
        );
    }
}
