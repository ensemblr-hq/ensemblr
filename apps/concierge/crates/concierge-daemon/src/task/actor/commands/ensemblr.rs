//! What clients ask of the Ensemblr Projects a Task links itself, and how
//! a change to them or to its Project's reaches a running Harness: like a
//! Connector change, one that reaches less stops Claude at once, and one
//! that reaches more waits for the turn (ADR 0083).

use super::Actor;
use concierge_core::{EnsemblrProject, ProjectId};
use concierge_event::TaskEvent;
use concierge_protocol::{Failure, WaitingChange};

/// Why Claude stopped when the Task came to reach less of Ensemblr.
const NARROWED: &str = "the Task's linked Ensemblr Projects changed";

impl Actor {
    /// Links the Task itself to `projects` instead of what it linked
    /// before. Its Project's links stay.
    pub(in super::super) async fn set_ensemblr_projects(
        &mut self,
        projects: Vec<EnsemblrProject>,
    ) -> Result<(), Failure> {
        let changed = self.task.clone().with_ensemblr_projects(projects);
        if changed.own_ensemblr_projects() == self.task.own_ensemblr_projects() {
            return Ok(());
        }
        // A Project that can't be read shares no link here.
        let project = self.project().await.ok().flatten();
        let shared = project
            .as_ref()
            .map_or(&[][..], concierge_core::Project::ensemblr_projects);
        let widens = keeps(
            self.task.own_ensemblr_projects(),
            &[shared, changed.own_ensemblr_projects()],
        );
        let stopped = !widens && self.stop_for_narrowing().await;
        self.record(vec![
            TaskEvent::EnsemblrProjectsSet {
                task: changed.id(),
                projects: changed.own_ensemblr_projects().to_vec(),
            }
            .into(),
        ])
        .await?;
        self.task = changed;
        self.reach_changed(widens, stopped).await;
        self.changed();
        Ok(())
    }

    /// `project`'s linked Ensemblr Projects went from `before` to `after`:
    /// for a Task in it, what it reaches changed with them, its own links
    /// aside.
    pub(in super::super) async fn project_links_changed(
        &mut self,
        project: ProjectId,
        before: &[EnsemblrProject],
        after: &[EnsemblrProject],
    ) {
        if self.task.project() != Some(project) {
            return;
        }
        let widens = keeps(before, &[after, self.task.own_ensemblr_projects()]);
        let stopped = !widens && self.stop_for_narrowing().await;
        self.reach_changed(widens, stopped).await;
    }

    /// What the Task reaches in Ensemblr changed: more of it, or less,
    /// which `stopped` Claude at work.
    async fn reach_changed(&mut self, widens: bool, stopped: bool) {
        if widens {
            self.widened(WaitingChange::Connectors).await;
        } else {
            self.narrowed(stopped, NARROWED).await;
        }
    }
}

/// Whether every id of `before` is still in one of `now`.
fn keeps(before: &[EnsemblrProject], now: &[&[EnsemblrProject]]) -> bool {
    before.iter().all(|kept| {
        now.iter()
            .any(|list| list.iter().any(|project| project.id() == kept.id()))
    })
}

#[cfg(test)]
mod tests {
    use concierge_core::EnsemblrProject;

    use super::keeps;

    fn linked(id: &str) -> EnsemblrProject {
        EnsemblrProject::new(id, id).unwrap()
    }

    #[test]
    fn a_change_widens_only_while_every_link_before_is_still_reached() {
        let web = linked("web");
        let api = linked("api");
        let before = [web.clone(), api.clone()];
        let more = [api, linked("app")];
        assert!(keeps(&before, &[std::slice::from_ref(&web), &more]));
        assert!(!keeps(&before, &[std::slice::from_ref(&web), &[]]));
        assert!(keeps(&[], &[&[]]));
    }
    /// Filling `a`'s origin and adding a Project keeps every previous id reached.
    #[test]
    fn enriching_a_surviving_link_and_adding_another_widens() {
        let before = [linked("a")];
        let after = [
            linked("a")
                .with_origin(Some("host/o/r".to_owned()))
                .unwrap(),
            linked("extra"),
        ];
        assert!(keeps(&before, &[&after]));
    }
}
