//! The folder browser (phase 19, ADR 0193): a dialog that shows another
//! Environment's disk, because the system's picker can only show this
//! Machine's. A breadcrumb over a list of what the folder holds, Choose in
//! the foot. With more than one Environment Ready, the choice of
//! Environment sits at the top.

use ensemblr_client::{FolderEntry, FolderEntryKind};
use ensemblr_core::EnvironmentId;
use ensemblr_ui::parts::Dense as _;
use ensemblr_ui::state::Fill;
use ensemblr_ui::tooltip::{Tip, Tipped as _};
use ensemblr_ui::type_ramp::TypeRamp as _;
use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, App, AppContext as _, Context, Entity, InteractiveElement as _, IntoElement,
    ParentElement as _, Render, SharedString, StatefulInteractiveElement as _, Styled as _,
    UniformListScrollHandle, Window, div, px, uniform_list,
};
use gpui_component::button::{Button, ButtonVariants as _};
use gpui_component::{
    ActiveTheme as _, Disableable as _, Icon, IconName, Selectable as _, Sizable as _,
    WindowExt as _, h_flex, v_flex,
};
use tokio::sync::oneshot;

use crate::model::folder_browser::{Listing, crumbs, shown};
use crate::state::app::AppState;
use crate::state::folders::{EnvChoice, FolderBrowser, Pick, Picked};
use crate::strings::folders as words;

/// A row of the list.
const ROW: f32 = ensemblr_ui::space::rows::ROW;

/// The most rows the list shows at once, each whole.
const VISIBLE: f32 = 8.;

/// Opens the browser on `env`'s disk; the user's choice goes to `answer`.
pub(crate) fn open(
    app: &Entity<AppState>,
    env: EnvironmentId,
    what: Pick,
    answer: oneshot::Sender<Option<Picked>>,
    window: &mut Window,
    cx: &mut App,
) {
    let browser = cx.new(|cx| FolderBrowser::new(app, env, what, answer, cx));
    show(&browser, window, cx);
}

/// Opens the dialog around `browser`.
pub(crate) fn show(browser: &Entity<FolderBrowser>, window: &mut Window, cx: &mut App) {
    let body = cx.new(|cx| Browse::new(browser, cx));
    let chooser = cx.new(|cx| Chooser::new(browser, cx));
    let title = {
        let state = browser.read(cx);
        words::title(state.what.folders, state.what.files)
    };
    ensemblr_ui::dialog::open(
        ensemblr_ui::dialog::Kind::Form,
        ensemblr_ui::dialog::Size::Medium,
        window,
        cx,
        move |dialog, _, _| {
            let foot = h_flex()
                .w_full()
                .justify_end()
                .gap_2()
                .child(
                    Button::new("dialog-cancel")
                        .dense()
                        .outline()
                        .label(words::CANCEL)
                        .on_click(|_, window, cx| window.close_dialog(cx)),
                )
                .child(chooser.clone())
                .children(ensemblr_ui::dialog::footer_mark())
                .into_any_element();
            (title.into(), dialog.child(body.clone()).footer(foot))
        },
    );
}

/// The Choose button, which follows what is chosen.
struct Chooser {
    browser: Entity<FolderBrowser>,
    _follows: gpui::Subscription,
}

impl Chooser {
    fn new(browser: &Entity<FolderBrowser>, cx: &mut Context<'_, Self>) -> Self {
        Self {
            browser: browser.clone(),
            _follows: cx.observe(browser, |_, _, cx| cx.notify()),
        }
    }
}

impl Render for Chooser {
    fn render(&mut self, _: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
        let state = self.browser.read(cx);
        let browser = self.browser.clone();
        Button::new("folder-choose")
            .dense()
            .primary()
            .label(state.what.accept)
            .disabled(!state.can_choose())
            .on_click(move |_, window, cx| {
                browser.update(cx, |browser, _| browser.choose());
                window.close_dialog(cx);
            })
    }
}

/// The dialog's body: a view over the browser's state.
struct Browse {
    browser: Entity<FolderBrowser>,
    scroll: UniformListScrollHandle,
    _follows: gpui::Subscription,
}

impl Browse {
    fn new(browser: &Entity<FolderBrowser>, cx: &mut Context<'_, Self>) -> Self {
        Self {
            browser: browser.clone(),
            scroll: UniformListScrollHandle::default(),
            _follows: cx.observe(browser, |_, _, cx| cx.notify()),
        }
    }
}

