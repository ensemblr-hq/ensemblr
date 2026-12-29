//! The Issues view: the list and detail of every Tracker account's issues,
//! and the linked-issue label in the title band.

mod detail;
mod editor;
mod list;
pub(crate) mod pickers;
mod pictures;
mod rows;
mod strip;
mod toolbar;

use ensemblr_client::integrations::IssueDetail;
use ensemblr_core::integrations::TrackerKey;
use ensemblr_ui::language::FollowsLanguage as _;
use ensemblr_ui::parts::Dense as _;
use ensemblr_ui::settings_parts::note;
use ensemblr_ui::tooltip::Tipped as _;
use ensemblr_ui::type_ramp::TypeRamp as _;
use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, App, AppContext as _, Context, Entity, FocusHandle, FontWeight,
    InteractiveElement as _, IntoElement, ParentElement as _, Render, ScrollStrategy, SharedString,
    Styled as _, Subscription, UniformListScrollHandle, Window, div, px,
};
use gpui_component::button::{Button, ButtonVariants as _};
use gpui_component::input::{Escape, Input, InputEvent, InputState, TextareaState};
use gpui_component::text::TextViewState;
use gpui_component::{
    ActiveTheme as _, Disableable as _, Icon, IconName, Sizable as _, h_flex, v_flex,
};

use crate::command::integrations::{ISSUES_CONTEXT, IntegrationsCommand};
use crate::model::View;
use crate::model::issues::{IssuesModel, LinkedIssue};
use crate::state::app::AppState;
use crate::state::layout::Layout;
use crate::strings::integrations::linear as words;
use crate::ui::fixed_top::FixedTop;

use self::strip::FilterStrip;

/// The list's toolbar's height.
const TOOLBAR: f32 = 44.;
const LIST_WIDTH: f32 = 318.;
/// The widest the issue reads, as an answer does.
const READING: f32 = ensemblr_ui::timeline::READING_WIDTH;

/// What the Issues view's strip says: a Linear sign-in that failed, else
/// which accounts `model`'s list left out, else a tracker's notice.
pub(crate) fn notice_text(model: &IssuesModel) -> Option<String> {
    model
        .linear_failure
        .clone()
        .or_else(|| model.narrowed_message())
        .or_else(|| model.notice.clone())
        .or_else(|| model.kaneo_notice.clone())
}

/// Below this window width an open issue replaces the list, which a
/// "Back to issues" control brings back; the list and the issue side by
/// side would leave the issue a narrow third column.
const SIDE_BY_SIDE: f32 = 1100.;
/// Whether the issue list shows beside the detail pane at `width`.
fn list_shown(width: f32, open: bool) -> bool {
    !(open && width < SIDE_BY_SIDE)
}

const ROW_HEIGHT: f32 = ensemblr_ui::space::rows::TWO_LINE;

/// Linear's cached centre-region view.
pub(crate) struct IssuesView {
    /// The toolbar and the banners under it.
    top: FixedTop,
    /// The search box over the list.
    search_top: FixedTop,
    /// The way back from an issue that hides the list.
    back_top: FixedTop,
    /// The open issue's identity row with Open in Linear and Edit, and the
    /// room above it.
    head_top: FixedTop,
    app: Entity<AppState>,
    layout: Entity<Layout>,
    fields: Option<EditorFields>,
    /// The search box, made when the view first has a window.
    search: Option<SearchField>,
    /// Where the Find shortcut's context lives: the view takes it each time
    /// it is shown.
    focus: FocusHandle,
    /// The view drew since it was last shown, so it has taken the keyboard.
    shown: bool,
    /// The model's `find` this view last answered.
    found: u64,
    /// The shown description, parsed once per text so a selection holds.
    body: Option<(String, Entity<TextViewState>)>,
    /// The issue list's scroll, which a jump to an issue moves.
    list_scroll: UniformListScrollHandle,
    /// The model's `reveal` this view last scrolled to.
    revealed: u64,
    /// The toolbar's filters, which scroll sideways.
    strip: FilterStrip,
    _app: Subscription,
}

struct SearchField {
    input: Entity<InputState>,
    /// Typing moves the app's search on.
    _typed: Subscription,
}

struct EditorFields {
    key: TrackerKey,
    /// The forge issue they were filled from, which a rename keeps.
    forge: Option<ensemblr_core::forge::ForgeIssue>,
    title: Entity<InputState>,
    description: Entity<TextareaState>,
    /// The description somebody else saved since, and the field that shows
    /// it, to read and copy from.
    theirs: Option<(String, Entity<TextareaState>)>,
    /// Enter in the title saves it.
    _enter: Subscription,
    /// Typing in either field moves the draft on.
    _changes: [Subscription; 2],
}

