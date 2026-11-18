//! What runs in a Workspace's dock, on its row: one glyph on the line under
//! its name, before its Environment's chip, while a Run script or a Shell's
//! program runs, so a dev server left up shows without opening the
//! Workspace. The Run tab's play triangle while a Run script runs, else the
//! Terminal tab's prompt; what runs is in its tooltip. It is the line's ink,
//! with no hue and no motion: a row carries hue only for its status, and a
//! dev server runs for hours.

use ensemblr_client::Running;
use ensemblr_core::WorkspaceId;
use ensemblr_core::settings::RunIcon;
use ensemblr_ui::probe::Probe as _;
use ensemblr_ui::tooltip::Tipped as _;
use gpui::{
    App, ElementId, InteractiveElement as _, ParentElement as _, SharedString, Styled as _, div, px,
};
use gpui_component::Icon;

use crate::strings::sidebar as words;

/// The glyph for `running` on `workspace`'s row; `None` while nothing runs.
pub(crate) fn glyph(
    workspace: WorkspaceId,
    running: &[Running],
    cx: &App,
) -> Option<gpui::Stateful<gpui::Div>> {
    if running.is_empty() {
        return None;
    }
    let id = format!("running-{workspace}");
    Some(
        div()
            .id(ElementId::from(SharedString::from(id.clone())))
            .probe(id)
            .flex_none()
            .flex()
            .items_center()
            .tip(words::running(running))
            .child(
                Icon::default()
                    .path(icon(running))
                    .size(px(ensemblr_ui::status_mark::SIZE))
                    .text_color(ensemblr_ui::ink::meta(cx)),
            ),
    )
}

/// The name's tooltip `tip` with what runs after it: under the pointer, or
/// with the keyboard on the row, the pin and menu cover the glyph and its
/// tooltip at the line's end.
pub(super) fn with_running(tip: String, running: &[Running]) -> String {
    if running.is_empty() {
        return tip;
    }
    format!("{tip}\n{}", words::running(running))
}

/// The Run tab's icon while a Run script runs, the Terminal tab's while
/// only a Shell's program does.
fn icon(running: &[Running]) -> SharedString {
    if running
        .iter()
        .any(|program| matches!(program, Running::RunScript { .. }))
    {
        crate::ui::dock::run_icon(RunIcon::Play)
    } else {
        "icons/terminal.svg".into()
    }
}

#[cfg(test)]
mod tests {
    use ensemblr_client::Running;

    use super::{icon, with_running};
    use crate::strings::sidebar::running;

    fn dev() -> Running {
        Running::RunScript {
            script: "dev".to_owned(),
            port: Some(3000),
        }
    }

    fn bun() -> Running {
        Running::Shell {
            ordinal: 2,
            command: "bun".to_owned(),
        }
    }

    #[test]
    fn a_run_script_shows_the_run_tabs_triangle_even_beside_a_busy_shell() {
        assert_eq!(icon(&[bun(), dev()]), "icons/play.svg");
        assert_eq!(icon(&[bun()]), "icons/terminal.svg");
    }

    #[test]
    fn the_names_tooltip_says_what_runs_where_the_pin_and_menu_hide_the_glyph() {
        let tip = "Hero image\nIdle".to_owned();
        assert_eq!(with_running(tip.clone(), &[]), tip);
        assert_eq!(
            with_running(tip, &[dev()]),
            "Hero image\nIdle\ndev runs on :3000"
        );
    }

    #[test]
    fn the_tooltip_names_each_program_its_port_and_its_shell() {
        let first_shell = Running::Shell {
            ordinal: 1,
            command: "vim".to_owned(),
        };
        let no_port = Running::RunScript {
            script: "check".to_owned(),
            port: None,
        };
        assert_eq!(
            running(&[dev(), no_port, first_shell, bun()]),
            "dev runs on :3000\ncheck runs\nvim runs in Terminal\nbun runs in Terminal 2",
        );
    }
}
