//! The integrations feed the app follows, and the once-ever marker of a
//! notice said after its first sync.

use ensemblr_client::Client;
use ensemblr_client::integrations::{IntegrationsEvent, IntegrationsInfo, IntegrationsNotice};
use ensemblr_core::WorkspaceId;
use ensemblr_core::integrations::LinearIssueId;
use tokio::sync::mpsc::UnboundedSender;

#[derive(Debug)]
pub(super) enum IntegrationFeed {
    Info(IntegrationsInfo),
    /// Linear's cache changed; these issues were written through Ensemblr.
    LinearChanged(Vec<LinearIssueId>),
    Notice {
        workspace: Option<WorkspaceId>,
        notice: IntegrationsNotice,
    },
}

/// Creates `marker`, and returns whether this call did: `true` once per
/// installation. A marker that can't be written counts as claimed, so the
/// notice never repeats at every update.
pub(in crate::state) fn claim_notice(marker: &std::path::Path) -> bool {
    let folder = marker.parent().map_or(Ok(()), std::fs::create_dir_all);
    let claimed = folder.and_then(|()| std::fs::File::create_new(marker));
    match claimed {
        Ok(_) => true,
        Err(error) => {
            if error.kind() != std::io::ErrorKind::AlreadyExists {
                tracing::warn!(%error, "couldn't remember a notice that shows once");
            }
            false
        }
    }
}

/// Follows the integrations feed on the I/O runtime, handing each change
/// and notice to `sender`, until the feed ends or nobody listens.
pub(super) async fn pump(client: Client, sender: UnboundedSender<IntegrationFeed>) {
    let Ok(mut feed) = client.subscribe_integrations().await else {
        return;
    };
    if sender
        .send(IntegrationFeed::Info(feed.info().clone()))
        .is_err()
    {
        return;
    }
    loop {
        let update = match feed.next().await {
            Ok(IntegrationsEvent::Changed(info) | IntegrationsEvent::Resubscribed(info)) => {
                IntegrationFeed::Info(info)
            }
            Ok(IntegrationsEvent::Notice { workspace, notice }) => {
                IntegrationFeed::Notice { workspace, notice }
            }
            Ok(IntegrationsEvent::LinearChanged(written)) => {
                IntegrationFeed::LinearChanged(written)
            }
            Ok(IntegrationsEvent::Disconnected) => continue,
            Err(error) => {
                tracing::warn!(%error, "the integrations feed stopped");
                return;
            }
        };
        if sender.send(update).is_err() {
            return;
        }
    }
}

#[cfg(test)]
mod claim_tests {
    #[test]
    fn the_first_sync_notice_shows_once() {
        let folder = tempfile::tempdir().expect("a folder");
        let marker = folder.path().join("app").join("fleet-sharing-noticed");
        assert!(super::claim_notice(&marker));
        assert!(!super::claim_notice(&marker));
    }
}
