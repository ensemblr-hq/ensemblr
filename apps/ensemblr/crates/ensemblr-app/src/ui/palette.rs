//! The command palette (phase 15 §1.8, Builder B): ⌘K, raised, 640 wide,
//! its input over 32 px rows in a `list`, a Workspace's two lines tall
//! (its branch under its title), the groups best first,
//! matched characters at 600, ↑↓ ↵ ⎋; digits type, as the palette has an
//! input.
//!
//! It is a dialog, so the frame dims the window behind it and Escape
//! closes it (the design language, §4.1, §4.3). What ↵ does: a command
//! runs, or says why it can't; a Workspace opens; a Project's header
//! shows, its newest Workspace selected; a chat opens its tab; a file
//! shows the Workspace's All files (phase 10's file view takes the path
//! once it has a door the palette can reach). Each pick goes to Recent.

mod icons;

use ensemblr_ui::state::Fill;
use ensemblr_ui::tooltip::Tipped as _;
use ensemblr_ui::type_ramp::TypeRamp as _;
use std::ops::Range;

use ensemblr_core::{Lifecycle, ProjectId, SessionId, WorkspaceId};
use ensemblr_ui::dialog::{self, Dialog, Size};
use ensemblr_ui::language::FollowsLanguage as _;
use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, App, AppContext as _, Context, Entity, FocusHandle, Focusable as _, FontWeight,
    HighlightStyle, InteractiveElement as _, IntoElement, ListAlignment, ListOffset, ListState,
    ParentElement as _, Render, SharedString, StatefulInteractiveElement as _, Styled as _,
    StyledText, Subscription, Task, Window, div, list, px,
};
use gpui_component::input::{
    IndentInline, Input, InputEvent, InputState, MoveDown, MoveUp, OutdentInline,
};
use gpui_component::notification::Notification;
use gpui_component::{ActiveTheme as _, Icon, IconName, WindowExt as _, h_flex, v_flex};

use self::icons::command_icon;
use crate::command::{self, Ctx, DisabledReason};
use crate::model::chat::TabKey;
use crate::model::palette::{Group, Item, Line, Pick, Row, remembered};
use crate::state::app::AppState;
use crate::state::layout::Layout;
use crate::state::palette::Palette;
use crate::state::prefs::Prefs;
use crate::strings::{commands, palette as words};
use crate::ui::agent::modes::open_file;
use crate::ui::status_mark::workspace_glyph;

/// The input's height.
const INPUT: f32 = 44.;

/// A row's height, and how many show before the list scrolls.
const ROW: f32 = ensemblr_ui::space::rows::ROW;
const VISIBLE: usize = 10;
/// A Workspace's row: its title over its branch.
const WORKSPACE_ROW: f32 = ensemblr_ui::space::rows::TWO_LINE;

/// How tall `line` draws: every Workspace row two lines, the rest one.
fn line_height(line: &Line) -> f32 {
    match line {
        Line::Row(row) if matches!(row.item, Item::Workspace(_)) => WORKSPACE_ROW,
        Line::Heading(_) | Line::Row(_) => ROW,
    }
}

/// The list's height: the first [`VISIBLE`] lines, or one row's when empty.
fn list_height(lines: &[Line]) -> f32 {
    let shown: f32 = lines.iter().take(VISIBLE).map(line_height).sum();
    shown.max(ROW)
}

/// The palette's key context.
const CONTEXT: &str = "Palette";

/// The palette's view.
pub(crate) struct PaletteView {
    app: Entity<AppState>,
    layout: Entity<Layout>,
    palette: Entity<Palette>,
    input: Entity<InputState>,
    /// The selected row, among the rows only.
    selected: usize,
    list: ListState,
    _subscriptions: Vec<Subscription>,
}

