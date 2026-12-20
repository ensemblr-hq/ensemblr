//! Applying Kaneo account results to the integrations feed model.
use super::app::AppState;
use ensemblr_client::integrations::{IntegrationsInfo, KaneoAccountInfo};
use gpui::Context;

impl AppState {
    /// Replaces integrations with `info` and notifies `cx`; returns nothing.
    pub(crate) fn kaneo_info(&mut self, info: IntegrationsInfo, cx: &mut Context<'_, Self>) {
        self.issues.set_info(info);
        cx.notify();
    }

    /// Adds or replaces `account` in the current feed and notifies `cx`.
    pub(crate) fn kaneo_connected(
        &mut self,
        account: KaneoAccountInfo,
        cx: &mut Context<'_, Self>,
    ) {
        if let Some(info) = self.issues.info.as_ref() {
            let mut next = info.clone();
            let id = account.id;
            next.kaneo = next
                .kaneo
                .into_iter()
                .filter(|a| a.id != id)
                .chain(std::iter::once(account))
                .collect();
            self.issues.set_info(next);
        }
        cx.notify();
    }
}
