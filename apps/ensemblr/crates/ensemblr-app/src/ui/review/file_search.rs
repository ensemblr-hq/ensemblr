//! Go to File, ⌘P (plan §1.2, §3.3): a field and the best matches from
//! phase 8's file index (`Client::search_files`), asked 30 ms after the
//! last keystroke, in a virtualized list of 32 px rows with the matched
//! characters set in semibold. ↑ and ↓ move; Enter opens the file; with
//! the command key it attaches the file to the chat. It is a dialog, so it
//! opens over whatever the window shows and Escape closes it.

use ensemblr_ui::type_ramp::TypeRamp as _;
use std::ops::Range;
use std::time::Duration;

use ensemblr_client::{FileMatch, IndexState, SEARCH_MAX};
use ensemblr_core::RepoPath;
use ensemblr_ui::dialog::{self, Dialog, Size};
use ensemblr_ui::language::FollowsLanguage as _;
use ensemblr_ui::space;
use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, App, AppContext as _, Context, ElementId, Entity, FocusHandle, Focusable as _,
    FontWeight, HighlightStyle, InteractiveElement as _, IntoElement, ParentElement as _, Render,
    SharedString, StatefulInteractiveElement as _, Styled as _, StyledText, Subscription, Task,
    UniformListScrollHandle, Window, div, px, uniform_list,
};
use gpui_component::input::{Enter, Input, InputEvent, InputState, MoveDown, MoveUp};
use gpui_component::{ActiveTheme as _, h_flex, v_flex};

use super::{commands, parts};
use crate::command::review::ReviewCommand;
use crate::state::review::ReviewState;
use crate::strings::failures;
use crate::strings::review::panel as words;

/// How long typing rests before the index is asked.
const DEBOUNCE: Duration = Duration::from_millis(30);

/// A match's row (DL §2.8: palette rows).
const ROW: f32 = space::rows::ROW;

/// Its most rows on screen.
const VISIBLE: f32 = 10.;

/// Go to File.
pub(crate) struct FileSearch {
    review: Entity<ReviewState>,
    input: Entity<InputState>,
    matches: Vec<FileMatch>,
    state: Option<IndexState>,
    selected: usize,
    scroll: UniformListScrollHandle,
    searching: Option<Task<()>>,
    /// Why the last search failed.
    failed: Option<SharedString>,
    /// The next submit attaches the file to the chat: ⌘↵ was pressed.
    attach: bool,
    _subscriptions: Vec<Subscription>,
}

/// Opens Go to File over the window.
pub(crate) fn open(review: Entity<ReviewState>, window: &mut Window, cx: &mut App) {
    let view = cx.new(|cx| FileSearch::new(review, window, cx));
    show(&view, window, cx);
}

/// Shows `view` as Go to File: the palette's dialog, centred over the
/// window's scrim, the field taking the keyboard.
pub(crate) fn show(view: &Entity<FileSearch>, window: &mut Window, cx: &mut App) {
    dialog::open(Size::Medium, view, window, cx);
}

