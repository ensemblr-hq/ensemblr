use ensemblr_client::ChecksView;
use ensemblr_core::BranchName;
use ensemblr_core::review::CommitId;
use ensemblr_core::review::pr::{
    Check, CheckState, MergeStateStatus, Mergeable, PrPill, PrRef, PrSnapshot, PrState,
};

/// A check called `name` in `state`.
pub(crate) fn check(name: &str, state: CheckState) -> Check {
    Check {
        name: name.to_owned(),
        state,
        required: None,
        link: Some(format!(
            "https://github.com/ensemblr-hq/ensemblr/actions/runs/1849{}",
            name.len()
        )),
        workflow: Some("CI".to_owned()),
    }
}

/// A GitLab job called `name` in `state`, in the pipeline stage `label`.
pub(crate) fn job(name: &str, state: CheckState, label: &str) -> Check {
    Check {
        name: name.to_owned(),
        state,
        required: None,
        link: Some(format!(
            "https://gitlab.com/ensemblr-hq/ensemblr/-/jobs/{}",
            name.len()
        )),
        workflow: Some(label.to_owned()),
    }
}

/// A merge request in `state` with `checks`, its pill `pill`, on GitLab.
pub(crate) fn gitlab_view(state: PrState, pill: PrPill, checks: Vec<Check>) -> ChecksView {
    let mut shown = view(state, pill, checks);
    shown.github = false;
    shown.forge = Some(ensemblr_core::forge::Forge::Gitlab);
    if let Some(pr) = shown.pr.as_mut() {
        "https://gitlab.com/ensemblr-hq/ensemblr/-/merge_requests/482".clone_into(&mut pr.pr.url);
    }
    shown
}

/// A pull request in `state` with `checks`, its pill `pill`.
pub(crate) fn view(state: PrState, pill: PrPill, checks: Vec<Check>) -> ChecksView {
    ChecksView {
        github: true,
        pr: Some(PrSnapshot {
            pr: PrRef {
                number: 482,
                url: "https://github.com/ensemblr-hq/ensemblr/pull/482".to_owned(),
                head: BranchName::new("phil/review-diff").unwrap(),
                base: BranchName::new("main").unwrap(),
            },
            state,
            title: "Diff view: split, wrap and inline comments".to_owned(),
            body: "Adds the code surface.".to_owned(),
            head: CommitId::from_bytes([7; 20]),
            base_commit: None,
            mergeable: Mergeable::Mergeable,
            merge_state: MergeStateStatus::Clean,
            review_decision: None,
            checks,
            comments: 3,
            updated_at: 1_792_000_000_000,
            merge_detail: None,
            approvals: None,
        }),
        pill: Some(pill),
        checking: pill == PrPill::Checking,
        ..ChecksView::default()
    }
}
