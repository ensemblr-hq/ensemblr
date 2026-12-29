//! The open on its way: what the last action asked the detail pane to show,
//! and what was true when it asked (ADR 0314). Its answer counts only while
//! this value is held.

use ensemblr_core::EnvironmentId;

use super::forge_open::ForgeRef;
use crate::model::View;
use crate::model::environment::WsKey;

/// The view on screen and the Workspace selected: where a link was clicked.
pub(crate) type Place = (View, Option<WsKey>);

/// The open the last action asked for, while it is on its way. A later action
/// that takes the pane replaces or ends it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Opening {
    /// Which open it is.
    pub(crate) request: u64,
    /// The forge issue asked for; `None` for a tracker's.
    pub(crate) forge: Option<ForgeAsk>,
}

/// A forge issue as the action that asked for it knew it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ForgeAsk {
    /// What was asked for.
    pub(crate) issue: ForgeRef,
    /// The Environment whose row it was and who read it there, when it was
    /// listed. It is asked of that Environment alone, and read as that user.
    pub(crate) listed: Option<(EnvironmentId, Option<String>)>,
    /// Where a chip or the title band was clicked. `None` for a row, which
    /// the list highlights while it is read.
    pub(crate) link: Option<Place>,
}

#[cfg(any(test, feature = "ui-snapshots"))]
impl super::IssuesModel {
    /// A model whose chip for `page` was just clicked, its issue still to be
    /// read.
    pub(crate) fn clicked(page: &str) -> Self {
        let issue = ForgeRef {
            url: page.to_owned(),
            id: None,
        };
        let forge = ForgeAsk {
            issue,
            listed: None,
            link: Some((View::Workspace, None)),
        };
        Self {
            pending: Some(Opening {
                request: 1,
                forge: Some(forge),
            }),
            ..Self::default()
        }
    }
}

impl Opening {
    /// Returns where the link that asked was clicked, `None` for a row.
    pub(crate) fn link(&self) -> Option<Place> {
        self.forge.as_ref().and_then(|forge| forge.link)
    }

    /// Returns the page a clicked link is reading.
    pub(crate) fn linked_page(&self) -> Option<&str> {
        let forge = self.forge.as_ref().filter(|forge| forge.link.is_some())?;
        Some(&forge.issue.url)
    }
}
