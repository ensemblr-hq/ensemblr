//! What the shown Workspace's Checks feed carries, from what is on screen
//! (ADR 0241): the band always, review threads while the diff or the Checks
//! tab shows, the deployment preview only on the Checks tab.

use ensemblr_client::ChecksWant;

use super::PanelTab;

/// What the Checks feed carries while `tab` is the right panel's open tab.
///
/// Checks shows everything; Changes shows the diff, so threads without the
/// deployment; Agents and All files show only the status band.
pub(crate) const fn checks_want(tab: PanelTab) -> ChecksWant {
    match tab {
        PanelTab::Checks => ChecksWant {
            threads: true,
            deployment: true,
        },
        PanelTab::Changes => ChecksWant {
            threads: true,
            deployment: false,
        },
        PanelTab::Agents | PanelTab::AllFiles => ChecksWant::BAND_ONLY,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn checks_tab_wants_threads_and_deployment() {
        let want = checks_want(PanelTab::Checks);
        assert!(want.threads && want.deployment);
    }

    #[test]
    fn changes_tab_wants_threads_without_deployment() {
        let want = checks_want(PanelTab::Changes);
        assert!(want.threads && !want.deployment);
    }

    #[test]
    fn other_tabs_want_only_the_band() {
        assert_eq!(checks_want(PanelTab::Agents), ChecksWant::BAND_ONLY);
        assert_eq!(checks_want(PanelTab::AllFiles), ChecksWant::BAND_ONLY);
    }
}
