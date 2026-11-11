//! The composer's folders, in the quiet line under it as Concierge's Task
//! context has them: the tab's linked directories, apart from what is
//! attached, so a link kept across sends doesn't look unsent (Ensemblr 0.2
//! ADR 0047 §6), then the attach-and-link button (its menu has Attach
//! Folder…, Link Directory…, the directories linked lately and the
//! Workspace's saved Session summaries to attach). Over the
//! field, the offer to link a folder the Workspace doesn't hold.

use ensemblr_ui::tooltip::Tipped as _;
use ensemblr_ui::type_ramp::TypeRamp as _;
use std::path::{Path, PathBuf};
use std::sync::LazyLock;

use ensemblr_ui::menu::{Menu, Row};
use ensemblr_ui::nested::{self, Inner};
use ensemblr_ui::parts::Dense as _;
use ensemblr_ui::probe::Probe as _;
use gpui::prelude::FluentBuilder as _;
use gpui::{
    Anchor, AnyElement, App, DismissEvent, Entity, Focusable as _, FontWeight,
    InteractiveElement as _, IntoElement, ParentElement as _, SharedString, Styled as _, Window,
    div, px,
};
use gpui_component::button::{Button, ButtonVariants as _};
use gpui_component::menu::PopupMenu;
use gpui_component::popover::Popover;
use gpui_component::{ActiveTheme as _, Icon, IconName, h_flex};

use crate::command::agent::AgentCommand;
use crate::model::agent::files::shown_path;
use crate::model::chat::summaries::MENU_MAX as SUMMARIES_MAX;
use crate::state::agent::files::{
    dismiss_offer, files, link, linked_of, menu_closed, menu_opened, pick_to_attach, pick_to_link,
    refresh_recents, unlink,
};
use crate::state::chat::composer::{ComposerEvent, ComposerState};
use crate::strings::agent::{files as words, label};

/// The attach menu's width.
const MENU_MIN: f32 = 220.;
const MENU_MAX: f32 = 320.;
/// A linked directory's chip, as tall as a token.
const CHIP_HEIGHT: f32 = 22.;

/// The folder icon before a linked directory's path.
const CHIP_ICON: f32 = 13.;
/// The widest chip.
const CHIP_MAX: f32 = 280.;

/// The user's home folder, which paths show as `~`.
static HOME: LazyLock<Option<PathBuf>> =
    LazyLock::new(|| std::env::var_os("HOME").map(PathBuf::from));

/// The home folder.
fn home() -> Option<&'static Path> {
    HOME.as_deref()
}

/// The quiet line's folder button: Attach Folder…, Link Directory… and the
/// Recent submenu, its menu just above the button. The menu's surface is
/// the composer's, so it opens in a raised popover frame: over the
/// composer, a bare menu would blend into it. Labelled while no
/// directory is linked, as Concierge's Add Folder is beside no Folder.
pub(crate) fn attach_button(composer: &Entity<ComposerState>, cx: &App) -> AnyElement {
    let tab = composer.read(cx).tab();
    let open = files(cx).and_then(|files| files.menu(tab)).cloned();
    let labelled = linked_of(composer.read(cx), cx).0.is_empty();
    let composer = composer.clone();
    let popover = ensemblr_ui::chrome::overlay(Popover::new("composer-attach-more"), cx)
        .p_0()
        .overlay_closable(false)
        .anchor(Anchor::BottomLeft)
        .offset(px(ensemblr_ui::parts::POPOVER_OFFSET))
        .trigger(
            ensemblr_ui::composer_frame::quiet(Button::new("composer-attach-more-button"), cx)
                .dense()
                .icon(Icon::new(gpui::assets::IconName::FolderPlus))
                .when(labelled, |button| button.label(words::ADD))
                .tip(ensemblr_ui::tooltip::Tip::new(words::MENU).rising())
                .probe("composer-attach-more-button"),
        )
        .open(open.is_some())
        .on_open_change(move |open: &bool, window, cx| {
            if *open {
                open_menu(&composer, window, cx);
            } else {
                menu_closed(&composer, cx);
            }
        })
        .when_some(open, |popover, menu| {
            popover.content(move |_, _, _| menu.clone())
        });
    div().flex_none().child(popover).into_any_element()
}

