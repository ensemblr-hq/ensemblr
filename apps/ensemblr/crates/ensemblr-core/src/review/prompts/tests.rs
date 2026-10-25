use super::{BriefContext, CO_AUTHOR_TRAILER, PromptAction, compose};
use crate::review::pr::{Check, CheckState, PrRef};
use crate::settings::Prompts;
use crate::{BaseBranch, BranchName, RepoPath};

fn branch() -> BranchName {
    BranchName::new("me/fix-login").unwrap()
}

fn base() -> BaseBranch {
    BaseBranch::new("origin/main").unwrap()
}

fn context<'a>(
    prompts: &'a Prompts,
    branch: &'a BranchName,
    base: &'a BaseBranch,
    co_author: bool,
) -> BriefContext<'a> {
    BriefContext {
        prompts,
        co_author,
        branch,
        base: Some(base),
        remote: "origin",
        pr: None,
    }
}

#[test]
fn every_committing_action_asks_for_the_trailer_when_it_is_on() {
    let (prompts, branch, base) = (Prompts::default(), branch(), base());
    let failing = vec![Check {
        name: "test".to_owned(),
        state: CheckState::Fail,
        required: None,
        link: Some("https://ci/1".to_owned()),
        workflow: None,
    }];
    let actions = [
        PromptAction::CommitAndPush,
        PromptAction::CreatePr {
            draft: false,
            title: String::new(),
            body: String::new(),
        },
        PromptAction::ResolveConflicts { files: Vec::new() },
        PromptAction::FixErrors { failing },
    ];
    for action in &actions {
        let on = compose(action, &context(&prompts, &branch, &base, true));
        assert!(on.ends_with(CO_AUTHOR_TRAILER), "{on}");
        let off = compose(action, &context(&prompts, &branch, &base, false));
        assert!(!off.contains("Co-authored-by"), "{off}");
    }
    let review = compose(
        &PromptAction::Review,
        &context(&prompts, &branch, &base, true),
    );
    assert!(!review.contains("Co-authored-by"), "{review}");
}

#[test]
fn create_pr_names_the_base_without_its_remote_and_uses_the_users_words_exactly() {
    let (prompts, branch, base) = (Prompts::default(), branch(), base());
    let action = PromptAction::CreatePr {
        draft: true,
        title: "Fix the login".to_owned(),
        body: String::new(),
    };

    let prompt = compose(&action, &context(&prompts, &branch, &base, false));

    assert!(
        prompt.contains("`gh pr create --base main --draft`"),
        "{prompt}"
    );
    assert!(
        prompt.contains("push `me/fix-login` to `origin`"),
        "{prompt}"
    );
    assert!(
        prompt.contains("Use this title, exactly as written:\n\n```\nFix the login\n```"),
        "{prompt}"
    );
    assert!(prompt.contains("Write a description"), "{prompt}");
}

#[test]
fn the_repositorys_prompts_steer_their_actions() {
    let prompts = Prompts {
        create_pr: Some("Link the issue.".to_owned()),
        code_review: Some("Check the migrations.".to_owned()),
        fix_errors: Some("Never skip a test.".to_owned()),
        resolve_conflicts: Some("Keep ours for lockfiles.".to_owned()),
        ..Prompts::default()
    };
    let (branch, base) = (branch(), base());
    let context = context(&prompts, &branch, &base, false);
    let files = vec![RepoPath::parse("Cargo.lock").unwrap()];
    let cases = [
        (PromptAction::Review, "Check the migrations."),
        (
            PromptAction::FixErrors {
                failing: Vec::new(),
            },
            "Never skip a test.",
        ),
        (
            PromptAction::ResolveConflicts { files },
            "Keep ours for lockfiles.",
        ),
        (
            PromptAction::UpdatePr {
                title: String::new(),
                body: String::new(),
                title_touched: false,
                body_touched: false,
                force_with_lease: false,
            },
            "Link the issue.",
        ),
    ];
    for (action, steer) in cases {
        let prompt = compose(&action, &context);
        assert!(
            prompt.ends_with(&format!(
                "This repository's own instructions for this:\n\n{steer}"
            )),
            "{prompt}"
        );
    }
    let resolve = compose(
        &PromptAction::ResolveConflicts {
            files: vec![RepoPath::parse("Cargo.lock").unwrap()],
        },
        &context,
    );
    assert!(resolve.contains("onto `origin/main`"), "{resolve}");
    assert!(resolve.contains("\n- `Cargo.lock`"), "{resolve}");
    assert!(resolve.contains("--force-with-lease"), "{resolve}");
}

#[test]
fn update_pr_fences_only_what_the_user_touched_as_authoritative() {
    let (prompts, branch, base) = (Prompts::default(), branch(), base());
    let pr = PrRef {
        number: 12,
        url: "https://github.com/o/r/pull/12".to_owned(),
        head: branch.clone(),
        base: BranchName::new("develop").unwrap(),
    };
    let context = BriefContext {
        pr: Some(&pr),
        ..context(&prompts, &branch, &base, false)
    };
    let action = PromptAction::UpdatePr {
        title: "New title".to_owned(),
        body: "Old body".to_owned(),
        title_touched: true,
        body_touched: false,
        force_with_lease: true,
    };

    let prompt = compose(&action, &context);

    assert!(prompt.contains("`gh pr edit 12`"), "{prompt}");
    assert!(prompt.contains("`git push --force-with-lease`"), "{prompt}");
    assert!(
        prompt.contains("Use this title, exactly as written:\n\n```\nNew title\n```"),
        "{prompt}"
    );
    assert!(
        prompt.contains("The description is this now. Keep it, or rewrite it"),
        "{prompt}"
    );
}

#[test]
fn fix_errors_lists_each_failing_check_with_its_link() {
    let (prompts, branch, base) = (Prompts::default(), branch(), base());
    let check = |name: &str, link: Option<&str>| Check {
        name: name.to_owned(),
        state: CheckState::Fail,
        required: Some(true),
        link: link.map(str::to_owned),
        workflow: None,
    };
    let action = PromptAction::FixErrors {
        failing: vec![check("lint", Some("https://ci/lint")), check("e2e", None)],
    };

    let prompt = compose(&action, &context(&prompts, &branch, &base, false));

    assert!(
        prompt.contains("\n- lint: https://ci/lint\n- e2e"),
        "{prompt}"
    );
}

#[test]
fn the_review_brief_defers_to_the_repositorys_own_skill() {
    let (prompts, branch, base) = (Prompts::default(), branch(), base());

    let prompt = compose(
        &PromptAction::Review,
        &context(&prompts, &branch, &base, true),
    );

    assert!(prompt.contains("`me/fix-login` against `main`"), "{prompt}");
    assert!(prompt.contains("its own review skill"), "{prompt}");
}
