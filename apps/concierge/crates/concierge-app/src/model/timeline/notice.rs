//! What a notice in the Task's history says, kept as the fact it records so
//! that its words are chosen when it is drawn, in the language on screen
//! then, not the one the entry arrived in (ADR 0212).

use std::borrow::Cow;
use std::path::{Path, PathBuf};

use concierge_client::EntryKind;
use concierge_core::{AccessLevel, ApprovalMode, Grant, Harness, ThinkingLevel};
use ensemblr_ui::labels;

use crate::model::grants::grants_changed_notice;
use crate::model::harness::default_name;
use crate::model::names;
use crate::words::{tr, tr_with};

/// The sentence of a notice, or the fact it states.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum NoticeText {
    /// A sentence the daemon or the app already worded: a failure, an MCP
    /// server that didn't start. It stays as it was written.
    Said(String),
    /// The turn was interrupted.
    Stopped,
    /// A change to the Task itself.
    Changed(Change),
}

impl NoticeText {
    /// The notice's sentence in the language on screen now.
    pub(crate) fn text(&self) -> Cow<'_, str> {
        match self {
            Self::Said(text) => Cow::Borrowed(text),
            Self::Stopped => Cow::Borrowed(tr("timeline-notice-stopped")),
            Self::Changed(change) => Cow::Owned(change.text()),
        }
    }
}

/// A change to the Task that its history says in a sentence.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Change {
    /// Its Approval mode.
    ApprovalMode(ApprovalMode),
    /// Its model, or `None` for the Harness's own pick.
    Model {
        /// The model picked.
        model: Option<String>,
        /// The Task's Harness, which names its own pick.
        harness: Harness,
    },
    /// Its thinking level, or `None` for the Harness's own pick.
    ThinkingLevel {
        /// The level picked.
        level: Option<ThinkingLevel>,
        /// The Task's Harness, which names its own pick.
        harness: Harness,
    },
    /// Its Access level.
    Access(AccessLevel),
    /// Grants switched on or off, the Access level staying as it was.
    Grants {
        /// The Grants switched on.
        on: Vec<Grant>,
        /// The Grants switched off.
        off: Vec<Grant>,
    },
    /// A Folder attached.
    FolderAttached {
        /// The Folder.
        path: PathBuf,
        /// Whether Claude only reads it.
        read_only: bool,
    },
    /// A Folder made read only or read and write.
    FolderMode {
        /// The Folder.
        path: PathBuf,
        /// Whether Claude only reads it from now on.
        read_only: bool,
    },
    /// A Folder detached.
    FolderDetached(PathBuf),
    /// The Task archived.
    Archived,
    /// The Task brought back from the archive.
    Unarchived,
}

impl Change {
    /// The change an entry records, for a Task run by `harness`; `None` for
    /// an entry that isn't one.
    pub(crate) fn of(kind: EntryKind, harness: Harness) -> Option<Self> {
        Some(match kind {
            EntryKind::ApprovalModeChanged { approval_mode } => Self::ApprovalMode(approval_mode),
            EntryKind::ModelChanged { model } => Self::Model { model, harness },
            EntryKind::ThinkingLevelChanged { level } => Self::ThinkingLevel { level, harness },
            EntryKind::AccessChanged { access, .. } => Self::Access(access),
            EntryKind::GrantsChanged {
                switched_on,
                switched_off,
            } => Self::Grants {
                on: switched_on,
                off: switched_off,
            },
            EntryKind::FolderAttached { path, read_only } => {
                Self::FolderAttached { path, read_only }
            }
            EntryKind::FolderModeChanged { path, read_only } => {
                Self::FolderMode { path, read_only }
            }
            EntryKind::FolderDetached { path } => Self::FolderDetached(path),
            EntryKind::Archived => Self::Archived,
            EntryKind::Unarchived => Self::Unarchived,
            EntryKind::Created
            | EntryKind::Renamed { .. }
            | EntryKind::Message { .. }
            | EntryKind::ToolCall { .. }
            | EntryKind::ToolResult { .. }
            | EntryKind::Output { .. }
            | EntryKind::CommandOutput { .. }
            | EntryKind::Notice { .. }
            | EntryKind::AgentStarted { .. }
            | EntryKind::PermissionAsked { .. }
            | EntryKind::Questions { .. } => return None,
        })
    }