impl PaletteView {
    fn new(
        app: Entity<AppState>,
        layout: Entity<Layout>,
        palette: Entity<Palette>,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) -> Self {
        let input = cx.new(|cx| {
            InputState::new(window, cx).placeholder_following(window, cx, || words::PLACEHOLDER)
        });
        let ctx = Ctx::of(app.read(cx), layout.read(cx).saved(), true, cx);
        let recent = layout.read(cx).saved().palette_recent.clone();
        palette.update(cx, |palette, cx| palette.begin(recent, &ctx, cx));
        let count = palette.read(cx).lines().len();
        let subscriptions = vec![
            cx.observe(&palette, |this, palette, cx| {
                let lines = palette.read(cx).lines();
                // Every line is measured again: one may have changed height.
                this.list.splice(0..this.list.item_count(), lines.len());
                let count = rows(&lines).len();
                this.selected = this.selected.min(count.saturating_sub(1));
                cx.notify();
            }),
            cx.subscribe(&input, |this, input, event: &InputEvent, cx| {
                if matches!(event, InputEvent::Change) {
                    let query = input.read(cx).value().to_string();
                    this.set_query(query, cx);
                }
            }),
        ];
        Self {
            app,
            layout,
            palette,
            input,
            selected: 0,
            list: ListState::new(count, ListAlignment::Top, px(ROW * 4.)),
            _subscriptions: subscriptions,
        }
    }

    /// Matches `query`, the first row selected.
    fn set_query(&mut self, query: String, cx: &mut Context<'_, Self>) {
        let ctx = Ctx::of(self.app.read(cx), self.layout.read(cx).saved(), true, cx);
        self.selected = 0;
        self.palette
            .update(cx, |palette, cx| palette.set_query(query, &ctx, cx));
        self.list.scroll_to(ListOffset::default());
    }

    /// Types `query`, as the scenes do.
    #[cfg(any(test, feature = "ui-snapshots"))]
    pub(crate) fn type_query(
        &mut self,
        query: &str,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        self.input.update(cx, |input, cx| {
            input.set_value(query.to_owned(), window, cx);
        });
        self.set_query(query.to_owned(), cx);
    }

    fn move_selection(&mut self, by: isize, cx: &mut Context<'_, Self>) {
        let shown = rows(&self.palette.read(cx).lines());
        let count = shown.len();
        if count == 0 {
            return;
        }
        let next = (self.selected.cast_signed() + by).rem_euclid(count.cast_signed());
        self.selected = next.cast_unsigned();
        if let Some(line) = shown.get(self.selected) {
            self.list.scroll_to_reveal_item(*line);
        }
        cx.notify();
    }

    fn on_up(&mut self, _: &MoveUp, _: &mut Window, cx: &mut Context<'_, Self>) {
        cx.stop_propagation();
        self.move_selection(-1, cx);
    }

    fn on_down(&mut self, _: &MoveDown, _: &mut Window, cx: &mut Context<'_, Self>) {
        cx.stop_propagation();
        self.move_selection(1, cx);
    }

    /// Tab does nothing here, as in Concierge's Share picker.
    #[expect(
        clippy::unused_self,
        reason = "a listener, which `cx.listener` hands the view"
    )]
    fn on_tab(&mut self, _: &IndentInline, _: &mut Window, cx: &mut Context<'_, Self>) {
        cx.stop_propagation();
    }

    #[expect(
        clippy::unused_self,
        reason = "a listener, which `cx.listener` hands the view"
    )]
    fn on_shift_tab(&mut self, _: &OutdentInline, _: &mut Window, cx: &mut Context<'_, Self>) {
        cx.stop_propagation();
    }

    /// Opens the selected row and answers that the dialog is done; `run`
    /// waits until the palette has closed. A command that can't run says why
    /// and keeps it.
    fn pick(
        &mut self,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) -> Task<Result<bool, SharedString>> {
        let lines = self.palette.read(cx).lines();
        let Some(Line::Row(row)) = rows(&lines)
            .get(self.selected)
            .and_then(|line| lines.get(*line))
        else {
            return Task::ready(Ok(false));
        };
        if let Some(why) = row.disabled {
            let said = words::disabled(&row.label, commands::reason(why));
            window.push_notification(Notification::info(said), cx);
            return Task::ready(Ok(false));
        }
        let item = row.item.clone();
        self.layout.update(cx, |layout, cx| {
            layout.update(
                |saved| saved.palette_recent = remembered(&saved.palette_recent, &Pick::of(&item)),
                cx,
            );
        });
        let (app, layout) = (self.app.clone(), self.layout.clone());
        window.defer(cx, move |window, cx| run(&item, &app, &layout, window, cx));
        Task::ready(Ok(true))
    }
}

impl Dialog for PaletteView {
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
        self.pick(window, cx)
    }
}

/// The line index of each row, in order.
fn rows(lines: &[Line]) -> Vec<usize> {
    lines
        .iter()
        .enumerate()
        .filter(|(_, line)| matches!(line, Line::Row(_)))
        .map(|(at, _)| at)
        .collect()
}

