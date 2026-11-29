//! The Tasks and storage pane of Settings (ADR 0051, 0101): the Tasks and
//! everything Concierge and its Tasks keep on disk. The totals at the top,
//! the Tasks live and deleted with their files, which can be picked and
//! deleted together, "Clean up deleted Tasks", the orphans and the speech
//! model. Every file it removes goes to the trash, and only after a
//! question that lists it with its size; the daemon does the moving.

mod confirm;
mod items;
mod selection;
mod tasks;
mod totals;

use std::path::PathBuf;

use concierge_client::{StorageItem, StorageReport};
use ensemblr_ui::parts::Dense as _;
use ensemblr_ui::refresh::Refresh;
use gpui::{
    AnyElement, Context, Entity, IntoElement, ParentElement as _, Render, SharedString,
    Styled as _, Subscription, Window, div,
};
use gpui_component::button::{Button, ButtonVariants as _};
use gpui_component::{ActiveTheme as _, Disableable as _, IconName, h_flex, v_flex};

use self::confirm::{TrashQuestion, confirm_trash as ask};
use self::items::{ItemRow, item_row};
use super::parts::sections;
use super::parts::{Waiting, alert, alert_of, code, group, note, row, section, waiting};
use crate::model::network::shown_path;
use crate::model::status::Connection;
use crate::model::storage::{
    Batch, CLEANUP_LINE, INTRO, ORPHANS_LINE, SPEECH_MODEL_NOTE, items as count,
};
use crate::state::storage::StorageModel;
use crate::words::{msg, tr_with};

/// What the pane says while it has no report to show.
const WAITING: Waiting = Waiting {
    retry: "storage-retry",
    failed: msg("settings-storage-waiting-failed"),
    loading: msg("settings-storage-waiting-loading"),
};

/// The pane.
pub(crate) struct StoragePane {
    model: Entity<StorageModel>,
    /// The user's home, to show paths under it from `~`.
    home: Option<PathBuf>,
    _subscriptions: Vec<Subscription>,
}

impl StoragePane {
    pub(crate) fn new(model: Entity<StorageModel>, cx: &mut Context<'_, Self>) -> Self {
        let subscriptions = vec![cx.observe(&model, |_, _, cx| cx.notify())];
        Self {
            model,
            home: std::env::var_os("HOME").map(PathBuf::from),
            _subscriptions: subscriptions,
        }
    }

    /// The line at the top, with the way to measure again.
    fn header(&self, cx: &Context<'_, Self>) -> impl IntoElement {
        let measuring = self.model.read(cx).is_measuring();
        h_flex()
            .items_start()
            .px_4()
            .gap_4()
            .child(div().flex_1().min_w_0().child(note(INTRO, cx)))
            .child(
                // The arrows turn while the daemon measures.
                Refresh::new("storage-refresh", measuring)
                    .map(|button| {
                        button.dense().ghost().label(if measuring {
                            msg("settings-storage-measuring")
                        } else {
                            msg("settings-storage-refresh")
                        })
                    })
                    .on_click(
                        cx.listener(|this, _, _, cx| this.model.update(cx, StorageModel::load)),
                    ),
            )
    }

    /// What the last move to the trash did and why the daemon kept what it
    /// kept, with a way to stop saying it.
    fn notices(&self, cx: &Context<'_, Self>) -> Option<AnyElement> {
        let alerts = self.alerts(cx);
        if alerts.is_empty() {
            return None;
        }
        let dismiss = Button::new("storage-dismiss")
            .dense()
            .ghost()
            .label(msg("settings-storage-dismiss"))
            .on_click(cx.listener(|this, _, _, cx| {
                this.model.update(cx, StorageModel::dismiss_notice);
            }));
        // A button in a stretched box centres itself, so it sits in a row.
        Some(
            v_flex()
                .gap_2()
                .children(alerts)
                .child(h_flex().child(dismiss))
                .into_any_element(),
        )
    }

    /// The alerts for the last refusal, the move and the files that stayed.
    fn alerts(&self, cx: &Context<'_, Self>) -> Vec<AnyElement> {
        let model = self.model.read(cx);
        let theme = cx.theme();
        let mut alerts = Vec::new();
        if let Some(refusal) = model.refusal() {
            alerts.push(alert(
                IconName::CircleAlert,
                theme.danger,
                refusal.to_owned(),
                cx,
            ));
        }
        let Some(notice) = model.notice() else {
            return alerts;
        };
        if let Some(moved) = &notice.moved {
            alerts.push(alert(
                IconName::CircleCheck,
                theme.success,
                moved.clone(),
                cx,
            ));
        }
        if !notice.refused.is_empty() {
            let home = self.home.as_deref();
            let lines = notice.refused.iter().map(|refusal| {
                div()
                    .child(code(shown_path(&refusal.path, home), cx))
                    .child(note(refusal.reason.clone(), cx))
            });
            let body = v_flex()
                .gap_1()
                .child(tr_with(
                    "settings-storage-stayed",
                    &[("what", count(notice.refused.len()).clone().into())],
                ))
                .children(lines);
            alerts.push(alert_of(IconName::TriangleAlert, theme.warning, body, cx));
        }
        alerts
    }