/// Opens the attach menu of `composer`'s tab, the recent directories as
/// last known, and asks for them again: the menu shows the fresh list if
/// it is still open.
pub(crate) fn open_menu(composer: &Entity<ComposerState>, window: &mut Window, cx: &mut App) {
    let menu = {
        let composer = composer.clone();
        PopupMenu::build(window, cx, move |menu, window, cx| {
            items(menu, &composer, window, cx)
        })
    };
    {
        let composer = composer.clone();
        cx.subscribe(&menu, move |_, _: &DismissEvent, cx| {
            menu_closed(&composer, cx);
            composer.update(cx, |_, cx| cx.emit(ComposerEvent::Refocus));
        })
        .detach();
    }
    menu.focus_handle(cx).focus(window, cx);
    menu_opened(composer, menu.clone(), cx);
    let app = composer.read(cx).app().clone();
    refresh_recents(&app, cx, rebuild(&menu, composer, window));
    let summaries = rebuild(&menu, composer, window);
    composer.update(cx, |state, cx| state.load_summaries(cx, summaries));
}

/// Rebuilds `menu`, if it is still open, from what `composer` knows now:
/// run once fresh recents or summaries are in.
fn rebuild(
    menu: &Entity<PopupMenu>,
    composer: &Entity<ComposerState>,
    window: &Window,
) -> impl FnOnce(&mut App) + 'static {
    let (weak, handle, composer) = (menu.downgrade(), window.window_handle(), composer.clone());
    move |cx| {
        let Some(menu) = weak.upgrade() else {
            return;
        };
        let _closed = handle.update(cx, |_, window, cx| {
            menu.update(cx, |menu, cx| {
                menu.rebuild(window, cx, |menu, window, cx| {
                    items(menu, &composer, window, cx)
                });
            });
        });
    }
}

/// The attach menu's items: the two pickers, then the recent directories,
/// each ticked while the tab links it; picking one links or unlinks it.
fn items(
    menu: PopupMenu,
    composer: &Entity<ComposerState>,
    window: &Window,
    cx: &App,
) -> PopupMenu {
    let (attach, pick_link) = (composer.clone(), composer.clone());
    let recents = files(cx)
        .map(|files| files.recents().to_vec())
        .unwrap_or_default();
    let (linked, _) = linked_of(composer.read(cx), cx);
    let command = |id| crate::command::action(crate::command::CommandId::Agent(id));
    let rows = Menu::new()
        .row(
            Row::new(label(AgentCommand::AttachFolder))
                .icon(Icon::new(IconName::Folder))
                .shortcut(command(AgentCommand::AttachFolder))
                .on_click(move |_, window, cx| pick_to_attach(&attach, window, cx)),
        )
        .row(
            Row::new(label(AgentCommand::LinkDirectory))
                .icon(Icon::new(gpui::assets::IconName::FolderInput))
                .shortcut(command(AgentCommand::LinkDirectory))
                .on_click(move |_, window, cx| pick_to_link(&pick_link, window, cx)),
        )
        .heading(words::RECENT);
    let rows = if recents.is_empty() {
        rows.row(Row::new(words::NO_RECENT).disabled(true))
    } else {
        recents.into_iter().fold(rows, |rows, dir| {
            let linked = linked.contains(&dir);
            let composer = composer.clone();
            rows.row(Row::new(shown_path(&dir, home())).checked(linked).on_click(
                move |_, window, cx| {
                    if linked {
                        unlink(&composer, &dir, window, cx);
                    } else {
                        link(&composer, vec![dir.clone()], window, cx);
                    }
                },
            ))
        })
    };
    let rows = summary_rows(rows, composer, cx);
    rows.build(menu.min_w(px(MENU_MIN)).max_w(px(MENU_MAX)), window, cx)
}

/// `rows` with the Workspace's saved Session summaries this chat may
/// attach, newest first, under their heading; nothing while there is none,
/// so the menu never shows an empty section.
fn summary_rows(rows: Menu, composer: &Entity<ComposerState>, cx: &App) -> Menu {
    let summaries = composer.read(cx).summary_choices(cx);
    if summaries.is_empty() {
        return rows;
    }
    let now = i64::try_from(ensemblr_ui::clock::now_ms(cx)).unwrap_or(i64::MAX);
    summaries.into_iter().take(SUMMARIES_MAX).fold(
        rows.heading(words::SUMMARIES),
        |rows, summary| {
            let ago = crate::strings::review::ago(summary.captured_at, now);
            let composer = composer.clone();
            rows.row(
                Row::new(words::summary_row(&summary.title, &ago))
                    .icon(Icon::new(IconName::FileText))
                    .on_click(move |_, _, cx| {
                        composer.update(cx, |state, cx| state.attach_summary(&summary, cx));
                    }),
            )
        },
    )
}