/// Does what `item` stands for, once the palette has closed.
fn run(
    item: &Item,
    app: &Entity<AppState>,
    layout: &Entity<Layout>,
    window: &mut Window,
    cx: &mut App,
) {
    match item {
        Item::Command(id) => window.dispatch_action(command::action(*id), cx),
        Item::Workspace(workspace) => app.update(cx, |app, cx| app.select(*workspace, cx)),
        Item::Project(project) => reveal(*project, app, layout, cx),
        Item::Chat { workspace, session } => open_chat(*workspace, *session, app, cx),
        Item::File { workspace, path } => {
            open_file(app, *workspace, path, window.window_handle(), cx);
        }
    }
}

/// Shows `project`'s header unfolded and selects its newest Workspace.
fn reveal(project: ProjectId, app: &Entity<AppState>, layout: &Entity<Layout>, cx: &mut App) {
    let held = app
        .read(cx)
        .projects(layout.read(cx).saved())
        .into_iter()
        .find(|held| held.holds(project));
    if let Some(held) = &held {
        layout.update(cx, |layout, cx| {
            layout.update(|saved| saved.set_collapsed(held, false), cx);
        });
    }
    let newest = app
        .read(cx)
        .store()
        .live()
        .filter(|workspace| {
            held.as_ref().map_or(workspace.project == project, |held| {
                held.holds(workspace.project)
            }) && workspace.lifecycle == Lifecycle::Live
        })
        .map(|workspace| workspace.id)
        .max();
    if let Some(newest) = newest {
        app.update(cx, |app, cx| app.select(newest, cx));
    }
}

/// Opens `workspace` with `session`'s tab in front.
pub(crate) fn open_chat(
    workspace: WorkspaceId,
    session: SessionId,
    app: &Entity<AppState>,
    cx: &mut App,
) {
    app.update(cx, |app, cx| {
        app.select(workspace, cx);
        app.chat_mut()
            .workspaces
            .entry(workspace)
            .or_default()
            .active = Some(TabKey::Session(session));
        cx.notify();
    });
}

impl Render for PaletteView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
        let (lines, indexing) = {
            let palette = self.palette.read(cx);
            (palette.lines(), palette.indexing())
        };
        let count = lines.len();
        let selected = rows(&lines).get(self.selected).copied();
        let height = list_height(&lines);
        let this = cx.entity().downgrade();
        let muted = cx.theme().muted_foreground;
        v_flex()
            .id("palette")
            .key_context(CONTEXT)
            .w_full()
            .capture_action(cx.listener(Self::on_up))
            .capture_action(cx.listener(Self::on_down))
            .capture_action(cx.listener(Self::on_tab))
            .capture_action(cx.listener(Self::on_shift_tab))
            .child(
                h_flex()
                    .h(px(INPUT))
                    .px_3()
                    .gap_2()
                    .child(Icon::new(IconName::Search).text_color(muted))
                    .child(
                        div().flex_1().min_w_0().text_reading().child(
                            Input::new(&self.input)
                                .appearance(false)
                                .px_0()
                                .text_reading(),
                        ),
                    ),
            )
            .child(div().h(px(1.)).w_full().bg(cx.theme().border))
            .child(div().px_2().py_1().child(if count == 0 {
                h_flex()
                    .h(px(ROW))
                    .px_2()
                    .text_body()
                    .text_color(muted)
                    .child(if indexing {
                        words::INDEXING
                    } else {
                        words::NOTHING
                    })
                    .into_any_element()
            } else {
                div()
                    .relative()
                    .child(
                        list(self.list.clone(), move |at, _, cx| {
                            lines.get(at).map_or_else(
                                || div().into_any_element(),
                                |line| line_view(at, line, selected == Some(at), &this, cx),
                            )
                        })
                        .w_full()
                        .h(px(height)),
                    )
                    .child(ensemblr_ui::scrollbars::pane_edge(&self.list))
                    .into_any_element()
            }))
            .child(div().h(px(1.)).w_full().bg(cx.theme().border))
            .child(hints(cx))
    }
}