impl Render for Browse {
    fn render(&mut self, _: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
        let state = self.browser.read(cx);
        v_flex()
            .w_full()
            .gap_3()
            .when(state.envs.len() > 1, |body| {
                body.child(environments(&self.browser, cx))
            })
            .child(trail(&self.browser, cx))
            .child(list(&self.browser, &self.scroll, cx))
    }
}

/// What a click on an Environment's segment does.
pub(crate) type OnPick = std::rc::Rc<dyn Fn(EnvironmentId, &mut Window, &mut App)>;

/// Moves `current` to `env` unless it is there already or `busy`; whether it
/// moved. The dialogs that run on a chosen Environment start over only then.
pub(crate) fn move_to(current: &mut EnvironmentId, env: EnvironmentId, busy: bool) -> bool {
    if env == *current || busy {
        return false;
    }
    *current = env;
    true
}

/// An [`OnPick`] from `act`, which gives the closure its signature.
pub(crate) fn on_pick(act: impl Fn(EnvironmentId, &mut Window, &mut App) + 'static) -> OnPick {
    std::rc::Rc::new(act)
}

/// The Environments to choose among, one segment each, for the browser.
fn environments(browser: &Entity<FolderBrowser>, cx: &App) -> AnyElement {
    let state = browser.read(cx);
    let browser = browser.clone();
    segments(
        "folder-env",
        &state.envs,
        state.env,
        &on_pick(move |id, _, cx| {
            browser.update(cx, |browser, cx| browser.switch(id, cx));
        }),
    )
}

/// One segment for each of `choices`, `current` marked; `pick` gets the one
/// clicked. The browser and the flows that put a Project on an Environment
/// share it, each under its own `prefix` for element ids.
pub(crate) fn segments(
    prefix: &'static str,
    choices: &[EnvChoice],
    current: EnvironmentId,
    pick: &OnPick,
) -> AnyElement {
    h_flex()
        .gap_1()
        .children(choices.iter().map(|choice| {
            let (id, pick) = (choice.id, pick.clone());
            Button::new(SharedString::from(format!("{prefix}-{}", choice.id)))
                .dense()
                .ghost()
                .selected(choice.id == current)
                .label(choice.name.clone())
                .on_click(move |_, window, cx| pick(id, window, cx))
        }))
        .into_any_element()
}

/// The breadcrumb, Up, and the switch for hidden names.
fn trail(browser: &Entity<FolderBrowser>, cx: &App) -> AnyElement {
    let state = browser.read(cx);
    let parent = state
        .anchor
        .as_ref()
        .and_then(|anchor| anchor.parent.clone());
    let steps = state
        .anchor
        .as_ref()
        .map(|anchor| crumbs(&anchor.path, &state.home))
        .unwrap_or_default();
    let last = steps.len().saturating_sub(1);
    let up = {
        let browser = browser.clone();
        Button::new("folder-up")
            .dense()
            .ghost()
            .icon(IconName::ArrowUp)
            .disabled(parent.is_none())
            .tip(Tip::new(words::UP))
            .on_click(move |_, _, cx| {
                if let Some(parent) = parent.clone() {
                    browser.update(cx, |browser, cx| browser.go(Some(parent), cx));
                }
            })
    };
    let hidden = {
        let browser = browser.clone();
        Button::new("folder-hidden")
            .dense()
            .ghost()
            .icon(if state.hidden {
                IconName::EyeOff
            } else {
                IconName::Eye
            })
            .selected(state.hidden)
            .tip(Tip::new(if state.hidden {
                words::HIDE_HIDDEN
            } else {
                words::SHOW_HIDDEN
            }))
            .on_click(move |_, _, cx| browser.update(cx, FolderBrowser::toggle_hidden))
    };
    h_flex()
        .w_full()
        .gap_1()
        .items_center()
        .child(up)
        .child(
            h_flex()
                .flex_1()
                .min_w_0()
                .gap_1()
                .items_center()
                .overflow_hidden()
                .children(
                    steps
                        .into_iter()
                        .enumerate()
                        .flat_map(|(at, (name, path))| {
                            let browser = browser.clone();
                            // Where it is stays plain text: nothing to go to.
                            let step = if at == last {
                                div()
                                    .px_2()
                                    .text_body()
                                    .font_weight(gpui::FontWeight::SEMIBOLD)
                                    .child(name)
                                    .into_any_element()
                            } else {
                                Button::new(SharedString::from(format!("folder-step-{at}")))
                                    .dense()
                                    .ghost()
                                    .label(name)
                                    .on_click(move |_, _, cx| {
                                        let path = path.clone();
                                        browser
                                            .update(cx, |browser, cx| browser.go(Some(path), cx));
                                    })
                                    .into_any_element()
                            };
                            let rule = (at > 0).then(|| {
                                Icon::new(IconName::ChevronRight)
                                    .small()
                                    .text_color(cx.theme().muted_foreground)
                                    .into_any_element()
                            });
                            rule.into_iter().chain([step])
                        }),
                ),
        )
        .child(hidden)
        .into_any_element()
}