impl std::fmt::Debug for IssuesView {
    /// Writes a redacted view summary to `f`, returning its formatting result.
    /// # Errors
    /// Returns an error when the formatter refuses the output.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("IssuesView").finish_non_exhaustive()
    }
}

impl IssuesView {
    /// How far down Linear's fixed top reaches in a window `width` wide,
    /// read with `cx`: its toolbar, the banners under it and then, while the
    /// list shows, the search box over it, else the way back and the open
    /// issue's actions. None until each of those has drawn. A toast floats
    /// below it.
    pub(crate) fn top_height(&self, width: f32, cx: &App) -> Option<f32> {
        let model = self.app.read(cx).issues();
        let open = model.detail.is_some();
        let under = if !list_shown(width, open) {
            self.back_top.height()? + self.head_top.height()?
        } else if model.offers_in_view(|capabilities| capabilities.search) {
            self.search_top.height()?
        } else {
            0.
        };
        Some(self.top.height()? + under)
    }

    /// Follows the app model; the command loads rows when the view opens.
    ///
    /// `revealed` starts at none, so a jump made before this view opened still
    /// scrolls to its issue.
    pub(crate) fn new(
        app: Entity<AppState>,
        layout: Entity<Layout>,
        cx: &mut Context<'_, Self>,
    ) -> Self {
        let subscription = cx.observe(&app, |this, app, cx| {
            if app.read(cx).view() != View::Issues {
                this.shown = false;
            }
            cx.notify();
        });
        let saved = layout.read(cx).saved().issues.clone();
        let found = app.read(cx).issues().find;
        app.update(cx, |app, cx| app.restore_issues_filters(saved, cx));
        Self {
            top: FixedTop::default(),
            search_top: FixedTop::default(),
            back_top: FixedTop::default(),
            head_top: FixedTop::default(),
            app,
            layout,
            fields: None,
            search: None,
            focus: cx.focus_handle(),
            shown: false,
            found,
            body: None,
            list_scroll: UniformListScrollHandle::new(),
            revealed: 0,
            strip: FilterStrip::new(cx),
            _app: subscription,
        }
    }

    /// Scrolls the list to the open issue after each jump, until the list
    /// the jump asked for has answered: an issue that loads first sits
    /// pinned in the older list, and the new one moves it. A jump with no
    /// issue left to show, closed or failed, gives up.
    fn reveal(&mut self, model: &IssuesModel) {
        if model.reveal == self.revealed {
            return;
        }
        match model.open_index() {
            Some(index) => {
                self.list_scroll
                    .scroll_to_item(index, ScrollStrategy::Center);
                if model.reads.revealed() && !model.forges.reading() {
                    self.revealed = model.reveal;
                }
            }
            None if model.open.is_none() || model.failure.is_some() => {
                self.revealed = model.reveal;
            }
            None => {}
        }
    }

    /// The search box, made on first use with what the app already holds.
    fn search_input(
        &mut self,
        model: &IssuesModel,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) -> Entity<InputState> {
        let held = model.search.clone();
        self.search
            .get_or_insert_with(|| {
                let input = cx.new(|cx| {
                    InputState::new(window, cx)
                        .placeholder_following(window, cx, || words::SEARCH)
                        .default_value(held)
                });
                let typed = cx.subscribe(&input, |this, input, event: &InputEvent, cx| {
                    if matches!(event, InputEvent::Change) {
                        let text = input.read(cx).value().to_string();
                        this.app
                            .update(cx, |app, cx| app.set_issues_search(&text, cx));
                    }
                });
                SearchField {
                    input,
                    _typed: typed,
                }
            })
            .input
            .clone()
    }

    /// The Find shortcut, asked since this view last drew: the search box
    /// takes the keyboard once the frame is done.
    fn take_find(
        &mut self,
        model: &IssuesModel,
        search: &Entity<InputState>,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        if model.find == self.found {
            return;
        }
        self.found = model.find;
        let search = search.clone();
        cx.defer_in(window, move |_, window, cx| {
            search.update(cx, |input, cx| input.focus(window, cx));
        });
    }

    /// Empties the search box, and with it the search.
    fn clear_search(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) {
        if let Some(field) = &self.search {
            field
                .input
                .update(cx, |input, cx| input.set_value("", window, cx));
        }
        self.app.update(cx, |app, cx| app.set_issues_search("", cx));
    }

