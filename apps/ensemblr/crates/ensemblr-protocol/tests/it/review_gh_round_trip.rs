//! Every `gh` command of the review reads back by the name it has on the
//! wire. `gh_name` matches without a wildcard, so a new command doesn't
//! compile until it has an arm here.
use ensemblr_protocol::ReviewGh;

/// The name each `gh` command goes by on the wire.
const fn gh_name(command: ReviewGh) -> &'static str {
    match command {
        ReviewGh::PrView => "pr_view",
        ReviewGh::PrChecks => "pr_checks",
        ReviewGh::PrMerge => "pr_merge",
        ReviewGh::PrReady => "pr_ready",
        ReviewGh::PrEdit => "pr_edit",
        ReviewGh::IssueClose => "issue_close",
        ReviewGh::ApiGraphql => "api_graphql",
        ReviewGh::ApiDeployments => "api_deployments",
        ReviewGh::RepoView => "repo_view",
    }
}

#[test]
fn every_gh_command_reads_back_by_its_name() {
    for command in [
        ReviewGh::PrView,
        ReviewGh::PrChecks,
        ReviewGh::PrMerge,
        ReviewGh::PrReady,
        ReviewGh::PrEdit,
        ReviewGh::IssueClose,
        ReviewGh::ApiGraphql,
        ReviewGh::ApiDeployments,
        ReviewGh::RepoView,
    ] {
        let json = serde_json::to_value(command).unwrap();
        assert_eq!(json, gh_name(command));
        assert_eq!(serde_json::from_value::<ReviewGh>(json).unwrap(), command);
    }
}
