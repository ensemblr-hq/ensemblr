//! Plain new Chats, whose `claude` can be started before there is one
//! (ADR 0023).

use std::path::Path;

use concierge_core::{AccessLevel, Task};
use ensemblr_harness::SpawnSettings;

use super::seat::{keeps_subagents, told_of_agents};
use super::settings::{Places, settings};
use super::{Seat, with_connectors};
use crate::agents::Launched as AgentsLaunched;
use crate::connectors::Plan;
use crate::sync::files::FolderMap;
use crate::task::prompt::Surroundings;

/// Whether `task` is a plain new Chat: no Project, no Folders, no Grants,
/// at Full access. Its `claude` starts the same way for every such Chat
/// with the same Approval mode, model and thinking level but for the
/// Task's own id and Scratch, which is what a warm spare relies on
/// (ADR 0023, ADR 0036, ADR 0040).
pub(crate) fn is_plain_chat(task: &Task) -> bool {
    task.project().is_none()
        && task.own_folders().is_empty()
        && task.access().level() == AccessLevel::FullAccess
        && task.access().grants().is_empty()
}

/// What a plain Chat's `claude` starts with when its Scratch is `scratch`,
/// the terminal client runs as `terminal_client`, its Connectors are as
/// `connectors` plans them and it starts agents with `agents`, as [`launch`]
/// would build it, or `None` when
/// `task` isn't a plain Chat. It has no Run: only `Registry::create` takes
/// a spare (ADR 0023). It has no Folders to map either.
pub(crate) fn plain_chat_settings(
    task: &Task,
    home: &Path,
    scratch: &Path,
    terminal_client: Option<&Path>,
    skills: Option<&Path>,
    connectors: &Plan,
    agents: &AgentsLaunched,
) -> Option<SpawnSettings> {
    if !is_plain_chat(task) {
        return None;
    }
    let places = Places {
        home,
        scratch,
        project: None,
        codex_state: None,
        muse_state: None,
        skills,
    };
    let surroundings = Surroundings {
        terminal_client,
        agents: told_of_agents(&Seat::Task, agents),
        ..Surroundings::default()
    };
    let settings = settings(task, None, &places, surroundings, &FolderMap::default()).ok()?;
    let mut settings = SpawnSettings {
        native_subagents: keeps_subagents(task.harness(), &Seat::Task, agents.settings),
        ..with_connectors(settings, connectors, None)
    };
    if let Some(registration) = &agents.registration {
        registration.configure(task.harness(), &mut settings);
    }
    Some(settings)
}