    /// Escape in the box clears what it holds; empty, it goes on to close
    /// whatever else Escape closes.
    fn on_escape(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) {
        if self.app.read(cx).issues().search.is_empty() {
            cx.propagate();
        } else {
            self.clear_search(window, cx);
        }
    }

    /// The search box over the list it narrows. Escape clears what it holds.
    fn search_row(search: &Entity<InputState>, cx: &mut Context<'_, Self>) -> AnyElement {
        div()
            .flex_none()
            .px_3()
            .py_2()
            .debug_selector(|| "issues-search".to_owned())
            .capture_action(cx.listener(|this, _: &Escape, window, cx| {
                this.on_escape(window, cx);
            }))
            .child(
                Input::new(search)
                    .dense()
                    .cleanable(true)
                    .prefix(Icon::new(IconName::Search).small()),
            )
            .into_any_element()
    }
}

impl Render for IssuesView {
    /// Draws Linear in `window` with `cx` and returns its element tree.
    ///
    /// Shown, the view takes the keyboard, so Cmd/Ctrl+F finds at once. Only a
    /// narrow window hides the list to read an issue, and offers the way back.
    /// A failure is said here except while editing, when the editor's foot says
    /// it. What didn't load says so first, with the way to load it again. While
    /// editing, Esc in a field closes editing, as Cancel.
    fn render(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
        let model = self.app.read(cx).issues().clone();
        self.reveal(&model);
        self.strip.follow_focus(window, cx);
        let search = self.search_input(&model, window, cx);
        if !self.shown && self.app.read(cx).view() == View::Issues {
            self.shown = true;
            if !self.focus.contains_focused(window, cx) {
                let focus = self.focus.clone();
                cx.defer_in(window, move |_, window, cx| focus.focus(window, cx));
            }
        }
        self.take_find(&model, &search, window, cx);
        let width = window.viewport_size().width.as_f32();
        let shows_list = list_shown(width, model.detail.is_some());
        let back = (model.detail.is_some() && width < SIDE_BY_SIDE).then(|| {
            let app = self.app.clone();
            let saving = model.forge_save_pending();
            let row = h_flex().px_3().pt_2().child(
                Button::new("linear-back")
                    .ghost()
                    .dense()
                    .icon(IconName::ChevronLeft)
                    .label(words::BACK)
                    .disabled(saving)
                    .on_click(move |_, _, cx| app.update(cx, AppState::close_linear_issue)),
            );
            self.back_top.measure(row, cx)
        });
        let failure = model
            .failure
            .clone()
            .filter(|_| !model.editing)
            .map(|failure| {
                div()
                    .px_3()
                    .py_2()
                    .border_b_1()
                    .border_color(cx.theme().danger.opacity(0.3))
                    .bg(cx.theme().danger.opacity(0.08))
                    .text_body()
                    .child(failure)
            });
        let bare = model.info.is_some() && !self.app.read(cx).has_issue_sources();
        let top = v_flex()
            .child(self.toolbar(&model, width < SIDE_BY_SIDE, bare, cx))
            .children(failure)
            .children(self.notices(&model, cx));
        if bare {
            return v_flex()
                .size_full()
                .key_context(ISSUES_CONTEXT)
                .track_focus(&self.focus)
                .child(self.top.measure(top, cx))
                .child(
                    div()
                        .debug_selector(|| "issues-no-source".to_owned())
                        .flex_1()
                        .min_h_0()
                        .child(quiet(
                            crate::strings::integrations::trackers::NO_TRACKERS.get(),
                            cx,
                        )),
                )
                .into_any_element();
        }
        v_flex()
            .size_full()
            .key_context(ISSUES_CONTEXT)
            .track_focus(&self.focus)
            .child(self.top.measure(top, cx))
            .child(
                h_flex()
                    .flex_1()
                    .min_h_0()
                    .when(shows_list, |row| {
                        row.child(self.list_column(&model, &search, cx))
                    })
                    .child(
                        v_flex().flex_1().min_w_0().h_full().children(back).child(
                            div()
                                .flex_1()
                                .min_h_0()
                                .child(self.detail(&model, window, cx)),
                        ),
                    )
                    .when(model.editing, |row| {
                        let closing = self.app.clone();
                        row.capture_action(move |_: &Escape, _, cx| {
                            closing.update(cx, |app, cx| app.edit_linear(false, cx));
                        })
                    }),
            )
            .into_any_element()
    }
}

