//! What the shown Workspace's Checks feed carries, from what is on screen
//! (ADR 0241): the band always, review threads while a diff, a Workspace
//! file or the Changes or Checks tab shows, the deployment preview only on the Checks tab.

use ensemblr_client::ChecksWant;

use super::PanelTab;

/// What the Checks feed carries, from what is on screen.
///
/// Checks shows everything; Changes and a surface with threads show threads
/// without the deployment; Agents and All files alone show only the status
/// band.
///
/// # Arguments
///
/// * `tab` - the right panel's open tab.
/// * `threads_in_front` - whether a diff or a Workspace file is in front of
///   the chat.
///
/// # Returns
///
/// What the feed should carry.
pub(crate) const fn checks_want(tab: PanelTab, threads_in_front: bool) -> ChecksWant {
    match tab {
        PanelTab::Checks => ChecksWant {
            threads: true,
            deployment: true,
        },
        PanelTab::Changes => ChecksWant {
            threads: true,
            deployment: false,
        },
        PanelTab::Agents | PanelTab::AllFiles => ChecksWant {
            threads: threads_in_front,
            deployment: false,
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn checks_tab_wants_threads_and_deployment() {
        let want = checks_want(PanelTab::Checks, false);
        assert!(want.threads && want.deployment);
    }

    #[test]
    fn the_panel_opens_on_agents_which_wants_only_the_band() {
        assert_eq!(PanelTab::default(), PanelTab::Agents);
        assert_eq!(
            checks_want(PanelTab::default(), false),
            ChecksWant::BAND_ONLY
        );
    }

    #[test]
    fn a_surface_with_threads_wants_them_on_any_tab() {
        for tab in PanelTab::ALL {
            assert!(checks_want(tab, true).threads, "{tab:?}");
        }
    }
}