/// What the folder holds, or why it shows nothing.
fn list(browser: &Entity<FolderBrowser>, scroll: &UniformListScrollHandle, cx: &App) -> AnyElement {
    let state = browser.read(cx);
    let frame = || {
        v_flex()
            .w_full()
            .h(px(ROW * VISIBLE))
            .p_1()
            .border_1()
            .border_color(cx.theme().border)
            .rounded(cx.theme().radius_lg)
    };
    let message = |icon: IconName, text: SharedString| {
        frame()
            .items_center()
            .justify_center()
            .gap_2()
            .text_body()
            .text_color(cx.theme().muted_foreground)
            .child(Icon::new(icon))
            .child(text)
            .into_any_element()
    };
    let listing = match &state.listing {
        Listing::Loading => return message(IconName::Folder, words::LOADING.into()),
        Listing::Failed(why) => return message(IconName::TriangleAlert, why.clone().into()),
        Listing::Ready(listing) => listing,
    };
    let rows: Vec<FolderEntry> = shown(&listing.entries, state.hidden)
        .into_iter()
        .cloned()
        .collect();
    if rows.is_empty() {
        return message(IconName::FolderOpen, words::EMPTY.into());
    }
    let (chosen, here) = (state.chosen.clone(), listing.path.clone());
    let wanted = (state.what.folders, state.what.files);
    let rows = std::rc::Rc::new(rows);
    let count = rows.len();
    let browser = browser.clone();
    let scroll = scroll.clone();
    frame()
        .relative()
        .child(
            uniform_list("folder-rows", count, move |range, _, cx| {
                range
                    .filter_map(|at| Some((at, rows.get(at)?.clone())))
                    .map(|(at, entry)| {
                        let picked = chosen.contains(&here.join(&entry.name));
                        row(at, &entry, picked, wanted, &browser, cx)
                    })
                    .collect()
            })
            .size_full()
            .track_scroll(&scroll),
        )
        .child(ensemblr_ui::scrollbars::pane_edge(&scroll))
        .into_any_element()
}

/// One entry: its icon and name; a click chooses it, a double click goes
/// into a folder. Files stay quiet when only folders are asked for.
fn row(
    at: usize,
    entry: &FolderEntry,
    picked: bool,
    (folders, files): (bool, bool),
    browser: &Entity<FolderBrowser>,
    cx: &App,
) -> AnyElement {
    let is_file = entry.kind == FolderEntryKind::File;
    let wanted = if is_file { files } else { folders };
    let icon = match entry.kind {
        FolderEntryKind::Folder => IconName::Folder,
        FolderEntryKind::File => IconName::File,
        FolderEntryKind::Link => IconName::FolderOpen,
    };
    let (browser, target) = (browser.clone(), entry.clone());
    div()
        .id(SharedString::from(format!("folder-row-{at}")))
        .w_full()
        .h(px(ROW))
        .px_2()
        .flex()
        .items_center()
        .gap_2()
        .rounded(cx.theme().radius)
        .cursor_pointer()
        .when(picked, |row| row.bg(Fill::Selected.color(cx)))
        .when(!picked, |row| {
            row.hover(|row| row.bg(Fill::Hover.color(cx)))
        })
        .on_click(move |click, _, cx| {
            browser.update(cx, |browser, cx| {
                if click.click_count() > 1 {
                    browser.open(&target, cx);
                } else if wanted {
                    browser.select(&target, cx);
                }
            });
        })
        .child(Icon::new(icon).small().text_color(if is_file {
            cx.theme().muted_foreground
        } else {
            cx.theme().foreground
        }))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .truncate()
                .text_body()
                .when(is_file && !files, |name| {
                    name.text_color(cx.theme().muted_foreground)
                })
                .child(entry.name.clone()),
        )
        .into_any_element()
}