    /// "Clean up deleted Tasks", with what it would take.
    fn cleanup(&self, report: &StorageReport, locked: bool, cx: &Context<'_, Self>) -> AnyElement {
        let items: Vec<StorageItem> = report.deleted_task_cleanup().into_iter().cloned().collect();
        let batch = Batch::of(&items.iter().collect::<Vec<_>>());
        let summary: SharedString = if batch.is_empty() {
            msg("settings-storage-nothing-to-clean").into()
        } else {
            batch.summary().into()
        };
        let model = self.model.clone();
        let button = Button::new("storage-cleanup")
            .dense()
            .outline()
            .label(msg("settings-storage-clean-up"))
            .disabled(locked || batch.is_empty())
            .on_click(move |_, window, cx| {
                ask(cleanup_question(items.clone()), model.clone(), window, cx);
            });
        let rows = vec![row(
            msg("settings-storage-deleted-files"),
            Some(summary),
            button.into_any_element(),
            None,
            cx,
        )];
        section(
            msg("settings-storage-cleanup-title").get(),
            Some(CLEANUP_LINE.get()),
            group(rows, cx),
            cx,
        )
        .into_any_element()
    }

    /// The orphans with their buttons, and a way to remove them all.
    fn orphans(
        &self,
        report: &StorageReport,
        locked: bool,
        cx: &Context<'_, Self>,
    ) -> Option<AnyElement> {
        if report.orphans.is_empty() {
            return None;
        }
        let removable: Vec<StorageItem> = report.removable_orphans().into_iter().cloned().collect();
        let model = self.model.clone();
        let remove_all = Button::new("storage-orphans")
            .dense()
            .outline()
            .label(msg("settings-storage-remove-all"))
            .disabled(locked || removable.is_empty())
            .on_click(move |_, window, cx| {
                let question = TrashQuestion {
                    title: msg("settings-storage-remove-orphans-title").into(),
                    detail: Some(ORPHANS_LINE.into()),
                    items: removable.clone(),
                };
                ask(question, model.clone(), window, cx);
            });
        let rows = report
            .orphans
            .iter()
            .enumerate()
            .map(|(index, item)| {
                item_row(item, &self.item_row(format!("orphan-{index}"), locked), cx)
            })
            .collect();
        let body = v_flex()
            .gap_2()
            .child(group(rows, cx))
            .child(h_flex().child(remove_all));
        Some(
            section(
                msg("settings-storage-orphans-title").get(),
                Some(ORPHANS_LINE.get()),
                body,
                cx,
            )
            .into_any_element(),
        )
    }

    /// The speech model, when dictation downloaded one.
    fn speech_model(
        &self,
        report: &StorageReport,
        locked: bool,
        cx: &Context<'_, Self>,
    ) -> Option<AnyElement> {
        let item = report.speech_model.as_ref()?;
        let rows = vec![item_row(
            item,
            &self.item_row("speech-model".to_owned(), locked),
            cx,
        )];
        Some(
            section(
                msg("settings-storage-speech-title").get(),
                Some(SPEECH_MODEL_NOTE.get()),
                group(rows, cx),
                cx,
            )
            .into_any_element(),
        )
    }

    /// The settings of a row of `key` in the lists of items.
    fn item_row(&self, key: String, locked: bool) -> ItemRow<'_> {
        ItemRow {
            key,
            model: &self.model,
            home: self.home.as_deref(),
            locked,
            indent: 0.,
            labelled: false,
        }
    }
}

impl Render for StoragePane {
    fn render(&mut self, _: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
        let model = self.model.read(cx);
        let Some(report) = model.report().cloned() else {
            return sections().child(note(INTRO, cx).px_4()).child(waiting(
                &self.model,
                &WAITING,
                cx,
            ));
        };
        let locked = model.is_trashing() || *model.app().read(cx).connection() != Connection::Ready;
        // A Refresh that failed leaves the last report up, so say so.
        let failed = model.load_failed().map(|failed| {
            alert(
                IconName::CircleAlert,
                cx.theme().danger,
                tr_with(
                    "settings-parts-failed-with-reason",
                    &[("what", WAITING.failed.into()), ("reason", failed.into())],
                ),
                cx,
            )
        });
        sections()
            .text_color(cx.theme().foreground)
            .child(self.header(cx))
            .children(failed)
            .children(self.notices(cx))
            .child(totals::totals(&report.totals, cx))
            .child(tasks::tasks(&self.model, self.home.as_deref(), locked, cx))
            .child(self.cleanup(&report, locked, cx))
            .children(self.orphans(&report, locked, cx))
            .children(self.speech_model(&report, locked, cx))
    }
}

/// What "Clean up deleted Tasks" asks about `items`.
fn cleanup_question(items: Vec<StorageItem>) -> TrashQuestion {
    TrashQuestion {
        title: msg("settings-storage-cleanup-question").into(),
        detail: Some(CLEANUP_LINE.into()),
        items,
    }
}

/// Opens the question "Clean up deleted Tasks" asks, as the snapshots do.
#[cfg(any(test, feature = "ui-snapshots"))]
pub(crate) fn ask_cleanup(model: Entity<StorageModel>, window: &mut Window, cx: &mut gpui::App) {
    let items = model
        .read(cx)
        .report()
        .map(|report| report.deleted_task_cleanup().into_iter().cloned().collect())
        .unwrap_or_default();
    ask(cleanup_question(items), model, window, cx);
}

/// Opens the question before deleting the picked Tasks, as the snapshots
/// do.
#[cfg(any(test, feature = "ui-snapshots"))]
pub(crate) fn ask_delete_selected(
    model: Entity<StorageModel>,
    window: &mut Window,
    cx: &mut gpui::App,
) {
    let bulk = crate::model::storage::bulk::BulkDeletion::of(&model.read(cx).selected());
    confirm::confirm_delete_tasks(bulk, model, window, cx);
}
