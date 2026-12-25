//! GitLab fixtures for daemon request tests.
use super::Fixture;
use ensemblr_core::forge::Forge;

impl Fixture {
    /// Writes a GitLab GET `path` response with `body`; returns no value.
    pub(crate) fn gitlab_get(&self, path: &str, body: &str) {
        self.write_api(Forge::Gitlab, "GET", path, 200, None, body);
    }
}