/// The open tab's linked directories for the quiet line under the
/// composer ("Linked ~/code/sibling ×"), with "applies on next send" while
/// pending; nothing while none is linked.
pub(crate) fn linked_chips(composer: &Entity<ComposerState>, cx: &App) -> Option<AnyElement> {
    let (dirs, pending) = linked_of(composer.read(cx), cx);
    if dirs.is_empty() {
        return None;
    }
    let muted = cx.theme().muted_foreground;
    Some(
        h_flex()
            .min_w_0()
            .flex_wrap()
            .items_center()
            .gap_1()
            .child(
                div()
                    .id("composer-linked-label")
                    .pr_1()
                    .text_small()
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(muted)
                    .child(words::LINKED)
                    .tip(words::LINKED_TOOLTIP),
            )
            .children(
                dirs.iter()
                    .enumerate()
                    .map(|(ix, dir)| chip(composer, ix, dir, cx)),
            )
            .when(pending, |row| {
                row.child(
                    div()
                        .pl_1()
                        .text_small()
                        .text_color(muted)
                        .child(words::PENDING),
                )
            })
            .into_any_element(),
    )
}

/// Over the field, the offer to link a folder the Workspace doesn't hold,
/// while there is one.
pub(crate) fn link_offer(composer: &Entity<ComposerState>, cx: &App) -> Option<AnyElement> {
    let folder = files(cx)
        .and_then(|files| files.offer(composer.read(cx).tab()))
        .cloned()?;
    Some(
        div()
            .px_1()
            .child(offer_row(composer, folder, cx))
            .into_any_element(),
    )
}

/// One linked directory: a folder, its path, and Unlink.
fn chip(
    composer: &Entity<ComposerState>,
    ix: usize,
    dir: &Path,
    cx: &App,
) -> impl IntoElement + use<> {
    let theme = cx.theme();
    let (composer, gone) = (composer.clone(), dir.to_owned());
    h_flex()
        .h(px(CHIP_HEIGHT))
        .max_w(px(CHIP_MAX))
        // Its icon's ink as far in as its ×'s, the × one inset from every
        // edge (`ensemblr_ui::nested`).
        .pl(px(nested::lead(CHIP_HEIGHT, CHIP_ICON).round()))
        .pr(px(nested::inset(CHIP_HEIGHT)))
        .gap_1()
        .rounded_full()
        .border_1()
        .border_color(theme.border)
        .bg(theme.muted)
        .child(
            Icon::new(IconName::Folder)
                .size(px(CHIP_ICON))
                .text_color(theme.muted_foreground),
        )
        .child(
            div()
                .min_w_0()
                .truncate()
                .font_family(theme.mono_font_family.clone())
                .text_small()
                .child(shown_path(dir, home())),
        )
        .child(
            Inner::icon(
                ("composer-unlink", ix),
                IconName::Close,
                nested::size(CHIP_HEIGHT),
            )
            .selector("composer-unlink")
            .tip(words::UNLINK)
            .on_click(move |_, window, cx| unlink(&composer, &gone, window, cx)),
        )
}

/// The offer: the folder the Workspace doesn't hold, Link directory, and
/// dismiss.
fn offer_row(
    composer: &Entity<ComposerState>,
    folder: PathBuf,
    cx: &App,
) -> impl IntoElement + use<> {
    let theme = cx.theme();
    let (linking, dismissing) = (composer.clone(), composer.clone());
    let text: SharedString = words::outside(&shown_path(&folder, home())).into();
    h_flex()
        .id("composer-link-offer")
        .gap_2()
        .text_body()
        .child(
            Icon::new(IconName::FolderOpen)
                .size(px(14.))
                .text_color(theme.muted_foreground),
        )
        .child(div().min_w_0().truncate().child(text))
        .child(
            Button::new("composer-link-offer-link")
                .dense()
                .label(words::LINK_IT)
                .on_click(move |_, window, cx| link(&linking, vec![folder.clone()], window, cx)),
        )
        .child(div().flex_1())
        .child(
            Button::new("composer-link-offer-dismiss")
                .ghost()
                .dense()
                .icon(IconName::Close)
                .tip(words::DISMISS)
                .on_click(move |_, _, cx| dismiss_offer(&dismissing, cx)),
        )
}
