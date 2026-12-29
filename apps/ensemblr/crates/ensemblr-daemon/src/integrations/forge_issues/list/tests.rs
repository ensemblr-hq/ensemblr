use ensemblr_core::ProjectId;
use ensemblr_core::forge::{Forge, ForgeRepo};
use ensemblr_core::integrations::IssueState;

use super::{Lists, MOST_ROWS};
use crate::integrations::forge_issues::index::Index;
use crate::integrations::forge_issues::rows::Issue;
use crate::state::lock;

#[test]
fn a_hundred_full_repositories_stay_well_under_the_frame_limit() {
    let found = (1..=100_u128).map(|n| {
        let path = format!("an-organisation-with-a-long-name/repository-number-{n}");
        let repo = ForgeRepo::new(Forge::Github, "github.com", &path);
        (ProjectId::from_uuid(uuid::Uuid::from_u128(n)), repo)
    });
    let index = Index::new(found, Vec::new());
    let lists = Lists::default();
    for repository in index.repositories() {
        let listing = lists.listing(&repository.id());
        lock(&listing.held).rows = (1..=100)
            .map(|number| {
                Issue {
                    number,
                    id: Some(format!("I_kwDODKw3uc8AAAABtjRu{number}")),
                    title: "ä".repeat(256),
                    url: format!("{}/issues/{number}", repository.repo.web_url),
                    updated_at: "2026-12-29T10:00:00Z".to_owned(),
                    state: IssueState::Open,
                    assignees: Vec::new(),
                }
                .row(repository, "a-user-with-a-long-login-name")
            })
            .collect();
    }

    let list = lists.compose(&index);

    assert_eq!(list.rows.len(), MOST_ROWS);
    assert_eq!(list.cut.len(), 20, "the repositories that lost rows");
    let size = serde_json::to_vec(&list).unwrap().len();
    assert!(size < 12 * 1024 * 1024, "{size}");
}
