//! The Bridge token's operations (ADRs 0124, 0126 and 0220), which only it reaches (the
//! policy refuses them to every other token, and it every other op):
//! `listConciergeProjects` on the records, `mintConciergeToken` (scoped to
//! the Projects a Task links that Ensemblr has) and `releaseConciergeToken`
//! on the registry, and `takeConciergeMessages`, the long poll on the
//! mailbox, and `listSharedMemories` on the Shared memory (ADR 0318). The Bridge also renews short-lived Task tokens and grants
//! one-use settings permits.

use std::collections::HashSet;
use std::sync::Arc;

use ensemblr_bridge::ops::{
    EnsemblrProject, LIVE_TOKENS_MAX, MEMORIES_MAX, MEMORY_TEXTS_MAX, MintConciergeToken,
    SharedMemories, SharedMemory,
};
use ensemblr_control::args::bridge::Args;
use ensemblr_control::args::workspace;
use ensemblr_control::registry::Refused;
use ensemblr_control::{Code, Envelope, Op, OpArgs, Reply};
use ensemblr_core::ProjectId;
use ensemblr_core::memory::MemoryPlace;
use serde_json::json;

use super::take;
use crate::control::server;
use crate::shared::Shared;

/// Runs one of the Bridge's ops; the policy let only the Bridge call it.
pub(crate) async fn run(shared: &Arc<Shared>, args: Args) -> Reply {
    match args {
        Args::ExchangeUpdates(args) => {
            let reply = crate::updates::exchange(shared, args).await;
            serde_json::to_value(reply)
                .map_err(|_| Envelope::new(Code::Internal, "Couldn't encode the update exchange."))
        }
        Args::ListConciergeProjects(_) => Ok(json!({ "projects": projects(shared) })),
        Args::ListSharedMemories(_) => shared_memories(shared),
        Args::MintConciergeToken(args) => mint(shared, &args),
        Args::ReleaseConciergeToken(args) => {
            let released = server::registry(shared).release_concierge(&args.token);
            Ok(json!({ "released": released }))
        }
        Args::TakeConciergeMessages(args) => {
            let taken = take::poll(shared, &args).await.map_err(|error| {
                tracing::error!(%error, "could not apply Concierge's acknowledgements");
                Envelope::new(Code::Internal, "Ensemblr could not read its notifications.")
            })?;
            // A `Taken` is plain strings, so it always serializes.
            Ok(serde_json::to_value(taken).unwrap_or_else(|_| json!({ "messages": [] })))
        }
        Args::ApproveConciergeSettings(args) => {
            let parsed = ensemblr_control::args::parse(Op::UpdateAppSettings, args.input)?;
            let OpArgs::Workspace(workspace::Args::UpdateAppSettings(input)) = parsed else {
                return Err(Envelope::new(
                    Code::Internal,
                    "The settings approval was parsed as the wrong operation. Retry once.",
                ));
            };
            crate::control::ops::workspace::validate_update_app_settings(&input)?;
            if !server::registry(shared).permit_concierge_settings(&args.token, *input) {
                return Err(expired_token());
            }
            Ok(json!({ "approved": true }))
        }
        Args::RenewConciergeToken(args) => {
            if !server::registry(shared).renew_concierge(&args.token) {
                return Err(expired_token());
            }
            Ok(json!({ "renewed": true }))
        }
    }
}

/// Every Project Ensemblr has, by name.
fn projects(shared: &Shared) -> Vec<EnsemblrProject> {
    let entries: Vec<_> = shared.state.records().projects.values().cloned().collect();
    let mut projects: Vec<EnsemblrProject> = entries
        .iter()
        .map(|entry| EnsemblrProject {
            origin: crate::projects::origin_key_of(&entry.place.path)
                .filter(|origin| !origin.contains(['?', '#'])),
            project_id: entry.project.id.to_string(),
            name: entry.project.name.as_str().to_owned(),
            checkout: None,
            workspaces: None,
        })
        .collect();
    projects.sort_by(|one, other| {
        (one.name.to_lowercase(), &one.project_id)
            .cmp(&(other.name.to_lowercase(), &other.project_id))
    });
    projects
}

/// `listSharedMemories`: the all-repositories memories alone, newest first,
/// within the Bridge's limits; none while Shared memory is off. Its answer is
/// plain strings, so it always serializes.
fn shared_memories(shared: &Shared) -> Reply {
    let memories = if crate::memory::on(shared) {
        crate::memory::read(shared, Some(&[MemoryPlace::All])).map_err(|error| {
            tracing::error!(%error, "could not read the Shared memory for Concierge");
            Envelope::new(Code::Internal, "Ensemblr could not read its Shared memory.")
        })?
    } else {
        Vec::new()
    };
    let mut bytes = 0;
    let memories = memories
        .into_iter()
        .take(MEMORIES_MAX)
        .map(|memory| {
            bytes += memory.draft.text.len();
            SharedMemory {
                kind: memory.draft.kind.as_str().to_owned(),
                name: memory.draft.name,
                description: memory.draft.description,
                text: (bytes <= MEMORY_TEXTS_MAX).then_some(memory.draft.text),
            }
        })
        .collect();
    Ok(serde_json::to_value(SharedMemories { memories })
        .unwrap_or_else(|_| json!({ "memories": [] })))
}