/// The keys at the foot: ↑↓ move, ↵ open, esc close.
fn hints(cx: &App) -> impl IntoElement {
    let mac = ensemblr_ui::keys::mac(cx);
    let cap = |chord: &str| {
        ensemblr_ui::settings_parts::key_caps(&crate::strings::shortcuts::caps(chord, mac), cx)
    };
    let pair =
        |keys: Vec<gpui::Div>, what: &'static str| h_flex().gap_1().children(keys).child(what);
    h_flex()
        .h(px(32.))
        .px_3()
        .gap_4()
        .text_small()
        .text_color(cx.theme().muted_foreground)
        .child(pair(vec![cap("up"), cap("down")], words::HINT_MOVE.get()))
        .child(pair(vec![cap("enter")], words::HINT_OPEN.get()))
        .child(pair(vec![cap("escape")], words::HINT_CLOSE.get()))
}

/// One line of the list.
fn line_view(
    at: usize,
    line: &Line,
    selected: bool,
    view: &gpui::WeakEntity<PaletteView>,
    cx: &App,
) -> AnyElement {
    match line {
        Line::Heading(group) => heading(*group, cx),
        Line::Row(row) => row_view(at, row, selected, view, cx),
    }
}

fn heading(group: Group, cx: &App) -> AnyElement {
    div()
        .w_full()
        .h(px(ROW))
        .px_2()
        .pt(px(12.))
        .text_small()
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(cx.theme().muted_foreground)
        .child(words::group(group))
        .into_any_element()
}

/// The metadata column's width, in px.
const DETAIL_COLUMN: f32 = 200.;

/// Returns line `at`, `row`, `selected` or not, drawn through `cx`; a click
/// submits it through `view`. A row that can't run now takes no hover and no
/// pointer, and keeps its whole name: the reason after it gives way instead,
/// whole in its tooltip. The metadata is in the quieter ink: a Workspace's
/// branch on its own line under its title, any other row's in one column with
/// the same left edge, so the titles scan down a steady edge.
fn row_view(
    at: usize,
    row: &Row,
    selected: bool,
    view: &gpui::WeakEntity<PaletteView>,
    cx: &App,
) -> AnyElement {
    let theme = cx.theme();
    let muted = theme.muted_foreground;
    let label_color = if row.disabled.is_some() {
        muted.opacity(0.8)
    } else {
        theme.foreground
    };
    let mono = matches!(row.item, Item::Workspace(_) | Item::File { .. });
    let workspace = matches!(row.item, Item::Workspace(_));
    let view = view.clone();
    h_flex()
        .id(SharedString::from(format!("palette-row-{at}")))
        .w_full()
        .h(px(if workspace { WORKSPACE_ROW } else { ROW }))
        .px_2()
        .gap_2()
        .rounded_md()
        .when(selected, |row| row.bg(Fill::Selected.color(cx)))
        .when(!selected && row.disabled.is_none(), |row| {
            row.hover(|row| row.bg(Fill::Hover.color(cx)))
        })
        .when(row.disabled.is_none(), gpui::Styled::cursor_pointer)
        .on_click(move |_, window, cx| {
            let _gone = view.update(cx, |view, cx| {
                let index = rows(&view.palette.read(cx).lines())
                    .iter()
                    .position(|line| *line == at);
                if let Some(index) = index {
                    view.selected = index;
                    cx.notify();
                    dialog::submit(window, cx);
                }
            });
        })
        .child(
            div()
                .flex_none()
                .w(px(16.))
                .flex()
                .justify_center()
                .child(icon(row, cx)),
        )
        .child({
            let label = div()
                .text_body()
                .text_color(label_color)
                .when(row.disabled.is_some(), gpui::Styled::flex_none)
                .when(row.disabled.is_none(), |label| label.min_w_0().truncate())
                .child(highlighted(&row.label, &row.label_hits));
            let detail = div()
                .min_w_0()
                .truncate()
                .text_small()
                .text_color(muted.opacity(0.85))
                .when(mono, |detail| {
                    detail.font_family(theme.mono_font_family.clone())
                })
                .when_some(row.detail.as_ref(), |detail, text| {
                    detail.child(highlighted(text, &row.detail_hits))
                });
            if row.disabled.is_some() {
                label.into_any_element()
            } else if workspace {
                v_flex()
                    .flex_1()
                    .min_w_0()
                    .justify_center()
                    .child(label)
                    .when(row.detail.is_some(), |lines| lines.child(detail))
                    .into_any_element()
            } else {
                h_flex()
                    .flex_1()
                    .min_w_0()
                    .gap_2()
                    .child(label.flex_1())
                    .child(detail.flex_none().w(px(DETAIL_COLUMN)))
                    .into_any_element()
            }
        })
        .when_some(row.disabled, |line, why| line.child(reason(at, why, muted)))
        .when(row.disabled.is_none(), |line| {
            line.when_some(row.keys, |line, keys| {
                line.child(
                    div()
                        .flex_none()
                        .child(ensemblr_ui::settings_parts::key_caps(
                            &crate::strings::shortcuts::caps(keys, ensemblr_ui::keys::mac(cx)),
                            cx,
                        )),
                )
            })
        })
        .into_any_element()
}

