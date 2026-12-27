use super::{BriefContext, CO_AUTHOR_TRAILER, Carried, PromptAction, compose_for_forge};
use crate::forge::Forge;
use crate::review::pr::{Check, CheckState, PrRef};
use crate::settings::Prompts;
use crate::{BaseBranch, BranchName, RepoPath};

fn branch() -> BranchName {
    BranchName::new("me/fix-login").unwrap()
}

fn base() -> BaseBranch {
    BaseBranch::new("origin/main").unwrap()
}

/// Builds a prompt context for `branch` and `base` with `prompts` and the
/// requested `co_author` setting.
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
        repository: None,
        pr: None,
        carried: None,
    }
}

/// The prompt for `action` in `context` on GitHub.
fn compose(action: &PromptAction, context: &BriefContext<'_>) -> String {
    compose_for_forge(action, context, Forge::Github)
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
fn a_branch_carrying_another_repositorys_commits_is_merged_into_never_rewritten() {
    let (prompts, branch, base) = (Prompts::default(), branch(), base());
    let carried = Carried {
        original: Some((4, "https://github.com/me/kaneo/pull/4".to_owned())),
        repository: Some("usekaneo/kaneo".to_owned()),
    };
    let context = BriefContext {
        carried: Some(&carried),
        ..context(&prompts, &branch, &base, false)
    };
    let resolve = compose(
        &PromptAction::ResolveConflicts { files: Vec::new() },
        &context,
    );
    assert!(resolve.contains("merge `origin/main` into"), "{resolve}");
    assert!(resolve.contains("`usekaneo/kaneo`"), "{resolve}");
    assert!(!resolve.contains("--force"), "{resolve}");
    assert!(!resolve.contains("rebase `"), "{resolve}");

    let create = PromptAction::CreatePr {
        draft: false,
        title: String::new(),
        body: String::new(),
    };
    for (forge, named) in [(Forge::Github, "#4"), (Forge::Gitlab, "!4")] {
        let prompt = compose_for_forge(&create, &context, forge);
        assert!(
            prompt.contains(&format!(
                "takes the place of {named} ({})",
                carried.original.as_ref().unwrap().1
            )) && prompt.contains("merge commit")
                && !prompt.contains("--force")
                && !prompt.contains("rebase"),
            "{prompt}"
        );
    }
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
    };

    let prompt = compose(&action, &context);

    assert!(prompt.contains("`gh pr edit 12`"), "{prompt}");
    assert!(
        prompt.contains("push `me/fix-login` to `origin`."),
        "{prompt}"
    );
    assert!(!prompt.contains("force"), "{prompt}");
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

/// Checks the commands composed for known and unknown pull request repositories.
#[test]
fn pull_request_commands_target_the_workspace_repository_when_known() {
    let (prompts, branch, base) = (Prompts::default(), branch(), base());
    let pr = PrRef {
        number: 12,
        url: "https://github.com/contributor/demo/pull/12".to_owned(),
        head: branch.clone(),
        base: BranchName::new("main").unwrap(),
    };
    let context = BriefContext {
        pr: Some(&pr),
        ..context(&prompts, &branch, &base, false)
    };
    let cases = [
        (
            PromptAction::CreatePr {
                draft: false,
                title: String::new(),
                body: String::new(),
            },
            "gh pr create --base main",
            "`gh pr create --base main --repo 'contributor/demo'`",
        ),
        (
            PromptAction::UpdatePr {
                title: String::new(),
                body: String::new(),
                title_touched: false,
                body_touched: false,
            },
            "gh pr edit 12",
            "`gh pr edit 12 --repo 'contributor/demo'`",
        ),
        (
            PromptAction::FixErrors {
                failing: Vec::new(),
            },
            "gh pr checks",
            "`gh pr checks 12 --repo 'contributor/demo'`",
        ),
    ];
    for (action, bare, targeted) in cases {
        let prompt = compose(&action, &context);
        assert!(prompt.contains(&format!("`{bare}`")), "{prompt}");
        assert!(!prompt.contains("--repo"), "{prompt}");
        let prompt = compose(
            &action,
            &BriefContext {
                repository: Some("contributor/demo"),
                ..context
            },
        );
        assert!(prompt.contains(targeted), "{prompt}");
    }
}

/// Resolves an unlinked numeric branch to its pull request number.
#[test]
fn targeted_commands_resolve_an_unlinked_numeric_branch_before_using_a_pr_number() {
    let (prompts, branch, base) = (Prompts::default(), BranchName::new("123").unwrap(), base());
    let context = BriefContext {
        repository: Some("contributor/demo"),
        ..context(&prompts, &branch, &base, false)
    };

    let prompt = compose(
        &PromptAction::FixErrors {
            failing: Vec::new(),
        },
        &context,
    );

    assert!(prompt.contains("`gh pr checks PR_NUMBER --repo 'contributor/demo'`"));
    assert!(prompt.contains("`gh run view --log-failed --repo 'contributor/demo'`"));
    let edit = compose(
        &PromptAction::UpdatePr {
            title: String::new(),
            body: String::new(),
            title_touched: false,
            body_touched: false,
        },
        &context,
    );
    assert!(prompt.contains(
        "`gh pr list --head '123' --repo 'contributor/demo' --json number,isCrossRepository`"
    ));
    assert!(edit.contains(
        "`gh pr list --head '123' --repo 'contributor/demo' --json number,isCrossRepository`"
    ));
    assert!(edit.contains("`gh pr edit PR_NUMBER --repo 'contributor/demo'`"));
}

/// A verified Enterprise repository, named by its URL, is one quoted argument
/// of every GitHub command.
#[test]
fn github_commands_quote_an_enterprise_repository_url() {
    let (prompts, branch, base) = (Prompts::default(), branch(), base());
    let context = BriefContext {
        repository: Some("https://github.company.test/me/app"),
        ..context(&prompts, &branch, &base, false)
    };
    let target = "--repo 'https://github.company.test/me/app'";
    let create = compose(
        &PromptAction::CreatePr {
            draft: false,
            title: String::new(),
            body: String::new(),
        },
        &context,
    );
    let update = compose(
        &PromptAction::UpdatePr {
            title: String::new(),
            body: String::new(),
            title_touched: false,
            body_touched: false,
        },
        &context,
    );
    let fix = compose(
        &PromptAction::FixErrors {
            failing: Vec::new(),
        },
        &context,
    );
    let lookup =
        format!("`gh pr list --head 'me/fix-login' {target} --json number,isCrossRepository`");
    for (prompt, command) in [
        (&create, format!("`gh pr create --base main {target}`")),
        (&update, format!("`gh pr edit PR_NUMBER {target}`")),
        (&update, lookup.clone()),
        (&fix, format!("`gh pr checks PR_NUMBER {target}`")),
        (&fix, format!("`gh run view --log-failed {target}`")),
        (&fix, lookup),
    ] {
        assert!(prompt.contains(&command), "{prompt}");
    }
}

#[test]
fn gitlab_actions_use_merge_request_commands_and_keep_steering() {
    let (prompts, branch, base) = (
        Prompts {
            create_pr: Some("Link the issue.".to_owned()),
            ..Prompts::default()
        },
        branch(),
        base(),
    );
    let context = BriefContext {
        repository: Some("https://git.example.test/a/b/c"),
        ..context(&prompts, &branch, &base, false)
    };
    let create = compose_for_forge(
        &PromptAction::CreatePr {
            draft: true,
            title: "Exact title".to_owned(),
            body: String::new(),
        },
        &context,
        Forge::Gitlab,
    );
    assert!(
        create.contains("glab mr create --source-branch 'me/fix-login' --target-branch 'main'")
    );
    assert!(create.contains("--yes --draft -R 'https://git.example.test/a/b/c'"));
    assert!(create.contains("Exact title"));
    assert!(create.ends_with("Link the issue."));
    let update = compose_for_forge(
        &PromptAction::UpdatePr {
            title: String::new(),
            body: String::new(),
            title_touched: false,
            body_touched: false,
        },
        &context,
        Forge::Gitlab,
    );
    assert!(update.contains("glab mr list --source-branch"));
    assert!(update.contains("glab mr update MR_IID"));
    assert!(update.contains("push `me/fix-login` to `origin`."));
    assert!(!update.contains("force"), "{update}");
    let fix = compose_for_forge(
        &PromptAction::FixErrors {
            failing: Vec::new(),
        },
        &context,
        Forge::Gitlab,
    );
    assert!(fix.contains("glab ci get --merge-request MR_IID"));
    assert!(fix.contains("glab ci trace JOB_ID"));
}

#[test]
fn gitlab_commands_quote_branch_arguments_and_use_the_known_iid() {
    let (prompts, base) = (Prompts::default(), base());
    let branch = BranchName::new("topic/it's-safe").unwrap();
    let pr = PrRef {
        number: 42,
        url: "https://git.example.test/a/b/c/-/merge_requests/42".to_owned(),
        head: branch.clone(),
        base: BranchName::new("main").unwrap(),
    };
    let context = BriefContext {
        repository: Some("https://git.example.test/a/b/c"),
        pr: Some(&pr),
        ..context(&prompts, &branch, &base, false)
    };
    let prompt = compose_for_forge(
        &PromptAction::FixErrors {
            failing: Vec::new(),
        },
        &context,
        Forge::Gitlab,
    );
    assert!(prompt.contains("glab ci get --merge-request 42"));
    assert!(!prompt.contains("MR_IID"));
    let create = compose_for_forge(
        &PromptAction::CreatePr {
            draft: false,
            title: String::new(),
            body: String::new(),
        },
        &context,
        Forge::Gitlab,
    );
    assert!(create.contains(r"--source-branch 'topic/it'\''s-safe'"));
    assert!(create.contains("--target-branch 'main'"));
}
