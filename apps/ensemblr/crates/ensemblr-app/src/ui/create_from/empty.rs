//! What an issue list says instead of rows, and the way out it offers, in
//! Create from… and the Issues view's picker.

use ensemblr_core::ProjectId;
use ensemblr_ui::parts::Dense as _;
use ensemblr_ui::type_ramp::TypeRamp as _;
use gpui::{
    AnyElement, App, Entity, InteractiveElement as _, IntoElement, ParentElement as _, Styled as _,
    div, px,
};
use gpui_component::button::Button;
use gpui_component::{ActiveTheme as _, v_flex};

use crate::command::integrations::IntegrationsCommand;
use crate::model::trackers::Standing;
use crate::state::app::AppState;
use crate::strings::create_from as words;

/// The way out an empty list offers.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Way {
    /// Follow and read the destination's issues again.
    TryAgain,
    /// Go to the Issues view, which lists every issue.
    OpenIssues,
}

/// What a list says instead of rows.
pub(crate) struct Note {
    /// Why there are none.
    pub(crate) text: String,
    /// The button under the words.
    pub(crate) way: Option<Way>,
}

impl Note {
    /// `text` with no button.
    pub(crate) fn plain(text: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            way: None,
        }
    }
}

/// Why `project`'s Backlog in `app` lists nothing when that isn't for want of
/// issues, naming the Machine it is read from; `None` when it was read.
pub(crate) fn held_back(app: &AppState, project: ProjectId) -> Option<Note> {
    let machine = || app.project_environment_name(project);
    match app.backlog_standing(project) {
        Standing::Ready => None,
        Standing::Loading => Some(Note::plain(words::issues_loading(&machine()))),
        Standing::Offline => Some(Note::plain(words::issues_offline(&machine()))),
        Standing::Failed => Some(Note {
            text: words::issues_failed(&machine()),
            way: Some(Way::TryAgain),
        }),
    }
}

/// `text`, which says a repository has nothing waiting to start, with a way
/// to the Issues view while `app` shows one.
pub(crate) fn nothing_waiting(app: &AppState, text: impl Into<String>) -> Note {
    Note {
        text: text.into(),
        way: app.issues().connected().then_some(Way::OpenIssues),
    }
}

/// Centres `note` where the rows of `project`'s list would be, `height`
/// tall at least, its button working on `app`; `cx` supplies the theme.
pub(crate) fn view(
    note: Note,
    height: f32,
    app: &Entity<AppState>,
    project: Option<ProjectId>,
    cx: &App,
) -> AnyElement {
    let button = note.way.zip(project).map(|(way, project)| {
        let app = app.clone();
        let (id, label) = match way {
            Way::TryAgain => ("issues-try-again", words::TRY_AGAIN),
            Way::OpenIssues => ("issues-open", words::OPEN_ISSUES),
        };
        let button = Button::new(id)
            .outline()
            .dense()
            .label(label.get())
            .on_click(move |_, window, cx| match way {
                Way::TryAgain => {
                    let env = app.read(cx).project_key(project).env;
                    let handle = Some(window.window_handle());
                    crate::state::trackers::refresh_in(&app, env, handle, cx);
                }
                Way::OpenIssues => {
                    ensemblr_ui::dialog::dismiss(window, cx);
                    crate::ui::integrations::issues::run(IntegrationsCommand::ShowLinear, &app, cx);
                }
            });
        div().debug_selector(move || id.to_owned()).child(button)
    });
    v_flex()
        .min_h(px(height))
        .justify_center()
        .items_center()
        .gap_2()
        .px_3()
        .text_body()
        .text_color(cx.theme().muted_foreground)
        .child(div().w_full().text_center().child(note.text))
        .children(button)
        .into_any_element()
}
