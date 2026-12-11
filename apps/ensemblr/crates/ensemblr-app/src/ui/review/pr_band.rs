//! The pull request's band, in the title band for the shown Workspace on
//! GitHub (ADR 0150, 0155): one capsule as tall as the band's buttons,
//! tinted for the pull request's tone, holding its number as a chip that
//! opens it on GitHub, its deployment preview's chip with the provider's
//! mark, its state in words, its next action and a ⋮ of the rest, drawn
//! only when the menu has something in it. A merged pull request offers
//! Continue, then Archive…. While the Workspace's agents work, or the
//! Workspace itself is busy, a spinner holds the actions' place. As the
//! window narrows the preview's chip goes first, then the state's words;
//! the PR chip and the actions stay. The rules are
//! `model::review::checks`'s; the merge and refresh failures show at the
//! Checks tab's top.

use ensemblr_client::ChecksView;
use ensemblr_core::WorkspaceId;
use ensemblr_core::forge::Forge;
use ensemblr_core::review::pr::{PrPill, PrSnapshot};
use ensemblr_ui::menu::{Menu, Row};
use ensemblr_ui::probe::Probe as _;
use ensemblr_ui::tooltip::Tipped as _;
use ensemblr_ui::type_ramp::TypeRamp as _;
use gpui::prelude::FluentBuilder as _;
use gpui::{
    Anchor, AnyElement, App, Entity, FontWeight, Hsla, InteractiveElement as _, IntoElement,
    MouseButton, ParentElement as _, SharedString, StatefulInteractiveElement as _, Styled as _,
    div, px,
};
use gpui_component::button::{Button, ButtonCustomVariant, ButtonVariants as _};
use gpui_component::menu::DropdownMenu as _;
use gpui_component::{ActiveTheme as _, Disableable as _, Icon, IconName, Sizable as _, h_flex};

use super::{commands, parts};
use crate::command::review::ReviewCommand;
use crate::command::{CommandId, handlers};
use crate::model::review::checks::{
    BandTone, BandWords, Next, Primary, band_shows, band_tone, band_words, extras, forge_of, next,
    primary,
};
use crate::model::review::deployment::Provider;
use crate::state::app::AppState;
use crate::state::review::ReviewState;
use crate::strings::review::checks as words;

/// The capsule's height: the title band's buttons', and Open in's beside it.
pub(crate) const BAND: f32 = 30.;
/// The height of what sits inside it: its buttons, chip and spinner.
const ACTION: f32 = 24.;
/// The space between the capsule's edge and what it holds, its 1 px
/// border aside, so the corners inside follow its own.
const INSET: f32 = (BAND - ACTION) / 2. - 1.;
/// Below this window width the deployment preview's chip leaves the band:
/// the Checks tab's Preview row still opens it.
const PREVIEW_FROM: f32 = 1200.;
/// Below this one the state's words leave it too, and the PR chip's
/// tooltip says the state instead (the design language's narrowest title
/// band rule, §3.2).
const WORDS_FROM: f32 = 1100.;
/// The side of a mark inside a chip.
const MARK: f32 = 14.;
/// How much of a merged pull request's purple the capsule's fill keeps.
const MERGED_TINT: f32 = 0.18;
/// How much of green or red it keeps: at the purple's 18%, the light
/// theme's red words would read under 4.5:1.
const TINT: f32 = 0.12;
/// How much of its tone the capsule's edge, and Continue's, keep.
const EDGE: f32 = 0.7;
/// How much of its tone the preview chip's outline keeps: quieter than the
/// capsule's own edge, which it sits inside.
const PREVIEW_EDGE: f32 = 0.35;
/// The pull request icon on Create PR and Mark ready.
const PR_ICON: &str = "icons/git-pull-request.svg";

