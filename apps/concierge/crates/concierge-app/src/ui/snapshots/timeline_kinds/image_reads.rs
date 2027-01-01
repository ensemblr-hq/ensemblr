//! The gallery's image reads: a read of a photo folded with the picture's
//! icon, opened to a landscape and a portrait picture, and the quiet
//! placeholders of a file that is gone and one too large, in Concierge's
//! words and in Ensemblr's. And ledgers opened under a sub-agent's card
//! and a turn's work line, for the hovered nested line, and a sub-agent's
//! Result holding a wide table of prose, which stays inside the card.

use std::sync::Arc;
use std::time::Duration;

use ensemblr_ui::timeline::read_pictures::{NO_FILE, TOO_LARGE};
use ensemblr_ui::timeline::{
    CallInput, CallState, Entry, ImageShown, InCard, Line, Picture, ReadImage, SubAgent,
    SubAgentResult, ToolCall, ToolKind, WorkLine,
};
use gpui::RenderImage;
use image::{Frame, RgbaImage};

use super::fixtures::{every_kind, line, prompt};

const REWIND: &str = "/home/ada/refs-petrenko/rewind.jpg";
const HARBOUR: &str = "/home/ada/refs-petrenko/harbour.jpg";
const STAIRS: &str = "/home/ada/refs-petrenko/stairs.jpg";
const SCAN: &str = "/home/ada/refs-petrenko/scan.tiff";

/// One channel `t` of the way from `a` to `b`.
fn blend(a: u8, b: u8, t: f32) -> u8 {
    let value = f32::from(a) + (f32::from(b) - f32::from(a)) * t;
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "clamped to a channel's range first"
    )]
    let channel = value.round().clamp(0., 255.) as u8;
    channel
}

/// A photo of a sea at dusk, `width` × `height`, drawn: a sky that warms
/// to the horizon, a low sun and darker water under it.
fn photo(width: u32, height: u32) -> Picture {
    let horizon = height * 3 / 5;
    let (sun_x, sun_y, sun_r) = (width / 2, horizon - height / 10, width.min(height) / 9);
    let image = RgbaImage::from_fn(width, height, |x, y| {
        let mix = |top: [u8; 3], bottom: [u8; 3], at: u32, span: u32| {
            #[expect(clippy::cast_precision_loss, reason = "a fixture's few hundred px")]
            let t = at as f32 / span.max(1) as f32;
            [0, 1, 2].map(|n| blend(top[n], bottom[n], t))
        };
        let (dx, dy) = (x.abs_diff(sun_x), y.abs_diff(sun_y));
        let [red, green, blue] = if dx * dx + dy * dy < sun_r * sun_r {
            [255, 214, 150]
        } else if y < horizon {
            mix([62, 84, 140], [238, 150, 112], y, horizon)
        } else {
            mix([70, 74, 110], [28, 34, 58], y - horizon, height - horizon)
        };
        // GPUI draws BGRA.
        image::Rgba([blue, green, red, 255])
    });
    Arc::new(RenderImage::new(vec![Frame::new(image)]))
}

/// A finished read of `path`, worded as `technical` words it, showing
/// `shown` once opened; folded without it.
fn read(key: &str, path: &str, technical: bool, shown: Option<ImageShown>) -> Line {
    let name = path.rsplit('/').next().unwrap_or(path);
    let target = if technical {
        path.trim_start_matches("/home/ada/")
    } else {
        name
    };
    let mut call = ToolCall::new(ToolKind::Read, "Read");
    call.target = Some(target.to_owned().into());
    call.target_full = Some(path.to_owned().into());
    call.state = CallState::Done;
    call.duration = Some(Duration::from_millis(300));
    call.input = CallInput::Json(format!("{{\n  \"file_path\": \"{path}\"\n}}").into());
    call.output_head = Some("[an image, image/jpeg]".into());
    call.file = Some(path.into());
    call.open = shown.is_some();
    call.image = Some(ReadImage {
        name: name.to_owned().into(),
        shown: shown.unwrap_or(ImageShown::Loading),
        details_open: false,
    });
    line(key, Entry::Tool(call))
}

/// A drawn photo `drawn` px big, standing for one of `size` at `path`.
fn picture(drawn: (u32, u32), size: (u32, u32), path: &str) -> ImageShown {
    ImageShown::Picture {
        picture: photo(drawn.0, drawn.1),
        path: path.into(),
        size,
    }
}

/// A folded read, then one opened to a landscape picture.
pub(super) fn landscape(technical: bool) -> Vec<Line> {
    vec![
        prompt("p", "What's in the reference shots?"),
        read("folded", HARBOUR, technical, None),
        read(
            "opened",
            REWIND,
            technical,
            Some(picture((480, 270), (1_920, 1_080), REWIND)),
        ),
    ]
}