impl FileSearch {
    /// Builds Go to File over `review`'s Workspace: its field, made in `window`,
    /// asks the index as it changes through `cx`.
    pub(crate) fn new(
        review: Entity<ReviewState>,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) -> Self {
        let input = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder_following(window, cx, || words::SEARCH_PLACEHOLDER)
        });
        let subscriptions = vec![cx.subscribe(&input, |this, input, event: &InputEvent, cx| {
            if matches!(event, InputEvent::Change) {
                let query = input.read(cx).value().to_string();
                this.search(query, cx);
            }
        })];
        Self {
            review,
            input,
            matches: Vec::new(),
            state: None,
            selected: 0,
            scroll: UniformListScrollHandle::new(),
            searching: None,
            failed: None,
            attach: false,
            _subscriptions: subscriptions,
        }
    }

    /// The field, for the snapshots to type in.
    #[cfg(any(test, feature = "ui-snapshots"))]
    pub(crate) const fn input(&self) -> &Entity<InputState> {
        &self.input
    }

    /// Asks the index for `query` once typing rests; a newer keystroke
    /// drops the older ask.
    fn search(&mut self, query: String, cx: &mut Context<'_, Self>) {
        let timer = cx.background_executor().timer(DEBOUNCE);
        let review = self.review.clone();
        self.searching = Some(cx.spawn(async move |this, cx| {
            timer.await;
            let asked = review.update(cx, |review, cx| {
                review.call(
                    move |client, workspace| async move {
                        client.search_files(workspace, query, SEARCH_MAX).await
                    },
                    cx,
                )
            });
            let answer = asked.await;
            let _gone = this.update(cx, |search, cx| match answer {
                Ok(found) => search.receive(found.matches, found.state, cx),
                Err(error) => search.fail(failures::of(&error), cx),
            });
        }));
    }

    /// Shows `matches`.
    pub(crate) fn receive(
        &mut self,
        matches: Vec<FileMatch>,
        state: IndexState,
        cx: &mut Context<'_, Self>,
    ) {
        self.matches = matches;
        self.state = Some(state);
        self.failed = None;
        self.selected = 0;
        cx.notify();
    }

    /// Says `why` the search failed, leaving no earlier query's match to
    /// open.
    fn fail(&mut self, why: String, cx: &mut Context<'_, Self>) {
        self.matches.clear();
        self.failed = Some(why.into());
        self.selected = 0;
        cx.notify();
    }

    /// Moves the selection by `step`.
    fn step(&mut self, step: isize, cx: &mut Context<'_, Self>) {
        if self.matches.is_empty() {
            return;
        }
        let last = self.matches.len() - 1;
        self.selected = self.selected.saturating_add_signed(step).min(last);
        self.scroll
            .scroll_to_item(self.selected, gpui::ScrollStrategy::Top);
        cx.notify();
    }

    /// Opens the selected file, or attaches it to the chat when `attach`,
    /// once the dialog has closed. Returns whether there was one to take; a
    /// folder can only be attached.
    pub(super) fn choose(
        &mut self,
        attach: bool,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) -> bool {
        let Some(found) = self.matches.get(self.selected) else {
            return false;
        };
        let Some(path) = repo_path(&found.path) else {
            return false;
        };
        let command = match (attach, found.dir) {
            (true, _) => ReviewCommand::AttachToChat,
            (false, true) => return false,
            (false, false) => ReviewCommand::OpenFile,
        };
        let review = self.review.clone();
        window.defer(cx, move |window, cx| {
            commands::on_root_file(command, &review, path, window, cx);
        });
        true
    }

    /// Returns the rows of the matches in `range`, drawn through `cx`.
    fn rows(&self, range: Range<usize>, cx: &mut Context<'_, Self>) -> Vec<AnyElement> {
        range
            .filter_map(|index| self.matches.get(index).map(|found| (index, found)))
            .map(|(index, found)| self.row(index, found, cx))
            .collect()
    }

    /// Returns match `found`'s row at `index`, drawn through `cx`. A folder
    /// opens nothing and takes no hover; the selected row keeps its fill.
    fn row(&self, index: usize, found: &FileMatch, cx: &mut Context<'_, Self>) -> AnyElement {
        let text = found.path.display().to_string();
        let bold = HighlightStyle {
            font_weight: Some(FontWeight::SEMIBOLD),
            color: Some(cx.theme().foreground),
            ..HighlightStyle::default()
        };
        let highlights = crate::ui::palette::styled_at(&text, &found.positions, bold);
        let icon = if found.dir {
            ensemblr_ui::file_icon::folder_at(&found.path, false)
        } else {
            ensemblr_ui::file_icon::file_at(&found.path)
        };
        h_flex()
            .id(ElementId::from(SharedString::from(format!("found-{text}"))))
            .h(px(ROW))
            .w_full()
            .px_3()
            .gap_2()
            .rounded_md()
            .text_body()
            .text_color(cx.theme().muted_foreground)
            .when(index == self.selected, |row| {
                row.bg(parts::selected_fill(cx))
            })
            .when(!found.dir && index != self.selected, |row| {
                row.hover(|style| style.bg(parts::hover_fill(cx)))
            })
            .when(!found.dir, gpui::Styled::cursor_pointer)
            .child(icon.render(px(14.)))
            .child(
                div()
                    .min_w_0()
                    .truncate()
                    .child(StyledText::new(text).with_highlights(highlights)),
            )
            .on_click(cx.listener(move |this, _, window, cx| {
                this.selected = index;
                cx.notify();
                dialog::submit(window, cx);
            }))
            .into_any_element()
    }
}

