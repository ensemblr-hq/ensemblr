//! The Changes list's rows, 28 px each so the list stays uniform: a
//! group's heading, a folder, a file. A file row is its type's icon, its
//! path in mono, and at its end its numbers and its status's mark, which
//! the Viewed toggle takes the place of under the pointer.

use ensemblr_core::RepoPath;
use ensemblr_core::review::{ChangeStatus, ChangedFile};
use ensemblr_ui::parts::Dense as _;
use ensemblr_ui::probe::Probe as _;
use ensemblr_ui::tooltip::Tipped as _;
use ensemblr_ui::type_ramp::TypeRamp as _;
use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, App, ClickEvent, Context, ElementId, FocusHandle, FontWeight, HighlightStyle,
    InteractiveElement as _, IntoElement, MouseButton, MouseDownEvent, ParentElement as _,
    SharedString, StatefulInteractiveElement as _, Styled as _, StyledText, div, px,
};
use gpui_component::button::{Button, ButtonVariants as _};
use gpui_component::{ActiveTheme as _, Icon, IconName, h_flex};

use ensemblr_ui::focus::Reach as _;

use super::super::{commands, parts};
use super::ChangesTab;
use crate::command::review::ReviewCommand;
use crate::model::review::changes;
use crate::strings::review::panel as words;

/// How far a folder level indents.
const INDENT: f32 = 16.;
/// A row's inset before its first level.
const INSET: f32 = 8.;
/// The group a file row's hover shows its Viewed toggle in.
const GROUP: &str = "change-row";
/// How a viewed file's row fades while the pointer is away.
const VIEWED_OPACITY: f32 = 0.5;
/// How much of the meta ink a folder label's slashes keep.
const SLASH_OPACITY: f32 = 0.7;

/// A level's indent.
fn indent(depth: u16) -> gpui::Pixels {
    px(INSET + f32::from(depth) * INDENT)
}

/// A group's heading row.
pub(super) fn heading(group: changes::Group, count: u32, cx: &App) -> AnyElement {
    h_flex()
        .h(px(parts::ROW))
        .px_2()
        .gap_2()
        .text_small()
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(cx.theme().muted_foreground)
        .child(words::group(group))
        .child(div().font_features(parts::tnum()).child(count.to_string()))
        .into_any_element()
}

/// A folder's label in mono, its segments joined by quiet slashes. A
/// compact chain too long for the row gives up its start, so the deepest
/// folder, the one its files sit in, stays in view.
fn folder_label(label: &str, cx: &App) -> impl IntoElement {
    let slash = HighlightStyle {
        color: Some(ensemblr_ui::ink::meta(cx).opacity(SLASH_OPACITY)),
        ..HighlightStyle::default()
    };
    let mut text = String::new();
    let mut slashes = Vec::new();
    for (at, segment) in label.trim_end_matches('/').split('/').enumerate() {
        if at > 0 {
            let start = text.len();
            text.push_str(" / ");
            slashes.push((start..text.len(), slash));
        }
        text.push_str(segment);
    }
    div()
        .flex_1()
        .min_w_0()
        .overflow_hidden()
        .whitespace_nowrap()
        .text_ellipsis_start()
        .text_small()
        .font_family(cx.theme().mono_font_family.clone())
        .text_color(cx.theme().foreground)
        .child(StyledText::new(text).with_highlights(slashes))
}

impl ChangesTab {
    /// A folder's row: a click opens or closes it.
    pub(super) fn folder(
        &self,
        path: RepoPath,
        label: &str,
        depth: u16,
        collapsed: bool,
        cx: &Context<'_, Self>,
    ) -> AnyElement {
        let review = self.review.clone();
        let workspace = self.review.read(cx).shown().workspace;
        let chevron = if collapsed {
            IconName::ChevronRight
        } else {
            IconName::ChevronDown
        };
        let name = label
            .trim_end_matches('/')
            .rsplit('/')
            .next()
            .unwrap_or_default();
        h_flex()
            .id(ElementId::from(SharedString::from(format!(
                "change-folder-{path}"
            ))))
            .probe(format!("change-folder-{path}"))
            .h(px(parts::ROW))
            .w_full()
            .pl(indent(depth))
            .pr_2()
            .gap_2()
            .rounded_md()
            .text_color(cx.theme().muted_foreground)
            .hover(|style| style.bg(parts::hover_fill(cx)))
            .cursor_pointer()
            .child(Icon::new(chevron).size_3().flex_none())
            .child(ensemblr_ui::file_icon::folder(name, !collapsed).render(px(14.)))
            .child(folder_label(label, cx))
            .on_mouse_down(MouseButton::Right, {
                let path = path.clone();
                cx.listener(move |this, event: &MouseDownEvent, window, cx| {
                    this.open_menu(path.clone(), true, event.position, window, cx);
                })
            })
            .on_click(move |_, _, cx| {
                if let Some(workspace) = workspace {
                    let path = path.clone();
                    review.update(cx, |review, cx| {
                        review.update_view(
                            workspace,
                            |view| {
                                if !view.collapsed.remove(&path) {
                                    view.collapsed.insert(path);
                                }
                            },
                            cx,
                        );
                    });
                }
            })
            .into_any_element()
    }