/// Renders `text` as a compact tag using `cx` and returns its element.
fn tag(text: impl Into<SharedString>, cx: &App) -> AnyElement {
    div()
        .px_2()
        .py_1()
        .rounded_sm()
        .bg(cx.theme().secondary)
        .font_family(cx.theme().mono_font_family.clone())
        .text_small()
        .child(text.into())
        .into_any_element()
}

/// Saves `app`’s issue filters in `layout` through `cx`.
fn keep_filters(app: &Entity<AppState>, layout: &Entity<Layout>, cx: &mut App) {
    let saved = app.read(cx).issues().saved();
    layout.update(cx, |layout, cx| {
        layout.update(|layout| layout.issues = saved, cx);
    });
}

/// A field's `label` over its `control`.
fn labelled(label: &'static str, control: impl IntoElement, cx: &App) -> AnyElement {
    v_flex()
        .gap_1()
        .items_start()
        .child(note(label, cx))
        .child(div().ml(px(-ensemblr_ui::space::INLINE)).child(control))
        .into_any_element()
}

/// Renders `title` as a section heading and returns its element.
fn section_title(title: &'static str) -> AnyElement {
    div()
        .text_body()
        .font_weight(FontWeight::SEMIBOLD)
        .child(title)
        .into_any_element()
}

/// Renders centered `text` using `cx` and returns its element.
fn quiet(text: &'static str, cx: &App) -> AnyElement {
    v_flex()
        .size_full()
        .items_center()
        .justify_center()
        .p_6()
        .text_body()
        .text_color(cx.theme().muted_foreground)
        .child(text)
        .into_any_element()
}

/// The selected Workspace's linked issue in the title band.
pub(crate) fn linked_issue(app: &Entity<AppState>, cx: &App) -> Option<AnyElement> {
    let linked = app.read(cx).linked_issue(cx)?;
    let in_app = linked.target().is_some();
    let destination = if in_app {
        words::OPEN_IN_ISSUES_VIEW
    } else {
        words::OPEN_IN_BROWSER
    };
    let tooltip = format!(
        "{} · {} · {}",
        destination.get(),
        linked.label(),
        linked.title()
    );
    let icon = match &linked {
        LinkedIssue::Linear { .. } if in_app => Icon::default().path("icons/linear.svg"),
        LinkedIssue::Forge { url, .. } => crate::ui::forge_mark::forge_icon(
            ensemblr_core::forge::parse_issue_url(url).map(|link| link.forge),
        ),
        LinkedIssue::Linear { .. } | LinkedIssue::Web { .. } => Icon::from(IconName::ExternalLink),
    };
    let loading = matches!(
        &linked,
        LinkedIssue::Forge { url, .. } if app.read(cx).link_pending(url)
    );
    let button = Button::new("linked-issue")
        .ghost()
        .dense()
        .loading(loading)
        .icon(icon)
        .label(linked.label().to_owned())
        .tip(tooltip);
    Some(match linked {
        LinkedIssue::Linear { .. } | LinkedIssue::Forge { .. } => button
            .on_click(|_, window, cx| {
                window.dispatch_action(
                    crate::command::integrations::action(IntegrationsCommand::OpenLinkedIssue),
                    cx,
                );
            })
            .into_any_element(),
        LinkedIssue::Web { url, .. } => button
            .on_click(move |_, _, cx| cx.open_url(&url))
            .into_any_element(),
    })
}

/// Runs `id` on `app` through `cx`: shows the Issues view, finds in it, or
/// opens the selected Workspace's issue.
pub(crate) fn run(id: IntegrationsCommand, app: &Entity<AppState>, cx: &mut App) {
    match id {
        IntegrationsCommand::ShowLinear => app.update(cx, |app, cx| {
            app.show(View::Issues, cx);
            app.refresh_issues(cx);
        }),
        IntegrationsCommand::FindIssues => app.update(cx, AppState::find_issues),
        IntegrationsCommand::OpenLinkedIssue => {
            let linked = app.read(cx).linked_issue(cx);
            if let Some(target) = linked.as_ref().and_then(LinkedIssue::target) {
                app.update(cx, |app, cx| app.reveal_target(target, cx));
            } else if let Some(LinkedIssue::Web { url, .. }) = linked {
                cx.open_url(&url);
            }
        }
        _ => {}
    }
}

/// An issue's description, or the line saying it has none.
/// The issue's description, when it has one with anything in it.
fn description_of(detail: &IssueDetail) -> Option<&str> {
    detail
        .description
        .as_deref()
        .filter(|text| !text.trim().is_empty())
}

#[cfg(test)]
mod filter_tests;
#[cfg(test)]
mod forge_view_tests;
#[cfg(test)]
mod tests;