/// Why a palette command can't run, after its name: it gives way first,
/// whole in its tooltip.
fn reason(at: usize, why: DisabledReason, muted: gpui::Hsla) -> impl IntoElement {
    div()
        .id(SharedString::from(format!("palette-reason-{at}")))
        .flex_1()
        .min_w_0()
        .truncate()
        .text_right()
        .text_small()
        .text_color(muted)
        .tip(commands::reason(why))
        .child(commands::reason(why))
}

/// A row's leading mark: a Workspace's status, an icon for the rest.
fn icon(row: &Row, cx: &App) -> AnyElement {
    let muted = cx.theme().muted_foreground;
    let icon = |name: IconName| {
        Icon::new(name)
            .size(px(14.))
            .text_color(muted)
            .into_any_element()
    };
    match (&row.item, &row.mark) {
        (_, Some(mark)) => workspace_glyph(*mark, cx),
        (Item::Command(id), None) => Icon::new(command_icon(*id))
            .size(px(14.))
            .text_color(muted)
            .into_any_element(),
        (Item::Workspace(_) | Item::Project(_), None) => icon(IconName::Folder),
        (Item::Chat { .. }, None) => icon(IconName::Bot),
        (Item::File { path, .. }, None) => {
            ensemblr_ui::file_icon::file_at(std::path::Path::new(path))
                .render(px(14.))
                .into_any_element()
        }
    }
}

/// `text` with its characters at `hits` set at 600.
fn highlighted(text: &str, hits: &[u32]) -> StyledText {
    let bold = HighlightStyle {
        font_weight: Some(FontWeight::SEMIBOLD),
        ..HighlightStyle::default()
    };
    StyledText::new(text.to_owned()).with_highlights(styled_at(text, hits, bold))
}

/// Returns the byte range of each character of `text` at the character
/// indices in `hits`, each drawn in `style`.
pub(crate) fn styled_at(
    text: &str,
    hits: &[u32],
    style: HighlightStyle,
) -> Vec<(Range<usize>, HighlightStyle)> {
    text.char_indices()
        .enumerate()
        .filter(|(n, _)| u32::try_from(*n).is_ok_and(|n| hits.contains(&n)))
        .map(|(_, (byte, c))| (byte..byte + c.len_utf8(), style))
        .collect()
}

/// Opens the palette over the window.
pub(crate) fn open(
    app: &Entity<AppState>,
    layout: &Entity<Layout>,
    window: &mut Window,
    cx: &mut App,
) {
    let Some(palette) = Prefs::get(cx).map(|prefs| prefs.palette.clone()) else {
        return;
    };
    show(app, layout, &palette, window, cx);
}

/// Opens `palette`'s view over the window, as [`open`] and the scenes do.
pub(crate) fn show(
    app: &Entity<AppState>,
    layout: &Entity<Layout>,
    palette: &Entity<Palette>,
    window: &mut Window,
    cx: &mut App,
) -> Entity<PaletteView> {
    let view =
        cx.new(|cx| PaletteView::new(app.clone(), layout.clone(), palette.clone(), window, cx));
    dialog::open(Size::Medium, &view, window, cx);
    view
}

#[cfg(test)]
mod tests {
    use gpui::{AppContext as _, TestAppContext};

    use crate::state::app::AppState;
    use crate::state::layout::Layout;
    use crate::state::palette::Palette;

    #[gpui::test]
    fn the_palette_opens_with_its_field_taking_the_keys(cx: &mut TestAppContext) {
        cx.update(gpui_component::init);
        cx.update(ensemblr_ui::theme::init);
        let (_, window) = cx.add_window_view(|window, cx| {
            let body = cx.new(|_| gpui::Empty);
            gpui::base::Root::new(body, window, cx)
        });
        window.run_until_parked();
        let view = window.update(|window, cx| {
            let app = cx.new(|_| AppState::offline());
            let layout = cx.new(|_| Layout::in_memory());
            let palette = cx.new(|cx| Palette::new(app.clone(), None, cx));
            super::show(&app, &layout, &palette, window, cx)
        });
        window.run_until_parked();
        window.simulate_input("rename");
        window.run_until_parked();
        let typed = window.update(|_, cx| view.read(cx).input.read(cx).value().to_string());
        assert_eq!(typed, "rename");
    }