/// The capsule's corner radius: the theme's plus the space to what it
/// holds, so the corners inside follow its own. Open in beside it takes
/// the same, so the two read as one row of controls.
pub(crate) fn corner(cx: &App) -> gpui::Pixels {
    cx.theme().radius + px(INSET + 1.)
}

/// The band for `review`'s Workspace in a window `width` wide; nothing
/// outside GitHub, before GitHub answered, or with no PR and nothing to
/// make one from ([`band_shows`]).
pub(crate) fn band(review: &Entity<ReviewState>, width: f32, cx: &App) -> Option<AnyElement> {
    let state = review.read(cx);
    let checks = state
        .shown()
        .checks
        .as_deref()
        .filter(|checks| band_shows(checks))?;
    let workspace = state.shown().workspace?;
    let app = state.app().read(cx);
    let working = app.store().turns_running(workspace);
    let busy = app.standing(workspace).busy();
    let forge = forge_of(Some(checks));
    let tone = ui_tone(band_tone(checks));
    let standing = band_words(checks);
    let state_words = standing.map(words::band_words);
    let shows_words = width >= WORDS_FROM;
    let (fill, edge) = frame(tone, cx);
    let to = Target {
        review,
        app: state.app(),
        workspace,
        forge,
    };
    Some(
        h_flex()
            .id("pr-band")
            .probe("pr-band")
            .flex_none()
            .mx_1()
            .h(px(BAND))
            .p(px(INSET))
            .gap_1()
            .items_center()
            .rounded(corner(cx))
            .border_1()
            .border_color(edge)
            .bg(fill)
            .children(checks.pr.as_ref().map(|pr| {
                let tip = if shows_words { None } else { state_words };
                chip(pr, forge, tone, tip, cx)
            }))
            .children(
                checks
                    .deployment
                    .as_deref()
                    .filter(|_| width >= PREVIEW_FROM)
                    .map(|url| preview_chip(url, tone, cx)),
            )
            .when_some(state_words.filter(|_| shows_words), |band, said| {
                band.child(
                    div()
                        .flex_none()
                        .px_1()
                        .whitespace_nowrap()
                        .text_body()
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(state_ink(standing, tone, cx))
                        .child(said),
                )
            })
            .children(actions(&to, primary(next(checks), working, busy), cx))
            .children(more(review, checks, working))
            .into_any_element(),
    )
}

/// What the band's buttons act on.
struct Target<'a> {
    review: &'a Entity<ReviewState>,
    app: &'a Entity<AppState>,
    workspace: WorkspaceId,
    forge: Option<Forge>,
}

/// The capsule's fill and edge for `tone`: the tone's tint and a strong
/// edge of it, or a raised control's neutral fill and edge, as Open in's.
fn frame(tone: parts::Tone, cx: &App) -> (Hsla, Hsla) {
    let hues = ensemblr_ui::theme::hues(cx);
    match tone {
        parts::Tone::Merged => (hues.merged.opacity(MERGED_TINT), hues.merged.opacity(EDGE)),
        parts::Tone::Finished => (hues.finished.opacity(TINT), hues.finished.opacity(EDGE)),
        parts::Tone::Failed => (hues.failed.opacity(TINT), hues.failed.opacity(EDGE)),
        parts::Tone::Needs => (hues.attention.opacity(TINT), hues.attention.opacity(EDGE)),
        parts::Tone::Neutral => (
            ensemblr_ui::chrome::raised_fill_color(cx),
            ensemblr_ui::chrome::raised_edge(cx),
        ),
    }
}

/// The tone's ink, for the chip: its hue as text, or the foreground.
fn tone_ink(tone: parts::Tone, cx: &App) -> Hsla {
    let hues = ensemblr_ui::theme::hues(cx);
    match tone {
        parts::Tone::Merged => hues.merged,
        parts::Tone::Finished => hues.finished_text,
        parts::Tone::Failed => hues.failed_text,
        parts::Tone::Needs => hues.attention_text,
        parts::Tone::Neutral => cx.theme().foreground,
    }
}

