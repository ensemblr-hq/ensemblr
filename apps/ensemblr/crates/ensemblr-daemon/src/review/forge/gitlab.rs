//! GitLab's side of the pull request monitor: its REST calls through `glab
//! api` and the parsing of their JSON (ADR 0239, phase 28). Phase 27 leaves
//! both modules as stubs that answer `NotGithub`, so a GitLab Project has
//! no pull request until phase 28 fills them in.

pub(super) mod fetch;
pub(super) mod parse;