/// A read opened to a portrait picture.
pub(super) fn portrait() -> Vec<Line> {
    vec![
        prompt("p", "And the one from the stairwell?"),
        read(
            "opened",
            STAIRS,
            false,
            Some(picture((270, 480), (1_080, 1_920), STAIRS)),
        ),
    ]
}

/// Reads that can't show: a file that is gone, and one too large, its
/// Details opened.
pub(super) fn placeholders() -> Vec<Line> {
    let unshown = |reason: ensemblr_lang::Msg| ImageShown::Unshown {
        reason: reason.into(),
    };
    let mut large = read("large", SCAN, false, Some(unshown(TOO_LARGE)));
    if let Entry::Tool(call) = &mut large.entry
        && let Some(image) = &mut call.image
    {
        image.details_open = true;
    }
    vec![
        prompt("p", "Compare the shots with the scan"),
        read("gone", REWIND, false, Some(unshown(NO_FILE))),
        large,
    ]
}

/// An opened sub-agent card's `asked`, running or done.
fn agent(key: &str, asked: &str, state: CallState) -> Line {
    line(
        key,
        Entry::SubAgent(SubAgent {
            asked: asked.to_owned().into(),
            kind: Some("general-purpose".into()),
            mark: None,
            steps: 40,
            took: Some(Duration::from_secs(298)),
            state,
            open: true,
            stacked: false,
            stoppable: false,
        }),
    )
}

/// The owner's table: four columns, three of them sentences.
const SCORES: &str = "\
| Category | Option 1 | Option 2 | References |
| --- | --- | --- | --- |
| 1. Period | 6.5: lowercase in the Avant Garde style with sunset slices is true 1978–84. But the even hairline gaps read as a modern scanline filter, and the smooth gradient on the icon is a 2016 look | 5.5: black extended italic with lanes is a period device. But cream type sits apart from small flat bars, and nothing in the emblem touches a letter, so it reads as 2020s esports | 9: emblem and name interlock, with a real CRT grille |
| 2. Idea | 4: one gradient fuses the three lines into a single outlined e. The sunset says retro, not agents in parallel, and any tool whose name starts with E could wear it | 6: three colours read as three agents, each in its own lane, and they carry from the trails to the icon. A CI runner could still claim parallel lanes | 9 (each for its own subject): every emblem is an object only that subject has |
| 5. Scale | 4.5: the mid-size wordmark reads struck through. The icon becomes a striped disc at 32 px and a dot at 16 px | 5: the wordmark tiers are right. The icon fails at 32 and 16 px, and the symbolic is a plain solid italic e at every size | n/a |
";

/// A sub-agent's card opened to its steps and its Result: a wide table of
/// prose, which must stay inside the card.
pub(super) fn sub_agent_table() -> Vec<Line> {
    let mut lines = vec![
        prompt("p", "Score both logo options"),
        agent("agent", "Council r1: Claude member", CallState::Done),
    ];
    lines.extend(
        every_kind(&CallState::Done)
            .into_iter()
            .take(2)
            .map(|line| line.as_card_step(InCard::Inside)),
    );
    lines.push(
        line(
            "agent",
            Entry::SubAgentResult(SubAgentResult::Reported {
                markdown: format!("Scores out of 10.\n\n{SCORES}").into(),
                refused: false,
            }),
        )
        .as_card_step(InCard::Last { stacked: false }),
    );
    lines
}

/// A sub-agent's card opened to its steps, and a turn's work line opened
/// to its ledger: the nested lines the hover scenes point at.
pub(super) fn nested(technical: bool) -> Vec<Line> {
    let card = agent("agent", "Council r1: Claude member", CallState::Running);
    let steps = || every_kind(&CallState::Done).into_iter().take(3);
    let mut lines = vec![card];
    lines.extend(
        steps()
            .zip([
                InCard::Inside,
                InCard::Inside,
                InCard::Last { stacked: false },
            ])
            .map(|(line, place)| line.as_card_step(place)),
    );
    lines.push(line(
        "work",
        Entry::Work(WorkLine {
            worked: Some(Duration::from_secs(9)),
            calls: 3,
            failed_calls: 0,
            failure: None,
            open: true,
        }),
    ));
    lines.extend(steps().map(|step| {
        let mut step = step.as_step();
        step.id.key = format!("w{}", step.id.key).into();
        step
    }));
    lines.push(read(
        "image",
        REWIND,
        technical,
        Some(picture((480, 270), (1_920, 1_080), REWIND)),
    ));
    lines
}