/// The band's [`BandTone`] as the shared tones draw it: amber is the
/// attention hue (ADR 0138).
const fn ui_tone(tone: BandTone) -> parts::Tone {
    match tone {
        BandTone::Neutral => parts::Tone::Neutral,
        BandTone::Pending => parts::Tone::Needs,
        BandTone::Blocked => parts::Tone::Failed,
        BandTone::Ready => parts::Tone::Finished,
        BandTone::Merged => parts::Tone::Merged,
    }
}

/// The state's ink: the band's tone's, but muted once closed.
fn state_ink(said: Option<BandWords>, tone: parts::Tone, cx: &App) -> Hsla {
    match said {
        Some(BandWords::Pill(PrPill::Closed)) => cx.theme().muted_foreground,
        _ => tone_ink(tone, cx),
    }
}

/// The pull request's number in its tone's ink with the external mark; a
/// click opens it on GitHub. Its press is its own, not the band's move.
/// `state`: the state's words, for the tooltip, while the band hides them.
fn chip(
    pr: &PrSnapshot,
    forge: Option<Forge>,
    tone: parts::Tone,
    state: Option<&'static str>,
    cx: &App,
) -> impl IntoElement {
    let ink = tone_ink(tone, cx);
    let hover = match tone {
        parts::Tone::Neutral | parts::Tone::Needs => parts::hover_fill(cx),
        _ => ensemblr_ui::state::tint(ink).hover,
    };
    let tip: SharedString = match state {
        Some(state) => words::state_open_on_forge(state, forge).into(),
        None => words::open_on_forge(forge).into(),
    };
    let url = pr.pr.url.clone();
    h_flex()
        .id("pr-chip")
        .probe("pr-chip")
        .flex_none()
        .h(px(ACTION))
        .px_2()
        .gap_1()
        .rounded(cx.theme().radius)
        .text_color(ink)
        .cursor_pointer()
        .hover(move |style| style.bg(hover))
        .on_mouse_down(MouseButton::Left, |_, window, cx| {
            window.prevent_default();
            cx.stop_propagation();
        })
        .child(
            div()
                .text_small()
                .font_weight(FontWeight::SEMIBOLD)
                .font_family(cx.theme().mono_font_family.clone())
                .font_features(parts::tnum())
                .child(format!(
                    "{}{}",
                    if forge == Some(Forge::Gitlab) {
                        '!'
                    } else {
                        '#'
                    },
                    pr.pr.number
                )),
        )
        .child(Icon::new(IconName::ExternalLink).size_3())
        .tip(tip)
        .on_click(move |_, _, cx| cx.open_url(&url))
}

/// The deployment preview at `url` as a small outlined chip with its
/// provider's mark, Vercel's or Netlify's in their own colours, else a
/// globe (the PR chip beside it already wears the external link); a click
/// opens it. Its press is its own.
fn preview_chip(url: &str, tone: parts::Tone, cx: &App) -> impl IntoElement {
    let provider = crate::model::review::deployment::provider(url);
    let mark = match provider {
        Provider::Vercel => ensemblr_ui::file_icon::file("vercel.json")
            .render(px(MARK))
            .into_any_element(),
        Provider::Netlify => ensemblr_ui::file_icon::file("netlify.toml")
            .render(px(MARK))
            .into_any_element(),
        Provider::Other => Icon::default()
            .path("icons/globe.svg")
            .size(px(MARK))
            .text_color(cx.theme().muted_foreground)
            .into_any_element(),
    };
    let (edge, hover) = match tone {
        parts::Tone::Neutral | parts::Tone::Needs => {
            (ensemblr_ui::chrome::raised_edge(cx), parts::hover_fill(cx))
        }
        _ => {
            let ink = tone_ink(tone, cx);
            (
                ink.opacity(PREVIEW_EDGE),
                ensemblr_ui::state::tint(ink).hover,
            )
        }
    };
    let url = url.to_owned();
    div()
        .id("pr-preview")
        .probe("pr-preview")
        .flex_none()
        .size(px(ACTION))
        .flex()
        .items_center()
        .justify_center()
        .rounded(cx.theme().radius)
        .border_1()
        .border_color(edge)
        .cursor_pointer()
        .hover(move |style| style.bg(hover))
        .on_mouse_down(MouseButton::Left, |_, window, cx| {
            window.prevent_default();
            cx.stop_propagation();
        })
        .child(mark)
        .tip(words::open_preview(provider))
        .on_click(move |_, _, cx| cx.open_url(&url))
}

