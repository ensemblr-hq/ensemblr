//! Git status in Checks: a 28 px line a fact, the branch against its
//! upstream and base, each with the one action that moves it (Commit and
//! push, Push) at its end; then the deployment preview in the same style.

use ensemblr_client::{ChecksView, GitStatusView};
use ensemblr_core::review::pr::PrState;
use ensemblr_ui::type_ramp::TypeRamp as _;
use gpui::{
    AnyElement, App, Entity, FontWeight, IntoElement, ParentElement as _, Styled as _, div, px,
};
use gpui_component::button::Button;
use gpui_component::{ActiveTheme as _, Icon, IconName, h_flex, v_flex};

use super::button;
use crate::command::review::ReviewCommand;
use crate::state::review::ReviewState;
use crate::strings::review::checks as words;
use crate::ui::review::parts;

/// A line's action: its probe id, its words and its command.
type Action = (&'static str, &'static str, ReviewCommand);

/// One fact of Git status and what moves it.
#[derive(Debug, PartialEq, Eq)]
struct Fact {
    text: String,
    action: Option<Action>,
}

/// Git status's lines.
pub(super) fn branch(
    review: &Entity<ReviewState>,
    checks: Option<&ChecksView>,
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
    v_flex()
        .children(facts(&git, base.as_deref()).into_iter().map(|fact| {
            let end = fact
                .action
                .map(|(id, label, command)| button(id, label, command, review, cx));
            line(fact.text, end, cx)
        }))
        .into_any_element()
}

/// The branch's facts: what is uncommitted, then unpushed, each with its
/// action, or that nothing is; then how far it is from its base.
fn facts(git: &GitStatusView, base: Option<&str>) -> Vec<Fact> {
    let mut facts = Vec::new();
    if git.uncommitted > 0 {
        facts.push(Fact {
            text: words::uncommitted(git.uncommitted),
            action: Some((
                "branch-commit",
                words::COMMIT_PUSH.get(),
                ReviewCommand::CommitAndPush,
            )),
        });
    }
    if git.unpushed > 0 || git.upstream.is_none() {
        facts.push(Fact {
            text: words::unpushed(git.unpushed, git.upstream.as_deref()),
            action: Some(("branch-push", words::PUSH.get(), ReviewCommand::PushBranch)),
        });
    }
    if facts.is_empty() {
        facts.push(Fact {
            text: words::uncommitted(0),
            action: None,
        });
    }
    facts.extend(base.map(|base| Fact {
        text: words::against(base, git.ahead, git.behind),
        action: None,
    }));
    facts
}

/// One 28 px line: a quiet circle, the words, a subtle action at its end.
fn line(text: impl Into<gpui::SharedString>, end: Option<Button>, cx: &App) -> AnyElement {
    h_flex()
        .h(px(parts::ROW))
        .px_3()
        .gap_2()
        .text_small()
        .child(
            Icon::default()
                .path("icons/circle.svg")
                .size_3()
                .flex_none()
                .text_color(cx.theme().muted_foreground),
        )
        .child(
            div()
                .flex_1()
                .min_w_0()
                .truncate()
                .font_weight(FontWeight::MEDIUM)
                .font_features(parts::tnum())
                .child(text.into()),
        )
        .children(end.map(|button| parts::subtle(button, cx)))
        .into_any_element()
}

/// The deployment preview, a line like Git status's with Open preview.
pub(super) fn preview(checks: Option<&ChecksView>, cx: &App) -> AnyElement {
    let Some(url) = checks.and_then(|checks| checks.deployment.clone()) else {
        return gpui::Empty.into_any_element();
    };
    let open = Button::new("preview-open")
        .icon(Icon::new(IconName::ExternalLink))
        .label(words::OPEN_PREVIEW)
        .on_click(move |_, _, cx| cx.open_url(&url));
    let open = ensemblr_ui::parts::Dense::dense(open);
    line(words::PREVIEW, Some(open), cx)
}

/// Update pull request, at Git status's heading while one is open.
pub(super) fn update_pr(
    review: &Entity<ReviewState>,
    checks: Option<&ChecksView>,
    cx: &App,
) -> Option<impl IntoElement> {
    let open = checks
        .and_then(|checks| checks.pr.as_ref())
        .is_some_and(|pr| matches!(pr.state, PrState::Draft | PrState::Open));
    open.then(|| {
        parts::subtle(
            button(
                "branch-update-pr",
                words::update_pr(crate::model::review::checks::forge_of(checks)),
                ReviewCommand::CreateOrUpdatePr,
                review,
                cx,
            ),
            cx,
        )
    })
}

#[cfg(test)]
mod tests {
    use ensemblr_client::GitStatusView;

    use super::facts;
    use crate::command::review::ReviewCommand;

    fn git(uncommitted: u32, unpushed: u32) -> GitStatusView {
        GitStatusView {
            uncommitted,
            unpushed,
            upstream: Some("origin/x".to_owned()),
            ahead: 6,
            behind: 1,
            head: None,
        }
    }

    #[test]
    fn git_status_offers_the_action_each_fact_needs() {
        let both = facts(&git(3, 2), Some("main"));
        let actions: Vec<_> = both.iter().map(|fact| fact.action.map(|a| a.2)).collect();
        assert_eq!(
            actions,
            [
                Some(ReviewCommand::CommitAndPush),
                Some(ReviewCommand::PushBranch),
                None,
            ]
        );
        assert_eq!(both[2].text, "6 ahead, 1 behind main");
    }

    #[test]
    fn a_clean_branch_says_nothing_is_uncommitted() {
        let clean = facts(&git(0, 0), None);
        assert_eq!(clean.len(), 1);
        assert_eq!(clean[0].text, "Nothing uncommitted");
        assert_eq!(clean[0].action, None);
    }
}