/// The Projects of `asked` Ensemblr has, in the order asked, no two the
/// same, each with its clone and its Workspaces' directory, which the
/// Task may read (ADR 0187).
fn kept(shared: &Shared, asked: &[String]) -> Vec<(ProjectId, EnsemblrProject)> {
    let workspaces = crate::root::places(shared).workspaces();
    let entries: Vec<_> = {
        let records = shared.state.records();
        asked
            .iter()
            .filter_map(|id| id.parse::<ProjectId>().ok())
            .filter_map(|id| records.projects.get(&id).cloned().map(|entry| (id, entry)))
            .collect()
    };
    let mut seen = HashSet::new();
    entries
        .into_iter()
        .filter(|(id, _)| seen.insert(*id))
        .map(|(id, entry)| {
            (
                id,
                EnsemblrProject {
                    origin: crate::projects::origin_key_of(&entry.place.path)
                        .filter(|origin| !origin.contains(['?', '#'])),
                    project_id: id.to_string(),
                    name: entry.project.name.as_str().to_owned(),
                    checkout: Some(entry.place.path.clone()),
                    workspaces: Some(workspaces.join(&entry.place.slug)),
                },
            )
        })
        .collect()
}

/// `mintConciergeToken`: a token scoped to the Projects of the Task's that
/// Ensemblr has; none minted when it has none of them.
fn mint(shared: &Shared, args: &MintConciergeToken) -> Reply {
    let (ids, projects): (Vec<ProjectId>, Vec<EnsemblrProject>) =
        kept(shared, &args.projects).into_iter().unzip();
    if ids.is_empty() {
        return Err(Envelope::new(
            Code::NotFound,
            "None of these Ensemblr Projects is on this computer.",
        ));
    }
    // There before the first Workspace, so a sandbox that shows it shows
    // every Workspace made after the Task started (ADR 0187).
    for folder in projects
        .iter()
        .filter_map(|project| project.workspaces.as_ref())
    {
        if let Err(error) = std::fs::create_dir_all(folder) {
            tracing::warn!(folder = %folder.display(), %error, "couldn't make a Project's Workspaces folder for a Concierge Task to read");
        }
    }
    match server::registry(shared).mint_concierge(&args.task, &args.title, ids) {
        Ok(token) => Ok(json!({ "token": token.hex(), "projects": projects })),
        Err(Refused::Full) => Err(Envelope::new(
            Code::DeniedQuota,
            format!(
                "{LIVE_TOKENS_MAX} Concierge Task tokens are live already. Release the ones whose \
                 processes stopped, then mint again."
            ),
        )),
        Err(Refused::NoRandomness) => Err(Envelope::new(
            Code::Internal,
            "The system gave Ensemblr no randomness for a token. Try again.",
        )),
    }
}

fn expired_token() -> Envelope {
    Envelope::new(
        Code::DeniedPermission,
        "That Concierge Task token is no longer live. Mint a fresh token before retrying.",
    )
}

#[cfg(test)]
mod tests {
    use ensemblr_bridge::ops::{MEMORIES_MAX, SharedMemories};
    use ensemblr_core::HarnessId;
    use ensemblr_core::config::UserConfig;
    use ensemblr_core::memory::{MemoryDraft, MemoryKind, MemoryPlace, SavedBy};

    use super::shared_memories;
    use crate::control::ops::workspace::tests::open_harnessless;
    use crate::memory::{Replaces, save};

    #[tokio::test]
    async fn concierge_gets_the_all_repositories_memories_alone_within_the_limits_while_on() {
        let top = tempfile::tempdir().unwrap();
        let shared = open_harnessless(top.path());
        let text = "a note. ".repeat(1_024);
        let add = |place: MemoryPlace, at: usize| {
            let draft = MemoryDraft {
                name: format!("note-{at}"),
                kind: MemoryKind::Feedback,
                description: "Keep answers short".to_owned(),
                text: text.clone(),
            };
            let by = SavedBy::Agent {
                harness: HarnessId::ClaudeCode,
                at: i64::try_from(at).unwrap(),
            };
            save(&shared, place, draft, &Replaces::User(None), by).unwrap();
        };
        for at in 0..=MEMORIES_MAX {
            add(MemoryPlace::All, at);
        }
        add(
            MemoryPlace::Repository {
                origin: "github.com/example/heron".to_owned(),
            },
            MEMORIES_MAX + 1,
        );
        let answered =
            || serde_json::from_value::<SharedMemories>(shared_memories(&shared).unwrap()).unwrap();

        let config = shared.state.user_config();
        shared.state.set_user_config(UserConfig {
            shared_memory: false,
            ..config
        });
        assert_eq!(answered().memories, []);
        let config = shared.state.user_config();
        shared.state.set_user_config(UserConfig {
            shared_memory: true,
            ..config
        });

        let memories = answered().memories;
        assert_eq!(memories.len(), MEMORIES_MAX);
        assert_eq!(memories[0].name, format!("note-{MEMORIES_MAX}"));
        assert_eq!(memories[0].kind, "feedback");
        assert_eq!(memories[MEMORIES_MAX - 1].name, "note-1");
        let with_text = memories.iter().take_while(|one| one.text.is_some()).count();
        assert_eq!(with_text, 8);
        assert!(memories[with_text..].iter().all(|one| one.text.is_none()));
    }
}