/// The actions' slot for `slot`: the next action's button (Continue and
/// Archive… once merged), or a spinner while the agents or the Workspace
/// are busy.
fn actions(to: &Target<'_>, slot: Option<Primary>, cx: &App) -> Vec<AnyElement> {
    let next = match slot {
        None => return Vec::new(),
        Some(Primary::AgentsWorking) => {
            return vec![waiting(
                "pr-agents-working",
                words::AGENTS_WORKING.get(),
                cx,
            )];
        }
        Some(Primary::Busy(busy)) => {
            return vec![waiting(
                "pr-busy",
                crate::strings::work_state::doing(busy),
                cx,
            )];
        }
        Some(Primary::Act(next)) => next,
    };
    let (id, label, command, icon): (_, SharedString, _, _) = match next {
        Next::NotGithub => return Vec::new(),
        Next::Archive => {
            return vec![
                continue_button(to, cx).into_any_element(),
                archive_button(to, cx).into_any_element(),
            ];
        }
        Next::Closed => return vec![archive_button(to, cx).into_any_element()],
        Next::Create => (
            "pr-create",
            words::create_pr(to.forge).into(),
            ReviewCommand::CreateOrUpdatePr,
            Some(PR_ICON),
        ),
        Next::CommitPush => (
            "pr-commit-push",
            words::COMMIT_PUSH.get().into(),
            ReviewCommand::CommitAndPush,
            None,
        ),
        Next::Push => (
            "pr-push",
            words::PUSH.get().into(),
            ReviewCommand::PushBranch,
            None,
        ),
        Next::MarkReady => (
            "pr-ready",
            words::MARK_READY.get().into(),
            ReviewCommand::MarkPrReady,
            Some(PR_ICON),
        ),
        Next::Fix => (
            "pr-fix",
            words::FIX.get().into(),
            ReviewCommand::FixErrors,
            None,
        ),
        Next::Resolve => (
            "pr-resolve",
            words::RESOLVE.get().into(),
            ReviewCommand::ResolveConflicts,
            None,
        ),
        Next::Merge | Next::Wait => (
            "pr-merge",
            words::MERGE.get().into(),
            ReviewCommand::MergePr,
            None,
        ),
    };
    let on = !to.review.read(cx).busy();
    let review = to.review.clone();
    let button = sized(Button::new(id))
        .probe(id)
        .label(label)
        .when_some(icon, |button, icon| button.icon(Icon::default().path(icon)))
        .on_click(move |_, window, cx| commands::run(command, &review, window, cx));
    // Merge… only outlined while the checks run: merging then is a choice.
    let button = if next == Next::Wait {
        button.outline().disabled(!on)
    } else {
        parts::neutral_primary(button, on, cx)
    };
    vec![button.into_any_element()]
}

/// A button at the capsule's inner height.
fn sized(button: Button) -> Button {
    button.small().h(px(ACTION)).flex_none()
}

