//! Review scenarios shared by GitHub and GitLab, using only local git and fake CLIs.
#![expect(clippy::unwrap_used, reason = "broken fixtures fail their test")]

use std::os::unix::fs::PermissionsExt as _;

use ensemblr_core::forge::Forge;
use ensemblr_daemon::testing::InProcess;
use serde_json::{Value, json};

use crate::support::{Fixture, git};

use crate::support::review;

/// The forge and host whose public review behavior a scenario exercises.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Case {
    Github,
    Gitlab,
    SelfManaged,
    OldServer,
}

/// Every supported review environment, including nested namespaces and old servers.
pub(crate) const CASES: [Case; 4] = [
    Case::Github,
    Case::Gitlab,
    Case::SelfManaged,
    Case::OldServer,
];

impl Case {
    /// Returns this scenario's host and namespace path.
    pub(crate) fn address(self) -> (&'static str, &'static str) {
        match self {
            Self::Github => ("github.com", "octocat/demo"),
            Self::Gitlab | Self::OldServer => ("gitlab.com", "octocat/demo"),
            Self::SelfManaged => ("git.example.test", "a/b/c"),
        }
    }

    /// Installs local transport and REST responses for `fixture`; returns its daemon.
    pub(crate) fn open(self, fixture: &Fixture) -> InProcess {
        if self == Self::Github {
            review::install(fixture);
            return fixture.open();
        }
        let (host, path) = self.address();
        let url = format!("https://{host}/{path}.git");
        fixture.write_settings("[git]\nforge = \"gitlab\"\n");
        fixture.push_main("GitLab review settings");
        git(&fixture.seed, &["checkout", "--quiet", "feature"]);
        git(&fixture.seed, &["merge", "--quiet", "--no-edit", "main"]);
        git(&fixture.seed, &["push", "--quiet", "origin", "feature"]);
        git(&fixture.seed, &["checkout", "--quiet", "main"]);
        git(&fixture.root, &["fetch", "--quiet", "origin"]);
        git(
            &fixture.root,
            &["merge", "--quiet", "--ff-only", "origin/main"],
        );
        git(&fixture.root, &["branch", "--force", "main", "origin/main"]);
        git(&fixture.root, &["remote", "set-url", "origin", &url]);
        let project = json!({"id":42,"path_with_namespace":path,"web_url":format!("https://{host}/{path}"),"merge_method":"merge","squash_option":"default_on","only_allow_merge_if_pipeline_succeeds":false,"issues_enabled":true,"merge_trains_enabled":false});
        self.api(
            fixture,
            "GET",
            &format!("projects/{}", path.replace('/', "%2F")),
            &project,
        );
        self.api(fixture, "GET", "projects/42", &project);
        self.api(fixture, "GET", "version", &json!({"version": if self == Self::OldServer {"15.0.0"} else {"18.5.0"},"revision":"test"}));
        let wrapper = fixture.temp.path().join("bin/review-git");
        let real_git = std::process::Command::new("which")
            .arg("git")
            .output()
            .unwrap();
        let real_git = String::from_utf8(real_git.stdout).unwrap();
        let script = format!(
            "#!/bin/sh\nfor arg do\n case \"$arg\" in\n fetch|push) exec '{}' -c 'url.{}.insteadOf={url}' \"$@\" ;;\n esac\ndone\nexec '{}' \"$@\"\n",
            real_git.trim(),
            fixture.origin.display(),
            real_git.trim()
        );
        std::fs::write(&wrapper, script).unwrap();
        std::fs::set_permissions(&wrapper, std::fs::Permissions::from_mode(0o755)).unwrap();
        let config = ensemblr_daemon::Config {
            git: wrapper,
            ..fixture.config()
        };
        InProcess::open(config).unwrap()
    }

    /// Writes a successful REST `method` response at `path` with `body`.
    pub(crate) fn api(self, fixture: &Fixture, method: &str, path: &str, body: &Value) {
        let forge = if self == Self::Github {
            Forge::Github
        } else {
            Forge::Gitlab
        };
        fixture.write_api(forge, method, path, 200, None, &body.to_string());
    }