    /// A file's row, `depth` deep, faded while `viewed`, filled while
    /// `selected`: a click opens its diff in the preview tab and gives the
    /// row the keyboard through `focus`, so ↑ ↓ step the list from it and
    /// ↵ opens its diff; a double click keeps it open, a right click opens
    /// its menu. Hover never hides the selection, and shows a viewed row
    /// whole.
    pub(super) fn file(
        &self,
        file: &ChangedFile,
        depth: u16,
        (viewed, selected): (bool, bool),
        focus: &FocusHandle,
        cx: &mut Context<'_, Self>,
    ) -> AnyElement {
        let path = file.path.clone();
        let (name, folder) = match path.as_str().rsplit_once('/') {
            Some((folder, name)) if depth == 0 => (name.to_owned(), Some(folder.to_owned())),
            Some((_, name)) => (name.to_owned(), None),
            None => (path.to_string(), None),
        };
        let menu = path.clone();
        let hover = parts::hover_fill(cx);
        h_flex()
            .id(ElementId::from(SharedString::from(format!(
                "change-{path}"
            ))))
            .probe(format!("change-{name}"))
            .aria_label(words::file_label(&name, &file.status))
            .group(GROUP)
            .h(px(parts::ROW))
            .w_full()
            .pl(indent(depth))
            .pr_1()
            .gap_2()
            .rounded_md()
            .when(selected, |row| row.bg(parts::selected_fill(cx)))
            .when(viewed, |row| row.opacity(VIEWED_OPACITY))
            .hover(move |style| {
                let style = if viewed { style.opacity(1.) } else { style };
                if selected { style } else { style.bg(hover) }
            })
            .cursor_pointer()
            .child(ensemblr_ui::file_icon::file(&name).render(px(14.)))
            .child(parts::path_cell(
                folder.as_deref(),
                &name,
                file.status == ChangeStatus::Deleted,
                cx,
            ))
            .child(self.trailing(file, viewed, cx))
            .on_click(cx.listener(move |this, event: &ClickEvent, window, cx| {
                this.keys.focus(&path, window, cx);
                let (open, path) = (this.review.clone(), path.clone());
                if event.click_count() == 2 {
                    commands::keep_open(ReviewCommand::OpenDiff, &open, path, window, cx);
                } else {
                    commands::on_file(ReviewCommand::OpenDiff, &open, path, window, cx);
                }
            }))
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(move |this, event: &MouseDownEvent, window, cx| {
                    this.open_menu(menu.clone(), false, event.position, window, cx);
                }),
            )
            .reachable_by(focus)
            .into_any_element()
    }

    /// A file row's end: at rest the viewed tick, the numbers and the
    /// mark; under the pointer the Viewed toggle over them, so nothing
    /// shifts.
    fn trailing(&self, file: &ChangedFile, viewed: bool, cx: &App) -> AnyElement {
        // A child worktree's changes are read-only: no Viewed toggle.
        let read_only = self.review.read(cx).read_only();
        let rest = h_flex()
            .gap_2()
            .group_hover(GROUP, |style| style.opacity(0.))
            .when(viewed, |rest| {
                rest.child(
                    Icon::new(IconName::Check)
                        .size_3p5()
                        .flex_none()
                        .text_color(cx.theme().muted_foreground),
                )
            })
            .child(parts::change_numbers(
                &file.status,
                changes::stats(file),
                cx,
            ))
            .child(parts::change_mark(&file.status, cx));
        h_flex()
            .relative()
            .flex_none()
            .pl_2()
            .child(rest)
            .when(!read_only, |end| {
                end.child(
                    h_flex()
                        .absolute()
                        .top_0()
                        .bottom_0()
                        .right_0()
                        .opacity(0.)
                        .group_hover(GROUP, |style| style.opacity(1.))
                        .child(self.viewed_toggle(&file.path, viewed)),
                )
            })
            .into_any_element()
    }

    /// The Viewed toggle: an eye, crossed once viewed. It never opens
    /// the diff.
    fn viewed_toggle(&self, path: &RepoPath, viewed: bool) -> impl IntoElement {
        let (review, path) = (self.review.clone(), path.clone());
        let icon = if viewed {
            IconName::EyeOff
        } else {
            IconName::Eye
        };
        let button = Button::new(SharedString::from(format!("viewed-{path}")))
            .ghost()
            .dense()
            .icon(icon)
            .tip(words::mark_viewed(viewed))
            .on_click(move |_, window, cx| {
                let handle = Some(window.window_handle());
                let path = path.clone();
                review.update(cx, |review, cx| {
                    review.set_viewed(path, !viewed, handle, cx);
                });
            });
        // The press stops here, so the row under it never opens the diff.
        div()
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .child(button)
    }
}