/// `path` as a repository path.
fn repo_path(path: &std::path::Path) -> Option<RepoPath> {
    RepoPath::parse(&path.to_string_lossy()).ok()
}

impl Render for FileSearch {
    /// Draws the field, the matches and, with a match, the keys' hint, which
    /// act on a match, so with none it promises nothing. Returns the dialog's
    /// body, read through `cx`.
    fn render(&mut self, _: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
        let shown = self.matches.len();
        let rows = f32::from(u16::try_from(shown.max(1)).unwrap_or(u16::MAX));
        let height = px(ROW * VISIBLE.min(rows));
        let note: Option<SharedString> = match (&self.failed, &self.state, shown) {
            (Some(why), ..) => Some(why.clone()),
            (None, Some(IndexState::Building), _) => Some(words::INDEXING.into()),
            (None, Some(_), 0) if !self.input.read(cx).value().is_empty() => {
                Some(words::NO_MATCH.into())
            }
            _ => None,
        };
        v_flex()
            .gap_2()
            .p(px(space::DIALOG))
            .capture_action(cx.listener(|this, enter: &Enter, window, cx| {
                if enter.secondary {
                    this.attach = true;
                    cx.stop_propagation();
                    dialog::submit(window, cx);
                } else {
                    cx.propagate();
                }
            }))
            .capture_action(cx.listener(|this, _: &MoveUp, _, cx| {
                this.step(-1, cx);
                cx.stop_propagation();
            }))
            .capture_action(cx.listener(|this, _: &MoveDown, _, cx| {
                this.step(1, cx);
                cx.stop_propagation();
            }))
            .child(Input::new(&self.input))
            .when(shown > 0, |body| {
                body.child(
                    div()
                        .relative()
                        .child(
                            uniform_list(
                                "found",
                                shown,
                                cx.processor(|this: &mut Self, range: Range<usize>, _, cx| {
                                    this.rows(range, cx)
                                }),
                            )
                            .track_scroll(&self.scroll)
                            .h(height),
                        )
                        .child(ensemblr_ui::scrollbars::pane_edge(&self.scroll)),
                )
            })
            .children(note.map(|note| parts::quiet(note, cx).px_0()))
            .when(shown > 0, |body| {
                body.child(
                    div()
                        .text_small()
                        .text_color(cx.theme().muted_foreground)
                        .child(words::search_hint()),
                )
            })
    }
}

impl Dialog for FileSearch {
    /// A search has no title: its field says what it is.
    fn title(&self, _: &Context<'_, Self>) -> Option<SharedString> {
        None
    }

    fn first(&self, cx: &App) -> Option<FocusHandle> {
        Some(self.input.focus_handle(cx))
    }

    fn submit(
        &mut self,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) -> Task<Result<bool, SharedString>> {
        let attach = std::mem::take(&mut self.attach);
        Task::ready(Ok(self.choose(attach, window, cx)))
    }
}

#[cfg(test)]
mod tests {
    use ensemblr_client::{FileMatch, IndexState};
    use gpui::{AppContext as _, TestAppContext};

    use super::{DEBOUNCE, FileSearch};
    use crate::ui::review::tests::offline;

    #[gpui::test]
    fn a_failed_search_leaves_no_earlier_match_to_open(cx: &mut TestAppContext) {
        let (_, review) = offline(cx);
        let (_, window) = cx.add_window_view(|_, _| gpui::Empty);
        let search =
            window.update(|window, cx| cx.new(|cx| FileSearch::new(review.clone(), window, cx)));
        let found = FileMatch {
            path: "src/merge.rs".into(),
            dir: false,
            positions: Vec::new(),
        };
        search.update(window, |search, cx| {
            search.receive(vec![found], IndexState::Ready, cx);
            search.search("other".to_owned(), cx);
        });

        window.executor().advance_clock(DEBOUNCE);
        window.run_until_parked();

        search.read_with(window, |search, _| {
            assert_eq!(search.matches, Vec::new());
            assert!(search.failed.is_some());
        });
    }
}
