//! GitLab fixtures for daemon request tests.
use super::Fixture;
use ensemblr_core::forge::Forge;

impl Fixture {
    /// Writes a GitLab GET `path` response with `body`; returns no value.
    pub(crate) fn gitlab_get(&self, path: &str, body: &str) {
        self.write_api(Forge::Gitlab, "GET", path, 200, None, body);
    }

    /// Removes the answer [`Fixture::gitlab_get`] wrote for `path`, so that
    /// the fake `glab` fails the call; panics when there was none.
    pub(crate) fn gitlab_drop(&self, path: &str) {
        let answer = self.api_answer(Forge::Gitlab, "GET", path);
        for extension in ["json", "status"] {
            std::fs::remove_file(format!("{}.{extension}", answer.display())).unwrap();
        }
    }
}
