//! The pane's choices are read again once the Project's Environment comes
//! back, and an answer to an earlier reading changes nothing.

use ensemblr_client::ForgeInfo;
use ensemblr_core::forge::{Forge, ForgeCapabilities};
use ensemblr_core::paths::Places;
use gpui::{AppContext as _, Entity, TestAppContext};
use serde_json::{Value, json};

use super::PickupChoices;
use crate::model::pickup_choices::Labels;
use crate::model::workspaces::testing::{project, project_id};
use crate::runtime::{self, Io};
use crate::state::app::AppState;
use crate::state::automations::Automations;
use crate::state::fake_daemon::{FakeDaemon, done, overview, subscribed, wait_until};

/// A daemon holding Project 1 on GitHub, whose one label is `ready`.
fn daemon() -> FakeDaemon {
    FakeDaemon::start(|request| match request["type"].as_str() {
        Some("subscribe_workspaces") => {
            let mut held = project(1, "website");
            held.forge = Some(ForgeInfo {
                forge: Forge::Github,
                host: "github.com".to_owned(),
                path: "acme/website".to_owned(),
                web_url: "https://github.com/acme/website".to_owned(),
                capabilities: ForgeCapabilities::default(),
            });
            let held = serde_json::to_value(held).expect("it serialises");
            subscribed(&json!([held]), &json!([]))
        }
        Some("integrations") => overview(&[], &[]),
        Some("automation") => json!({"ok": {
            "type": "automation", "answer": "labels",
            "names": ["ready"], "truncated": false,
        }}),
        _ => done(),
    })
}

/// An app on `fake`, which the runtime it returns serves.
fn app(fake: &FakeDaemon, cx: &mut TestAppContext) -> (tokio::runtime::Runtime, Entity<AppState>) {
    FakeDaemon::allow(cx);
    let dir = std::env::temp_dir().join(format!(
        "ensemblr-app-test-pickup-choices-{}",
        std::process::id()
    ));
    let places = Places {
        root: dir.join("root"),
        config_dir: dir.join("config"),
        data_dir: dir.join("data"),
        socket: fake.socket().to_path_buf(),
    };
    let runtime = runtime::start().expect("the runtime starts");
    let io = Io::new(runtime.handle().clone());
    let app = cx.new(|cx| AppState::connect(&io, places, cx));
    (runtime, app)
}

/// The choices of `app`'s Project 1.
fn choices_of(app: &Entity<AppState>, cx: &mut TestAppContext) -> Entity<PickupChoices> {
    let automations = cx.new(|cx| Automations::new(app.clone(), Some(project_id(1)), cx));
    cx.new(|cx| PickupChoices::new(app, &automations, cx))
}

/// The forge's labels as `choices` has them.
fn labels(choices: &Entity<PickupChoices>, cx: &mut TestAppContext) -> Option<Labels> {
    choices.read_with(cx, |choices, _| {
        choices
            .sources()
            .forge
            .as_ref()
            .map(|(_, labels)| labels.clone())
    })
}

/// The labels once `ready` was read.
fn read() -> Labels {
    Labels::Read {
        names: vec!["ready".to_owned()],
        truncated: false,
    }
}

/// How often `fake` was asked for the forge's labels.
fn asked(fake: &FakeDaemon) -> usize {
    let sent: Vec<Value> = fake.requests("automation");
    sent.iter()
        .filter(|request| request["op"] == "forge_labels")
        .count()
}

#[gpui::test]
fn choices_opened_before_the_connection_are_read_once_it_answers(cx: &mut TestAppContext) {
    let fake = daemon();
    let (_runtime, app) = app(&fake, cx);

    let choices = choices_of(&app, cx);

    wait_until(cx, |cx| labels(&choices, cx) == Some(read()));
}

#[gpui::test]
fn choices_are_read_again_after_the_connection_came_back(cx: &mut TestAppContext) {
    let fake = daemon();
    let (_runtime, app) = app(&fake, cx);
    wait_until(cx, |cx| {
        app.read_with(cx, |app, _| app.store().project(project_id(1)).is_some())
    });
    let choices = choices_of(&app, cx);
    wait_until(cx, |cx| labels(&choices, cx) == Some(read()));
    assert_eq!(asked(&fake), 1);

    fake.drop_connections();

    wait_until(cx, |_| asked(&fake) == 2);
    wait_until(cx, |cx| labels(&choices, cx) == Some(read()));
}
