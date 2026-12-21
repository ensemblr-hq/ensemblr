//! Rich answers in Ensemblr's timeline (ADR 0132): a coloured code block, a
//! chart, a picture in the worktree, and a picture on the web the daemon
//! refused, with *Load image*. Each is the answer to one prompt, in the
//! Main window; one more turn reads that picture with the agent's `Read`,
//! its call opened to the picture. The pictures come from a resolver that
//! stands in for the daemon.

use std::path::PathBuf;
use std::sync::{Arc, OnceLock};

use ensemblr_client::{BlockReason, SessionState};
use ensemblr_core::timeline::{EntryKind, TimelineSeq};
use ensemblr_ui::markdown::{Media, Resolver, Resolving};
use ensemblr_ui::snapshots::SIZES;
use ensemblr_ui::title_bar::Chrome;
use gpui::{AnyView, App, AppContext as _, SharedString, Window};
use image::{Rgba, RgbaImage};

use super::super::{Chromes, Scene};
use super::composer::{MakeTimeline, timeline_window};
use super::fixtures;
use super::timeline::app;
use crate::state::chat::timeline::SessionTimeline;
use crate::strings::chat::pictures::why;

/// The picture in the worktree the answer names.
const PICTURE: &str = "docs/login-before-after.png";
/// The picture on the web the daemon refused.
const REFUSED: &str = "https://ci.example.com/badges/coverage.png";

const CODE: &str = r#"The redirect kept the query string, so a crafted `next` could send you anywhere. It's checked against the app's own origin now:

```rust
/// Where to send the user after signing in: `next` if it stays on this
/// origin, the dashboard otherwise.
pub fn after_sign_in(next: Option<&str>, origin: &Url) -> Url {
    const FALLBACK: &str = "/dashboard";
    let wanted = next.and_then(|next| origin.join(next).ok());
    match wanted {
        Some(url) if url.origin() == origin.origin() => url,
        _ => origin.join(FALLBACK).expect("a fixed path joins"),
    }
}
```

The three tests in `redirect.rs` cover an absolute URL, `//evil.test` and a plain path."#;

const CHART: &str = "Cold start across the last six builds, in milliseconds:\n\n\
```chart\n{\"mark\": \"bar\", \"title\": \"Cold start\", \"data\": {\"values\": [\
{\"build\": \"#412\", \"ms\": 840}, {\"build\": \"#413\", \"ms\": 812}, {\"build\": \"#414\", \"ms\": 905}, \
{\"build\": \"#415\", \"ms\": 640}, {\"build\": \"#416\", \"ms\": 610}, {\"build\": \"#417\", \"ms\": 598}]}, \
\"encoding\": {\"x\": {\"field\": \"build\", \"type\": \"ordinal\", \"title\": \"Build\"}, \
\"y\": {\"field\": \"ms\", \"type\": \"quantitative\", \"title\": \"Cold start\", \"unit\": \"ms\"}}}\n```\n\n\
The drop at #415 is the lazy font load.";

/// An answer citing two files of the worktree, a type and a command in
/// code: the first two are chips, the others stay code. A second paragraph
/// wraps with chips on consecutive lines.
const CITED: &str = "The guard is in `apps/x/src/lib.rs` and its caller at `src/a.rs:40`. It returns a `Vec<T>`; run `cargo test` to check it.\n\nA wider sweep touches `src/a.rs:40`, `apps/x/src/lib.rs`, `src/a.rs:40`, `apps/x/src/lib.rs`, `src/a.rs:40` and `apps/x/src/lib.rs` in turn, so chips sit on consecutive lines of one wrapped paragraph.";

/// The code spans of [`CITED`] the daemon confirms, and where each is.
const CONFIRMED: [(&str, &str); 2] = [
    ("apps/x/src/lib.rs", "/work/apps/x/src/lib.rs"),
    ("src/a.rs:40", "/work/src/a.rs"),
];

/// Ensemblr's rich answers' scenes.
pub(super) fn scenes() -> Vec<Scene> {
    let scene = |name, build| Scene {
        name,
        sizes: &SIZES,
        chromes: Chromes::Both,
        build,
    };
    vec![
        scene("timeline-rich-code", code),
        scene("timeline-rich-chart", chart),
        scene("timeline-rich-picture", picture),
        scene("timeline-rich-blocked", blocked),
        scene("timeline-rich-image-read", image_read),
        scene("answer-path-chips", answer_path_chips),
    ]
}

/// The stand-in for the daemon: the worktree's picture shows, the web's is
/// refused with *Load image*.
struct Pictures;

impl Resolver for Pictures {
    fn scope(&self) -> SharedString {
        "snapshots".into()
    }

    fn resolve(&self, reference: &str, link: bool, _: &mut App) -> Resolving {
        let media = self.known(reference, link).unwrap_or(Media::Link);
        Box::pin(std::future::ready(media))
    }

    fn load_once(&self, url: &str, cx: &mut App) -> Resolving {
        self.resolve(url, false, cx)
    }