/// Continue, a merged pull request's first action: an outline in the
/// merged purple with a dashed edge, which moves the Workspace onto a new
/// branch from its updated base (ADR 0156).
fn continue_button(to: &Target<'_>, cx: &App) -> Button {
    let purple = ensemblr_ui::theme::hues(cx).merged;
    let (edge, tint) = (purple.opacity(EDGE), ensemblr_ui::state::tint(purple));
    let (app, workspace) = (to.app.clone(), to.workspace);
    sized(Button::new("pr-continue"))
        .probe("pr-continue")
        .icon(Icon::default().path("icons/fast-forward.svg"))
        .label(words::CONTINUE)
        .tip(words::CONTINUE_TIP)
        // Under the pointer the variant draws its colour as the edge, so
        // the colour is the edge's: the dashed edge keeps its strength.
        .custom(
            ButtonCustomVariant::new(cx)
                .color(edge)
                .foreground(purple)
                .hover(tint.hover)
                .active(tint.pressed),
        )
        .bg(gpui::transparent_black())
        .border_1()
        .border_dashed()
        .border_color(edge)
        .on_click(move |_, window, cx| {
            let handle = Some(window.window_handle());
            app.update(cx, |app, cx| {
                app.continue_workspace(workspace, handle, cx).detach();
            });
        })
}

/// Archive…, a merged pull request's primary: the sidebar's dialog.
fn archive_button(to: &Target<'_>, cx: &App) -> Button {
    let (app, workspace) = (to.app.clone(), to.workspace);
    let button = sized(Button::new("pr-archive"))
        .probe("pr-archive")
        .icon(Icon::default().path("icons/archive.svg"))
        .label(crate::strings::commands::button_label(
            CommandId::ArchiveWorkspace,
        ))
        .on_click(move |_, window, cx| {
            handlers::run(CommandId::ArchiveWorkspace, &app, workspace, window, cx);
        });
    parts::neutral_primary(button, true, cx)
}

/// A spinner in the actions' place, saying why in its tooltip.
fn waiting(id: &'static str, why: &'static str, cx: &App) -> AnyElement {
    div()
        .id(id)
        .probe(id)
        .flex_none()
        .h(px(ACTION))
        .px_2()
        .flex()
        .items_center()
        .tip(why)
        .child(ensemblr_ui::status_mark::spinner(
            14.,
            cx.theme().muted_foreground,
        ))
        .into_any_element()
}

/// The band's ⋮: the rest of the pull request's actions, only when there
/// are some. A row waits while a request is on its way, and a merge or
/// pull request row while the Workspace's agents are `working`.
fn more(
    review: &Entity<ReviewState>,
    checks: &ChecksView,
    working: bool,
) -> Option<impl IntoElement> {
    let extras = extras(checks);
    let forge = forge_of(Some(checks));
    if extras.is_empty() {
        return None;
    }
    let review = review.clone();
    Some(
        Button::new("pr-more")
            .probe("pr-more")
            .ghost()
            .small() // under the floor: 24 px, as the band's other actions
            .size(px(ACTION))
            .flex_none()
            .icon(IconName::EllipsisVertical)
            .tip(words::MORE_ACTIONS)
            .dropdown_menu_with_anchor(Anchor::TopRight, move |menu, window, cx| {
                let state = review.read(cx);
                let busy = state.busy();
                let rows = extras.iter().map(|&extra| {
                    let review = review.clone();
                    let command = extra.command();
                    Row::new(words::menu_row(extra, forge))
                        .disabled(busy || extra.waits(working))
                        .on_click(move |_, window, cx| {
                            commands::run(command, &review, window, cx);
                        })
                });
                Menu::new().rows(rows).build(menu, window, cx)
            }),
    )
}

/// What the band shows from the review side, to draw the title band again
/// only when it changed: the pull request, and whether a request is on its
/// way. The review side notifies for every diff and comment.
pub(crate) type Seen = (Option<Box<ChecksView>>, bool);

/// [`Seen`] now, for `review`.
pub(crate) fn seen(review: &Entity<ReviewState>, cx: &App) -> Seen {
    let state = review.read(cx);
    (state.shown().checks.clone(), state.busy())
}
