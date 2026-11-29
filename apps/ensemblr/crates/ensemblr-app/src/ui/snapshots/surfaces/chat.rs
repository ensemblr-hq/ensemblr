//! The chat's surfaces: a tab's right-click menu, the transcript's text
//! menu, the model picker opened from the
//! composer's button; and the composer as it grows: one line, grown to
//! its cap and scrolling inside, and the `@` popup kept inside the column
//! over a grown composer at the smallest window.

use std::path::PathBuf;

use ensemblr_client::{FileMatch, IndexState, SessionDetail};
use ensemblr_ui::snapshots::SIZES;
use ensemblr_ui::title_bar::Chrome;
use gpui::{AnyView, App, Entity, Window};

use super::super::chat::composer::{app_with, chat_window, open_session, three_tabs};
use super::super::surface::Surface;
use super::surface;
use crate::model::chat::TabKey;
use crate::model::chat::composer::{Sigil, Trigger};
use crate::state::chat::composer::{Popup, PopupItem};
use crate::ui::chat::composer::ComposerView;

/// The sizes at which the ledger's opened tool line shows: not the
/// smallest, where it sits above the fold.
const LEDGER_SHOWN: [(&str, f32, f32); 4] = [SIZES[1], SIZES[2], SIZES[3], SIZES[4]];

/// Every chat surface.
pub(super) fn scenes() -> Vec<Surface> {
    vec![
        surface("hover-tabs-closed", super::on("tabs-closed"), |d| {
            d.hover("chat-tabs-closed-button");
            // Its tooltip, with ⌘⇧T.
            d.wait(600);
        }),
        surface("surface-chat-tabs-closed", super::on("tabs-closed"), |d| {
            d.click("chat-tabs-closed-button");
        }),
        surface("surface-chat-tab-menu", chat, |d| {
            d.right_click("chat-tab-1");
        }),
        surface("focus-ring-chat-tab", chat, |d| {
            // A tab behind the open one, on the keyboard, shows its close
            // button.
            d.tab_to("chat-tab-1");
        }),
        surface("surface-chat-text-menu", chat, |d| {
            // The last answer's text, just above the composer.
            d.right_click_above_bottom("chat-timeline", 170.);
        }),
        Surface {
            sizes: &LEDGER_SHOWN,
            ..surface(
                "surface-chat-tool-line-menu",
                super::super::chat::timeline::ledger_open,
                |d| {
                    d.right_click("tool-path-detail");
                },
            )
        },
        surface(
            "surface-chat-read-picture-menu",
            super::super::chat::rich::image_read,
            |d| {
                d.right_click("read-picture");
            },
        ),
        surface(
            "surface-chat-permission-mode",
            super::on("timeline-failures"),
            |d| {
                // A refusal's Permission mode menu, the mode in force checked;
                // at the smaller sizes the refusal sits above the fold.
                d.scroll_into_view("recovery-menu", "chat-timeline");
                d.click("recovery-menu");
            },
        ),
        surface("surface-composer-model-picker", chat, |d| {
            d.click("composer-picker-button");
        }),
        surface("surface-composer-attach", chat, |d| {
            d.click("composer-attach-more-button");
        }),
        surface(
            "surface-plan-hand-off",
            super::on("plan-review-pending"),
            |d| {
                // Same model, then each provider's models.
                d.click("plan-hand-off");
            },
        ),
        still("composer-problem", problem),
        surface(
            "hover-timeline-file-chip",
            super::super::chat::timeline::echo_sending,
            |d| {
                // The chip of a prompt on its way: pointer, hover and its
                // file in the tooltip; a click opens it.
                d.hover("prompt-file-chip");
                d.wait(1_000);
            },
        ),
        surface("hover-composer-file-chip", attached, |d| {
            d.hover("composer-file-chip");
            d.wait(1_000);
        }),
        surface("surface-composer-plan-tip", chat, |d| {
            // The icon toggle names itself, its state and its keys.
            d.hover("composer-plan-mode");
            d.wait(1_000);
        }),
        still("composer-grow-one", one_line),
        still("composer-grow-capped", capped),
        // The popup's height comes from the room above the composer, which
        // each size changes (ADR 0116: every view at every size).
        still("composer-popup-grown", popup_over_grown),
    ]
}

/// A scene with nothing to do once built.
fn still(name: &'static str, build: fn(Chrome, &mut Window, &mut App) -> AnyView) -> Surface {
    Surface {
        act: None,
        ..surface(name, build, |_| {})
    }
}

/// Three tabs, the open one's transcript with rows of every kind.
fn chat(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    filled(chrome, window, cx, |_, _, _| {})
}

