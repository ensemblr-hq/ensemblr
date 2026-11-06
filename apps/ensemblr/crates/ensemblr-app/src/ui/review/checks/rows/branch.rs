//! The branch's state in Checks: how far it is from its base and upstream,
//! and the local work a merge of the open pull request won't carry, said
//! once, beside the merge controls, while there is a pull request.

use ensemblr_client::{ChecksView, GitStatusView};
use ensemblr_ui::type_ramp::TypeRamp as _;
use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, App, Entity, IntoElement, ParentElement as _, Styled as _, Window, div, px,
};
use gpui_component::button::ButtonVariants as _;
use gpui_component::{ActiveTheme as _, h_flex, v_flex};

use super::button;
use crate::command::review::ReviewCommand;
use crate::state::review::ReviewState;
use crate::strings::review::checks as words;
use crate::ui::review::parts;

/// Whether the local work a merge of the open pull request won't carry is
/// said beside the merge controls: then it is said only there.
fn notes_local_work(checks: &ChecksView) -> bool {
    checks.pr.is_some() && words::excluded(checks.git.uncommitted, checks.git.unpushed).is_some()
}

/// Local work a merge of the open pull request won't carry, said beside the
/// merge controls with the one way to bring it in: Commit and push while
/// files are uncommitted, else Push.
pub(super) fn local_work(
    review: &Entity<ReviewState>,
    checks: &ChecksView,
    cx: &App,
) -> Option<AnyElement> {
    checks.pr.as_ref()?;
    let said = words::excluded(checks.git.uncommitted, checks.git.unpushed)?;
    let (label, command) = if checks.git.uncommitted > 0 {
        (words::COMMIT_PUSH, ReviewCommand::CommitAndPush)
    } else {
        (words::PUSH, ReviewCommand::PushBranch)
    };
    Some(
        h_flex()
            .gap_2()
            .px_3()
            .py_2()
            .rounded_md()
            .bg(cx.theme().muted)
            .text_body()
            .child(div().flex_1().min_w_0().child(said))
            .child(button("pull-commit-push", label, command, review, cx).outline())
            .into_any_element(),
    )
}

/// The branch against its upstream and base, with Push and Commit and
/// push; only how far it is from its base while the local work is said
/// beside the merge controls.
pub(super) fn branch(
    review: &Entity<ReviewState>,
    checks: Option<&ChecksView>,
    _: &mut Window,
    cx: &App,
) -> AnyElement {
    let git = checks.map(|checks| checks.git.clone()).unwrap_or_default();
    let base = checks
        .and_then(|checks| checks.pr.as_ref())
        .map(|pr| pr.pr.base.as_str().to_owned())
        .or_else(|| {
            let state = review.read(cx);
            let workspace = state.shown().workspace?;
            let summary = state.app().read(cx).store().workspace(workspace)?;
            summary.base.as_ref().map(|base| base.as_str().to_owned())
        });
    let noted = checks.is_some_and(notes_local_work);
    v_flex()
        .px_3()
        .pb_2()
        .gap_1()
        .text_body()
        .children(facts(&git, base.as_deref(), noted, cx))
        .when(!noted, |section| {
            section.child(
                h_flex()
                    .pt_1()
                    .gap_2()
                    .child(
                        button(
                            "branch-push",
                            words::PUSH,
                            ReviewCommand::PushBranch,
                            review,
                            cx,
                        )
                        .outline(),
                    )
                    .child(
                        button(
                            "branch-commit",
                            words::COMMIT_PUSH,
                            ReviewCommand::CommitAndPush,
                            review,
                            cx,
                        )
                        .ghost(),
                    ),
            )
        })
        .into_any_element()
}

/// The branch's facts, a line each: without what is uncommitted and
/// unpushed when that is `noted` beside the merge controls.
fn fact_lines(git: &GitStatusView, base: Option<&str>, noted: bool) -> Vec<String> {
    let local = (!noted).then(|| {
        [
            words::uncommitted(git.uncommitted),
            words::unpushed(git.unpushed, git.upstream.as_deref()),
        ]
    });
    local
        .into_iter()
        .flatten()
        .chain(base.map(|base| words::against(base, git.ahead, git.behind)))
        .collect()
}

/// The branch's facts, a line each.
fn facts(git: &GitStatusView, base: Option<&str>, noted: bool, cx: &App) -> Vec<AnyElement> {
    let line = |text: String| {
        h_flex()
            .gap_2()
            .child(
                div()
                    .size(px(4.))
                    .rounded_full()
                    .bg(cx.theme().muted_foreground),
            )
            .child(div().font_features(parts::tnum()).child(text))
            .into_any_element()
    };
    fact_lines(git, base, noted).into_iter().map(line).collect()
}

#[cfg(test)]
mod tests {
    use ensemblr_client::GitStatusView;

    use super::fact_lines;

    fn git() -> GitStatusView {
        GitStatusView {
            uncommitted: 3,
            unpushed: 2,
            upstream: Some("origin/x".to_owned()),
            ahead: 6,
            behind: 1,
        }
    }

    #[test]
    fn local_work_said_beside_the_merge_isnt_said_again_under_branch() {
        let all = fact_lines(&git(), Some("main"), false);
        let noted = fact_lines(&git(), Some("main"), true);
        assert_eq!(all.len(), 3);
        assert_eq!(noted, all[2..]);
    }
}