    #[test]
    fn workspace_rows_take_two_lines_and_the_list_fits_what_shows() {
        use crate::model::palette::{Group, Item, Line, Row};
        use crate::model::workspaces::testing::workspace_id;
        let heading = Line::Heading(Group::Workspaces);
        let workspace = Line::Row(Row::plain(Item::Workspace(workspace_id(1)), "Fix".into()));
        assert!(super::line_height(&workspace) > super::line_height(&heading));
        let lines = vec![heading, workspace];
        let sum = super::line_height(&lines[0]) + super::line_height(&lines[1]);
        assert!((super::list_height(&lines) - sum).abs() < f32::EPSILON);
        assert!((super::list_height(&[]) - super::ROW).abs() < f32::EPSILON);
    }

    #[gpui::test]
    fn picking_a_recent_file_from_the_board_opens_it_in_its_workspace(cx: &mut TestAppContext) {
        use ensemblr_core::RepoPath;
        use ensemblr_core::paths::Places;
        use gpui::base::Root;
        use serde_json::json;

        use crate::model::View;
        use crate::model::palette::Pick;
        use crate::model::workspaces::testing::{project, workspace, workspace_id};
        use crate::runtime::{self, Io};
        use crate::state::fake_daemon::{FakeDaemon, done, wait_until};
        use crate::state::prefs::Prefs;
        use crate::ui::main_window::MainWindow;

        FakeDaemon::allow(cx);
        let workspaces = json!([workspace(1, 1, "One"), workspace(2, 1, "Two")]);
        let projects = json!([project(1, "ensemblr")]);
        let fake = FakeDaemon::start(move |request| match request["type"].as_str() {
            Some("subscribe_workspaces") => json!({"ok": {
                "type": "workspaces_subscribed",
                "projects": projects,
                "workspaces": workspaces,
                "sessions": [],
                "harnesses": [],
            }}),
            _ => done(),
        });
        let runtime = runtime::start().unwrap();
        let io = Io::new(runtime.handle().clone());
        let dir = std::env::temp_dir().join("ensemblr-app-test-palette-file");
        let places = Places {
            root: dir.join("root"),
            config_dir: dir.join("config"),
            data_dir: dir.join("data"),
            socket: fake.socket().to_path_buf(),
        };
        cx.update(gpui_component::init);
        cx.update(ensemblr_ui::theme::init);
        let app = cx.new(|cx| AppState::connect(&io, places, cx));
        let layout = cx.new(|_| Layout::in_memory());
        cx.update(|cx| Prefs::offline(&app, cx));
        wait_until(cx, |cx| {
            app.read_with(cx, |app, _| app.store().live().count() == 2)
        });
        app.update(cx, |app, cx| {
            app.select(workspace_id(2), cx);
            app.show(View::Board, cx);
        });
        layout.update(cx, |layout, cx| {
            let pick = Pick::File {
                workspace: workspace_id(1),
                path: "src/lib.rs".to_owned(),
            };
            layout.update(|saved| saved.palette_recent = vec![pick], cx);
        });
        let (root, cx) = cx.add_window_view(|window, cx| {
            let chrome = ensemblr_ui::title_bar::Chrome::of(window);
            let main =
                cx.new(|cx| MainWindow::new(app.clone(), layout.clone(), chrome, window, cx));
            Root::new(main, window, cx)
        });
        cx.run_until_parked();

        cx.update(|window, cx| super::open(&app, &layout, window, cx));
        cx.run_until_parked();
        cx.simulate_keystrokes("enter");
        cx.run_until_parked();

        cx.update(|_, cx| {
            assert_eq!(app.read(cx).view(), View::Workspace);
            assert_eq!(app.read(cx).selected(), Some(workspace_id(1)));
            let main = root
                .read(cx)
                .view()
                .clone()
                .downcast::<MainWindow>()
                .unwrap();
            let tabs = main.read(cx).chat().read(cx).current().unwrap().read(cx);
            assert_eq!(tabs.workspace(), workspace_id(1));
            let preview = tabs.previews().shown_preview().unwrap();
            assert_eq!(
                preview.path(),
                Some(&RepoPath::parse("src/lib.rs").unwrap())
            );
        });
    }
}