    /// Returns the merge request fixture on `branch` at `head`, with the requested state.
    pub(crate) fn snapshot(self, branch: &str, head: &str, draft: bool, merged: bool) -> Value {
        let (host, path) = self.address();
        let base: serde_json::Map<String, Value> =
            serde_json::from_str(include_str!("../../fixtures/gitlab/merge-request.json")).unwrap();
        Value::Object(
            base.into_iter()
                .filter(|(key, _)| self != Self::OldServer || key != "detailed_merge_status")
                .map(|(key, original)| {
                    let value = match key.as_str() {
                        "web_url" => json!(format!("https://{host}/{path}/-/merge_requests/7")),
                        "source_branch" => json!(branch),
                        "sha" => json!(head),
                        "diff_refs" => json!({"head_sha":head}),
                        "head_pipeline" => {
                            json!({"id":99,"project_id":42,"status":"success","sha":head})
                        }
                        "draft" => json!(draft),
                        "title" => json!(if draft { "Draft: Login" } else { "Login" }),
                        "state" => json!(if merged { "merged" } else { "opened" }),
                        "merged_at" if merged => json!("2026-10-21T08:00:00Z"),
                        _ => original,
                    };
                    (key, value)
                })
                .collect(),
        )
    }

    /// Makes every answer of `fixture`'s fake forge that shows the request's
    /// description show `body`.
    pub(crate) fn describe(self, fixture: &Fixture, body: &str) {
        let written = if self == Self::Github {
            "It does things."
        } else {
            "Fix login."
        };
        let mut folders = vec![fixture.temp.path().to_owned()];
        while let Some(folder) = folders.pop() {
            for entry in std::fs::read_dir(folder).unwrap() {
                let entry = entry.unwrap();
                let path = entry.path();
                if entry.file_type().unwrap().is_dir() {
                    folders.push(path);
                } else if path.extension().is_some_and(|kind| kind == "json") {
                    let text = std::fs::read_to_string(&path).unwrap();
                    if text.contains(written) {
                        std::fs::write(&path, text.replace(written, body)).unwrap();
                    }
                }
            }
        }
    }

    /// Seeds request and check reads for `branch` at `head`; returns no value.
    pub(crate) fn request(
        self,
        fixture: &Fixture,
        branch: &str,
        head: &str,
        draft: bool,
        merged: bool,
    ) {
        if self == Self::Github {
            review::pull_request(fixture, 7, branch, head, draft);
            review::checks(fixture, 7, review::PASSING, false);
            return;
        }
        let mr = self.snapshot(branch, head, draft, merged);
        self.api(fixture, "GET", "projects/42/merge_requests", &json!([mr]));
        self.api(fixture, "GET", "projects/42/merge_requests/7", &mr);
        self.api(
            fixture,
            "PUT",
            "projects/42/merge_requests/7",
            &self.snapshot(branch, head, false, false),
        );
        self.api(
            fixture,
            "PUT",
            "projects/42/merge_requests/7/merge",
            &self.snapshot(branch, head, false, true),
        );
        self.api(
            fixture,
            "GET",
            "projects/42/merge_requests/7/approvals",
            &json!({"approved":true,"approvals_required":0,"approvals_left":0,"approved_by":[]}),
        );
        if self == Self::OldServer {
            fixture.write_api(
                Forge::Gitlab,
                "GET",
                "projects/42/merge_requests/7/approvals",
                404,
                None,
                "{}",
            );
        }
        for (path, captured) in [
            (
                "projects/42/pipelines/99/jobs",
                include_str!("../../fixtures/gitlab/captured-jobs.json"),
            ),
            (
                "projects/42/pipelines/99/bridges",
                include_str!("../../fixtures/gitlab/captured-bridges.json"),
            ),
            (
                "projects/42/merge_requests/7/discussions",
                include_str!("../../fixtures/gitlab/captured-discussions.json"),
            ),
        ] {
            self.api(
                fixture,
                "GET",
                path,
                &serde_json::from_str::<Value>(captured).unwrap(),
            );
        }
        for path in [
            format!("projects/42/repository/commits/{head}/statuses"),
            "projects/42/deployments".to_owned(),
        ] {
            self.api(fixture, "GET", &path, &json!([]));
        }
    }

    /// Returns this forge's recorded CLI invocations for `fixture`.
    pub(crate) fn log(self, fixture: &Fixture) -> String {
        let state = if self == Self::Github {
            &fixture.gh
        } else {
            &fixture.glab
        };
        std::fs::read_to_string(state.join("log")).unwrap_or_default()
    }

    /// Returns whether any merge write reached the fake forge in `fixture`.
    pub(crate) fn merge_called(self, fixture: &Fixture) -> bool {
        let log = self.log(fixture);
        if self == Self::Github {
            log.contains("pr merge")
        } else {
            log.lines()
                .any(|line| line.contains("PUT") && line.contains("merge_requests/7/merge"))
        }
    }
}
