//! The labels of a Project's repository, for the ready marker picker of an
//! issue pickup (ADR 0275).

use ensemblr_core::ProjectId;
use ensemblr_core::forge::Forge;
use ensemblr_protocol::{AutomationResponse, Failure, Response, ReviewFailure};

use super::{gitlab_body, gitlab_key};
use crate::integrations::trackers::{ForgeSource, source};
use crate::settings;
use crate::shared::Shared;
use crate::workspaces::create;
use crate::{gh, glab};

/// The most labels an answer names.
const LABELS_MAX: usize = 250;

/// How many labels one GitLab page holds.
const PAGE: usize = 100;

/// `ForgeLabels`: the names of the labels, the first [`LABELS_MAX`], of the
/// repository a pickup of `project` reads, and whether there are more. The
/// verified settings name it, as they do for a run; the checkout's do while
/// none were verified. An earlier lookup of it that named nothing is made
/// again, as for any read the user asks for.
///
/// # Errors
///
/// What the forge's CLI failed with, or `NotGithub` when no repository can be
/// verified.
pub(crate) async fn forge_labels(shared: &Shared, project: ProjectId) -> Result<Response, Failure> {
    let (root, _) = create::project_place(shared, project)?;
    let verified = shared.automations.cached(shared, project).settings;
    let committed = verified.map_or_else(
        || settings::read(&root).settings,
        |settings| settings.as_ref().clone(),
    );
    shared.review.hosts.lookups.retry(&root);
    let unverified = Failure::Review(ReviewFailure::NotGithub);
    let source = source(shared, project, &root, &committed)
        .await
        .map_err(|unnamed| unnamed.failure.unwrap_or_else(|| unverified.clone()))?
        .ok_or(unverified)?;
    let mut names = match source.repo.forge {
        Forge::Gitlab => gitlab_labels(shared, &source).await?,
        Forge::Github => {
            let repo = source.repo.host_path();
            gh::label_list(&shared.config, &root, &repo, LABELS_MAX + 1).await?
        }
    };
    let truncated = names.len() > LABELS_MAX;
    names.truncate(LABELS_MAX);
    Ok(Response::Automation(AutomationResponse::Labels {
        names,
        truncated,
    }))
}

/// The label names of the project `source` names, its groups' included, read
/// through `glab api` until there is one more than [`LABELS_MAX`] or no more.
async fn gitlab_labels(shared: &Shared, source: &ForgeSource) -> Result<Vec<String>, Failure> {
    #[derive(serde::Deserialize)]
    struct Label {
        name: String,
    }
    let host = &source.repo.host;
    let key = if source.upstream {
        source.gitlab_id(shared).await?
    } else {
        gitlab_key(&source.repo)
    };
    let mut names = Vec::new();
    for page in 1..=LABELS_MAX / PAGE + 1 {
        let path = format!("projects/{key}/labels?per_page={PAGE}&page={page}");
        let answer = glab::api(&shared.config, host, "GET", &path, &[], None).await?;
        let batch: Vec<Label> = gitlab_body(&answer, host)?;
        let last = batch.len() < PAGE;
        names.extend(batch.into_iter().map(|label| label.name));
        if last {
            break;
        }
    }
    Ok(names)
}
