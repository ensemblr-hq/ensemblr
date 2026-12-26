//! The labels of a Project's repository, for the ready marker picker of an
//! issue pickup (ADR 0275).

use ensemblr_core::ProjectId;
use ensemblr_core::forge::{Forge, ForgeRepo};
use ensemblr_protocol::{AutomationResponse, Failure, Response};

use super::{gitlab_body, gitlab_key, own_repository};
use crate::shared::Shared;
use crate::workspaces::create;
use crate::{gh, glab};

/// The most labels an answer names.
const LABELS_MAX: usize = 250;

/// How many labels one GitLab page holds.
const PAGE: usize = 100;

/// `ForgeLabels`: the names of `project`'s labels on its forge, the first
/// [`LABELS_MAX`], and whether there are more.
///
/// # Errors
///
/// What the forge's CLI failed with, or `NotGithub` when no repository can be
/// verified.
pub(crate) async fn forge_labels(
    shared: &Shared,
    project: ProjectId,
) -> Result<Response, Failure> {
    let (root, _) = create::project_place(shared, project)?;
    let repo = own_repository(shared, &root, project).await?;
    let mut names = match repo.forge {
        Forge::Gitlab => gitlab_labels(shared, &repo).await?,
        Forge::Github => {
            gh::label_list(&shared.config, &root, &repo.host_path(), LABELS_MAX + 1).await?
        }
    };
    let truncated = names.len() > LABELS_MAX;
    names.truncate(LABELS_MAX);
    Ok(Response::Automation(AutomationResponse::Labels {
        names,
        truncated,
    }))
}

/// The label names of `repo`, its groups' included, read through `glab api`
/// until there is one more than [`LABELS_MAX`] or no more.
async fn gitlab_labels(shared: &Shared, repo: &ForgeRepo) -> Result<Vec<String>, Failure> {
    #[derive(serde::Deserialize)]
    struct Label {
        name: String,
    }
    let key = gitlab_key(repo);
    let mut names = Vec::new();
    for page in 1..=LABELS_MAX / PAGE + 1 {
        let path = format!("projects/{key}/labels?per_page={PAGE}&page={page}");
        let answer = glab::api(&shared.config, &repo.host, "GET", &path, &[], None).await?;
        let batch: Vec<Label> = gitlab_body(&answer, &repo.host)?;
        let last = batch.len() < PAGE;
        names.extend(batch.into_iter().map(|label| label.name));
        if last {
            break;
        }
    }
    Ok(names)
}
