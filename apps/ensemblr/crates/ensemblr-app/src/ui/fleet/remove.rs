//! "Remove <name> from the Fleet?": the confirmation, which names the
//! Machines that one added. Nothing else leaves with it (Assumption D11).

use ensemblr_core::fleet::MachineKey;
use ensemblr_ui::dialog::{self, Kind, Size};
use ensemblr_ui::parts::Dense as _;
use ensemblr_ui::type_ramp::TypeRamp as _;
use gpui::{App, Entity, ParentElement as _, Window, div};
use gpui_component::WindowExt as _;
use gpui_component::button::{Button, ButtonVariants as _};

use crate::state::app::AppState;
use crate::strings::fleet as words;

/// Asks before removing `key`, `name` to the user.
pub(crate) fn confirm(
    app: &Entity<AppState>,
    key: MachineKey,
    name: &str,
    added: &[String],
    window: &mut Window,
    cx: &mut App,
) {
    let (app, title, body) = (
        app.clone(),
        words::remove_title(name),
        words::remove_body(name, added),
    );
    dialog::open(
        Kind::Confirm,
        Size::Small,
        window,
        cx,
        move |dialog, _, _| {
            let app = app.clone();
            let remove = Button::new("fleet-remove-ok")
                .dense()
                .danger()
                .label(words::REMOVE_OK)
                .on_click(move |_, window, cx| {
                    app.update(cx, |app, cx| app.remove_from_fleet(key, cx));
                    window.close_dialog(cx);
                });
            (
                title.clone().into(),
                dialog
                    .child(div().text_body().child(body.clone()))
                    .footer(dialog::footer(words::CANCEL, remove, false)),
            )
        },
    );
}