/// [`chat`], `then` run on its composer.
fn filled(
    chrome: Chrome,
    window: &mut Window,
    cx: &mut App,
    then: impl FnOnce(&Entity<ComposerView>, &mut Window, &mut App),
) -> AnyView {
    let app = app_with(three_tabs(), TabKey::Session(open_session()), None);
    chat_window(
        app,
        Some(SessionDetail::default()),
        chrome,
        window,
        cx,
        |_, composer, window, cx| {
            if let Some(composer) = composer {
                then(composer, window, cx);
            }
        },
    )
}

/// `count` lines of a long request.
fn lines(count: usize) -> String {
    (1..=count)
        .map(|n| format!("{n}. Keep the dock's height when a Workspace switches, and say why."))
        .collect::<Vec<_>>()
        .join("\n")
}

/// One line typed: the field at its smallest.
fn one_line(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    filled(chrome, window, cx, |composer, window, cx| {
        composer.update(cx, |composer, cx| {
            composer.fill("Fix the flaky dock test", window, cx);
        });
    })
}

/// Eighty lines: the field at two fifths of the window, scrolled to the
/// caret at the end.
fn capped(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    filled(chrome, window, cx, |composer, window, cx| {
        composer.update(cx, |composer, cx| composer.fill(&lines(80), window, cx));
    })
}

/// A draft the composer couldn't send yet, its strip saying why: an
/// attachment still storing, Send held.
fn problem(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    filled(chrome, window, cx, |composer, window, cx| {
        composer.update(cx, |composer, cx| {
            composer.fill("Ship it once the checks pass with ", window, cx);
            let token = composer
                .state()
                .update(cx, |state, _| state.storing_token("notes.md"));
            composer.input().update(cx, |input, cx| {
                let end = input.value().len();
                let _ = input.replace_range_with_token(end..end, token, window, cx);
            });
            composer.state().update(cx, |state, cx| {
                state.show_problem(crate::strings::chat::composer::STILL_STORING.get(), cx);
            });
        });
    })
}

/// The owner's draft: a request and the issue it is about, attached as a
/// chip that opens it.
fn attached(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    filled(chrome, window, cx, |composer, window, cx| {
        composer.update(cx, |composer, cx| {
            composer.fill(
                "Work on TSC-333: Post-QA: AppImage packaging and self-update. The issue is \
                 attached. ",
                window,
                cx,
            );
            let issue = ensemblr_core::attachment::Attachment {
                kind: ensemblr_core::attachment::AttachmentKind::Issue,
                name: "issue-TSC-333.md".to_owned(),
                path: PathBuf::from(".context/attachments/0a1b/issue-TSC-333.md"),
                bytes: 4_096,
                preview: None,
            };
            let token = composer
                .state()
                .update(cx, |state, _| state.attached_token(issue));
            composer.input().update(cx, |input, cx| {
                let end = input.value().len();
                let _ = input.replace_range_with_token(end..end, token, window, cx);
            });
        });
    })
}

/// Twelve lines and an `@` query: the popup shrinks to stay in the column.
fn popup_over_grown(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    filled(chrome, window, cx, |composer, window, cx| {
        let text = format!("{}\nLook at @tabs", lines(12));
        let at = text.rfind('@').unwrap_or_default();
        composer.update(cx, |composer, cx| {
            composer.fill(&text, window, cx);
            let popup = Popup {
                trigger: Trigger {
                    sigil: Sigil::Files,
                    at,
                    query: "tabs".to_owned(),
                },
                items: files(),
                selected: 0,
                index: Some(IndexState::Ready),
            };
            composer
                .state()
                .update(cx, |state, cx| state.show_popup(popup, cx));
        });
    })
}

/// Files whose names match "tabs".
fn files() -> Vec<PopupItem> {
    [
        "apps/ensemblr/crates/ensemblr-app/src/ui/chat/tabs.rs",
        "apps/ensemblr/crates/ensemblr-app/src/model/chat/tabs.rs",
        "apps/ensemblr/crates/ensemblr-app/src/state/chat/tabs.rs",
        "apps/ensemblr/crates/ensemblr-app/src/strings/chat/tabs.rs",
        "apps/ensemblr/crates/ensemblr-app/src/ui/chat/tabs/tab.rs",
        "apps/ensemblr/crates/ensemblr-app/src/ui/chat/tabs/strip.rs",
        "apps/ensemblr/crates/ensemblr-app/src/ui/snapshots/chat/tabs.rs",
        "docs/plan/ensemblr/design/tabs.md",
        "docs/plan/ensemblr/design/tabs-overflow.md",
    ]
    .into_iter()
    .map(|path| {
        let at = u32::try_from(path.rfind("tabs").unwrap_or(0)).unwrap_or(0);
        PopupItem::File(FileMatch {
            path: PathBuf::from(path),
            dir: false,
            positions: (at..at + 4).collect(),
        })
    })
    .collect()
}