    /// The sentence for this change in the language on screen now.
    pub(crate) fn text(&self) -> String {
        match self {
            Self::ApprovalMode(mode) => tr_with(
                "timeline-notice-approval-mode",
                &[("mode", names::approval_mode(*mode).into())],
            ),
            Self::Model { model, harness } => tr_with(
                "timeline-notice-model",
                &[(
                    "model",
                    model
                        .clone()
                        .unwrap_or_else(|| default_name(*harness))
                        .into(),
                )],
            ),
            Self::ThinkingLevel { level, harness } => tr_with(
                "timeline-notice-thinking-level",
                &[(
                    "level",
                    level
                        .map_or_else(
                            || default_name(*harness),
                            |level| labels::thinking_level(level).to_owned(),
                        )
                        .into(),
                )],
            ),
            Self::Access(access) => tr_with(
                "timeline-notice-access-level",
                &[("access", labels::access_level(*access).into())],
            ),
            Self::Grants { on, off } => grants_changed_notice(on, off),
            Self::FolderAttached {
                path,
                read_only: true,
            } => tr_with(
                "timeline-notice-folder-attached-read-only",
                &[("path", shown(path).into())],
            ),
            Self::FolderAttached {
                path,
                read_only: false,
            } => tr_with(
                "timeline-notice-folder-attached",
                &[("path", shown(path).into())],
            ),
            Self::FolderMode {
                path,
                read_only: true,
            } => tr_with(
                "timeline-notice-folder-made-read-only",
                &[("path", shown(path).into())],
            ),
            Self::FolderMode {
                path,
                read_only: false,
            } => tr_with(
                "timeline-notice-folder-made-read-write",
                &[("path", shown(path).into())],
            ),
            Self::FolderDetached(path) => tr_with(
                "timeline-notice-folder-detached",
                &[("path", shown(path).into())],
            ),
            Self::Archived => tr("timeline-notice-archived").to_owned(),
            Self::Unarchived => tr("timeline-notice-unarchived").to_owned(),
        }
    }
}

/// A Folder's path as the message variable shows it.
fn shown(path: &Path) -> String {
    path.display().to_string()
}

#[cfg(test)]
mod tests {
    use concierge_core::{AccessLevel, ApprovalMode, Harness};
    use ensemblr_lang::Language;

    use super::{Change, NoticeText};

    #[test]
    fn a_notice_is_worded_again_in_the_language_on_screen() {
        let _serial = ensemblr_lang::serial();
        let stopped = NoticeText::Stopped;
        let model = NoticeText::Changed(Change::Model {
            model: Some("Opus".to_owned()),
            harness: Harness::default(),
        });
        let access = NoticeText::Changed(Change::Access(AccessLevel::FullAccess));
        let mode = NoticeText::Changed(Change::ApprovalMode(ApprovalMode::Auto));

        assert_eq!(stopped.text(), "Stopped.");
        assert!(model.text().contains("Opus"));
        let english = (model.text().into_owned(), access.text().into_owned());

        ensemblr_lang::set(Language::German);
        assert_eq!(stopped.text(), "Angehalten.");
        assert_ne!(model.text(), english.0);
        assert_ne!(access.text(), english.1);
        assert!(mode.text().contains("Freigabemodus"));
    }

    #[test]
    fn a_sentence_the_daemon_worded_stays_as_it_was_written() {
        let _serial = ensemblr_lang::serial();
        let said = NoticeText::Said("The turn failed: claude exited".to_owned());
        ensemblr_lang::set(Language::German);
        assert_eq!(said.text(), "The turn failed: claude exited");
    }
}