    fn known(&self, reference: &str, _: bool) -> Option<Media> {
        Some(match reference {
            PICTURE => Media::file(picture_file()),
            REFUSED => Media::Blocked {
                name: "ci.example.com".into(),
                reason: why(BlockReason::WebOff).into(),
                load: true,
            },
            _ => Media::Link,
        })
    }
}

/// The picture's file, made once: two panels in soft tones, the same bytes
/// every run.
pub(crate) fn picture_file() -> PathBuf {
    static FILE: OnceLock<PathBuf> = OnceLock::new();
    FILE.get_or_init(|| {
        let (width, height) = (1200, 640);
        let picture = RgbaImage::from_fn(width, height, |x, y| {
            let before = x < width / 2;
            let lift = u8::try_from(y * 40 / height).unwrap_or(0);
            let (r, g, b) = if before {
                (214, 206, 196)
            } else {
                (188, 204, 226)
            };
            let edge = x % (width / 2) < 48 || y < 48 || y > height - 48;
            let panel = if edge { 18 } else { 0 };
            Rgba([
                u8::saturating_sub(r, panel).saturating_add(lift),
                u8::saturating_sub(g, panel).saturating_add(lift),
                u8::saturating_sub(b, panel),
                255,
            ])
        });
        super::super::fixtures::picture_file("login.png", &picture)
    })
    .clone()
}

/// The Main window, its open tab's one turn `prompt` answered by `answer`,
/// whose code spans in `files` the daemon confirmed as files.
fn turn(
    prompt: &'static str,
    answer: &'static str,
    files: &[(&str, &str)],
    chrome: Chrome,
    window: &mut Window,
    cx: &mut App,
) -> AnyView {
    let files: Vec<(String, PathBuf)> = files
        .iter()
        .map(|(code, path)| ((*code).to_owned(), PathBuf::from(path)))
        .collect();
    let make: MakeTimeline = Box::new(move |_, cx| {
        let rows = vec![fixtures::prompt(1, 1, prompt), fixtures::text(2, 1, answer)];
        let files = files.clone();
        cx.new(|_| {
            SessionTimeline::with_rows(
                fixtures::session(),
                rows,
                Vec::new(),
                Some(fixtures::idle_detail()),
            )
            .with_media(Arc::new(Pictures))
            .with_paths(TimelineSeq(2), files)
        })
    });
    timeline_window(
        app(SessionState::Idle),
        Some(make),
        chrome,
        window,
        cx,
        |_, _, _, _| {},
    )
}

/// An answer with a code block, coloured.
fn code(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    turn(
        "Why does the login redirect go off-site?",
        CODE,
        &[],
        chrome,
        window,
        cx,
    )
}

/// An answer with a chart.
fn chart(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    turn(
        "How has cold start moved lately?",
        CHART,
        &[],
        chrome,
        window,
        cx,
    )
}

/// An answer with a picture from the worktree.
fn picture(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    turn(
        "Show me the login screen before and after.",
        "Before on the left, after on the right:\n\n![The login screen](docs/login-before-after.png)\n\nThe button now sits under the fields.",
        &[],
        chrome,
        window,
        cx,
    )
}

/// An answer with a picture on the web, refused while *Load images from
/// the web* is off.
fn blocked(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    turn(
        "What's the coverage badge say?",
        "CI publishes it here:\n\n![Coverage](https://ci.example.com/badges/coverage.png)\n\nThe last run was 84%.",
        &[],
        chrome,
        window,
        cx,
    )
}

/// An answer citing files in code: two are chips, a type and a command
/// stay code.
pub(in crate::ui::snapshots) fn answer_path_chips(
    chrome: Chrome,
    window: &mut Window,
    cx: &mut App,
) -> AnyView {
    turn(
        "Where is the sign-in guard?",
        CITED,
        &CONFIRMED,
        chrome,
        window,
        cx,
    )
}

/// A turn that read the worktree's picture, its work and its call open to
/// the picture.
pub(in crate::ui::snapshots) fn image_read(
    chrome: Chrome,
    window: &mut Window,
    cx: &mut App,
) -> AnyView {
    let make: MakeTimeline = Box::new(move |_, cx| {
        let read = fixtures::entry(
            3,
            1,
            EntryKind::ToolResult {
                call: String::new(),
                output: "[an image, image/png]".to_owned(),
                is_error: false,
                truncated: false,
            },
        );
        let rows = vec![
            fixtures::prompt(1, 1, "Does the login screen match the mock?"),
            fixtures::tool_call(
                2,
                1,
                "Read",
                serde_json::json!({"file_path": PICTURE}),
                &[read],
            ),
            fixtures::text(
                4,
                1,
                "It does, apart from the button: the mock has it under the fields, the screen beside them.",
            ),
        ];
        let timeline = cx.new(|_| {
            SessionTimeline::with_rows(
                fixtures::session(),
                rows,
                Vec::new(),
                Some(fixtures::idle_detail()),
            )
            .with_media(Arc::new(Pictures))
        });
        timeline.update(cx, |timeline, cx| {
            timeline.toggle_turn(1, cx);
            timeline.toggle(TimelineSeq(2), cx);
        });
        timeline
    });
    timeline_window(
        app(SessionState::Idle),
        Some(make),
        chrome,
        window,
        cx,
        |_, _, _, _| {},
    )
}
