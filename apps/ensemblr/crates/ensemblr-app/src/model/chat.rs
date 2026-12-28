//! The chat tabs' plain data (phase 8): no GPUI, no I/O. Each module is
//! one part's (the phase 8 contracts):
//!
//! - `timeline` (A): a tab's window of entries, its rows and the live
//!   tail, folded from the Session's feed and pages;
//! - `failure` (B): what each failure offers to do about it;
//! - `composer` (C): the composer's rules, such as which popup the text at
//!   the caret opens;
//! - `draft` (C): a tab's draft;
//! - `tabs` (C): a Workspace's tabs: their order, what fits the strip,
//!   going to one;
//! - `sub_agent`: whether a tab takes messages, which a sub-agent's
//!   doesn't until it is promoted;
//! - `summaries`: which saved Session summaries a chat offers to attach.
//!
//! The types here are what the parts share. [`ChatTabs`] is the app's own
//! state of every Workspace's tabs, kept in `AppState` (Concierge ADR 0043,
//! ADR 0105): which is open, the draft tabs and each tab's draft. A draft
//! is saved on every keystroke without a notify, so typing redraws nothing
//! but the composer.

pub(crate) mod activity;
pub(crate) mod branch;
pub(crate) mod closed;
pub(crate) mod composer;
pub(crate) mod continue_row;
pub(crate) mod draft;
pub(crate) mod echo;
pub(crate) mod failure;
pub(crate) mod previews;
pub(crate) mod sub_agent;
pub(crate) mod summaries;
pub(crate) mod tabs;
pub(crate) mod take;
pub(crate) mod timeline;

use ensemblr_base::SpeechModelId;
use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

use ensemblr_client::SessionDetail;
use ensemblr_core::config::spec::SettingId;
use ensemblr_core::followup::FollowUp;
use ensemblr_core::message::Message;
use ensemblr_core::{SessionId, WorkspaceId};
use gpui::SharedString;
use serde_json::Value;

use crate::model::workspaces::Store;

/// A chat tab: one Session's, or a draft tab that has no Session until its
/// first message is sent (phase 8 Q8).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub(crate) enum TabKey {
    /// A Session's tab.
    Session(SessionId),
    /// A draft tab, numbered once for the app's run.
    Draft(u32),
}

/// config.json's `app.general.sendShortcut`: which key sends; the other
/// breaks the line, as ⇧↵ always does.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) enum SendKey {
    /// ↵ sends.
    #[default]
    Enter,
    /// ⌘↵ (Ctrl+↵ on Linux) sends.
    ModEnter,
}

/// config.json's `app.general.toolCallCollapse`: how a tool call shows
/// until its row is toggled.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) enum ToolCalls {
    /// One line.
    #[default]
    Collapsed,
    /// Its arguments and output.
    Expanded,
}

/// What config.json says about chat tabs, with Ensemblr 0.2's defaults
/// (its `config.schema.json`) until phase 15's config model fills it in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Preferences {
    /// `app.general.sendShortcut`.
    pub(crate) send_with: SendKey,
    /// `app.general.followUpBehavior`: what Send does while a turn runs,
    /// for its tooltip (the daemon decides).
    pub(crate) follow_up: FollowUp,
    /// `app.general.toolCallCollapse`.
    pub(crate) tool_calls: ToolCalls,
    /// `app.general.desktopNotifications` and `notificationSound`.
    pub(crate) notifications: Notifications,
    /// `app.general.autoConvertLongText`.
    pub(crate) auto_convert_long_text: bool,
    /// `app.general.alwaysShowContextUsage`: else the gauge shows past 70%.
    pub(crate) always_show_context: bool,
    /// `app.dictation.enabled`: the composer shows the microphone.
    pub(crate) dictation: bool,
    /// `app.dictation.speechModel`: dictation asks the daemon again when it
    /// changes.
    pub(crate) speech_model: SpeechModelId,
}

impl Default for Preferences {
    fn default() -> Self {
        Self {
            send_with: SendKey::Enter,
            follow_up: FollowUp::Steer,
            tool_calls: ToolCalls::Collapsed,
            notifications: Notifications {
                desktop: true,
                sound: true,
            },
            auto_convert_long_text: true,
            always_show_context: true,
            dictation: true,
            speech_model: SpeechModelId::CohereTranscribe2Nano,
        }
    }
}

impl Preferences {
    /// What the settings say, `value` giving each one's resolved value; one
    /// that isn't a value it takes keeps the default.
    pub(crate) fn from_config<'a>(value: impl Fn(SettingId) -> Option<&'a Value>) -> Self {
        let defaults = Self::default();
        let text = |id| value(id).and_then(Value::as_str);
        let flag = |id, default| value(id).and_then(Value::as_bool).unwrap_or(default);
        Self {
            send_with: match text(SettingId::SendShortcut) {
                Some("mod+enter") => SendKey::ModEnter,
                _ => SendKey::Enter,
            },
            follow_up: text(SettingId::FollowUpBehavior)
                .and_then(FollowUp::from_word)
                .unwrap_or(defaults.follow_up),
            tool_calls: match text(SettingId::ToolCallCollapse) {
                Some("expanded") => ToolCalls::Expanded,
                _ => ToolCalls::Collapsed,
            },
            notifications: Notifications {
                desktop: flag(SettingId::DesktopNotifications, true),
                sound: flag(SettingId::NotificationSound, true),
            },
            auto_convert_long_text: flag(
                SettingId::AutoConvertLongText,
                defaults.auto_convert_long_text,
            ),
            always_show_context: flag(
                SettingId::AlwaysShowContextUsage,
                defaults.always_show_context,
            ),
            dictation: flag(SettingId::DictationEnabled, defaults.dictation),
            speech_model: text(SettingId::DictationSpeechModel)
                .and_then(SpeechModelId::from_word)
                .unwrap_or(defaults.speech_model),
        }
    }
}

/// Whether a Session's turn ending, failing or needing the user raises a
/// desktop notification, and whether it makes a sound.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Notifications {
    /// `app.general.desktopNotifications`.
    pub(crate) desktop: bool,
    /// `app.general.notificationSound`.
    pub(crate) sound: bool,
}

/// The tokens and tray items of one composer the user took out while they
/// were being stored, by id. Their stores, which outlive the composer, share it.
pub(crate) type Unwanted = Rc<RefCell<HashSet<SharedString>>>;

/// An attachment on its way to the daemon.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Storing {
    /// The tab whose composer asked.
    pub(crate) tab: TabKey,
    /// How often the tab had been discarded then ([`ChatTabs::discards`]).
    pub(crate) asked: u32,
    /// The token's or tray item's id in that composer.
    pub(crate) id: SharedString,
    /// What that composer no longer wants.
    pub(crate) unwanted: Unwanted,
}

/// Every Workspace's chat tabs, as the app keeps them.
#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct ChatTabs {
    /// What config.json says about them.
    pub(crate) preferences: Preferences,
    /// Each Workspace's: which is open, and its draft tabs.
    pub(crate) workspaces: HashMap<WorkspaceId, tabs::WorkspaceTabs>,
    /// Each tab's draft.
    pub(crate) drafts: HashMap<TabKey, draft::Draft>,
    /// Messages refused after their tab changed hands, with why, for that
    /// tab's composer to take back once it is open.
    pub(crate) given_back: HashMap<TabKey, (Message, String)>,
    /// What composers since gone couldn't store, with why, for the tab's
    /// composer to take back. Apart from `given_back`, whose taking back also
    /// ends the composer's send.
    pub(crate) unstored: HashMap<TabKey, (Message, String)>,
    /// Each draft tab that became its Session's, so what was on its way for
    /// it follows.
    pub(crate) became: HashMap<TabKey, TabKey>,
    /// How often what each tab held unsent was discarded, so a store asked
    /// before then leaves nothing behind.
    pub(crate) discards: HashMap<TabKey, u32>,
    /// Every attachment the daemon hasn't answered for yet, whichever composer
    /// asked: closing a tab asks first while it has one.
    pub(crate) storing: Vec<Storing>,
    /// Each tab's prompts sent and not yet recorded ([`echo`]).
    pub(crate) echoes: HashMap<TabKey, Vec<echo::Echo>>,
    /// The last echo's id.
    pub(crate) next_echo: u64,
    /// The queued messages taken back to edit, their answers still out.
    pub(crate) takes: Vec<take::Take>,
}

/// What the chat tab commands' availability depends on (`command::chat`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) struct ChatCtx {
    /// The selected Workspace's open tab.
    pub(crate) active: Option<TabKey>,
    /// Its Session runs a turn or waits for the user: Stop stops it.
    pub(crate) running: bool,
    /// A tab of it was closed: Reopen Closed Tab brings one back.
    pub(crate) closed: bool,
    /// The open tab is a sub-agent's: it has no composer to send from
    /// (`sub_agent`).
    pub(crate) sub_agent: bool,
}

impl ChatCtx {
    /// The context of `workspace`'s tabs in `tabs`, its Sessions' state
    /// from `store`.
    pub(crate) fn of(store: &Store, tabs: &ChatTabs, workspace: Option<WorkspaceId>) -> Self {
        let active = workspace
            .and_then(|workspace| tabs.workspaces.get(&workspace))
            .and_then(|tabs| tabs.active);
        let running = match active {
            Some(TabKey::Session(session)) => store
                .sessions
                .get(&session)
                .is_some_and(|session| session.state.in_turn()),
            _ => false,
        };
        let closed =
            workspace.is_some_and(|workspace| !closed::closed(store, tabs, workspace).is_empty());
        let sub_agent = active.is_some_and(|tab| !sub_agent::shows_composer(tab, store));
        Self {
            active,
            running,
            closed,
            sub_agent,
        }
    }
}

/// What the composer's place under a tab's timeline shows: the composer,
/// or a card that replaces it while the agent waits for the user (DL
/// §4.1; phase 8 Q9). The draft stays in [`ChatTabs::drafts`] meanwhile.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Slot {
    /// The composer.
    Composer,
    /// The oldest permission request, `index` of `of` waiting, one at a
    /// time.
    Approval {
        /// Which, from 0.
        index: usize,
        /// How many wait.
        of: usize,
    },
    /// The Questions waiting.
    Question,
}

/// What the slot shows for a Session waiting on `detail`: a permission
/// request first, as it holds a tool, then Questions, else the composer.
pub(crate) const fn slot(detail: &SessionDetail) -> Slot {
    if !detail.approvals.is_empty() {
        Slot::Approval {
            index: 0,
            of: detail.approvals.len(),
        }
    } else if !detail.questions.is_empty() {
        Slot::Question
    } else {
        Slot::Composer
    }
}

#[cfg(test)]
mod tests {
    use ensemblr_client::{PendingApproval, PendingQuestion, SessionDetail};
    use ensemblr_core::permission::AskReason;

    use super::{Preferences, SendKey, Slot, ToolCalls, slot};

    #[test]
    fn a_waiting_approval_comes_before_questions_and_both_before_the_composer() {
        let approval = || PendingApproval {
            request: "perm-1".to_owned(),
            tool: "Bash".to_owned(),
            input: serde_json::json!({"command": "git push"}),
            reason: AskReason::ApprovalRequired,
            parent_call: None,
        };
        let question = PendingQuestion {
            request: "perm-2".to_owned(),
            questions: Vec::new(),
            parent_call: None,
        };
        let mut detail = SessionDetail::default();
        assert_eq!(slot(&detail), Slot::Composer);
        detail.questions.push(question);
        assert_eq!(slot(&detail), Slot::Question);
        detail.approvals.extend([approval(), approval()]);
        assert_eq!(slot(&detail), Slot::Approval { index: 0, of: 2 });
    }

    #[test]
    fn the_settings_fill_the_preferences_and_a_bad_value_keeps_its_default() {
        use ensemblr_core::config::spec::SettingId;
        use ensemblr_core::followup::FollowUp;
        use serde_json::{Value, json};

        let values: Vec<(SettingId, Value)> = vec![
            (SettingId::SendShortcut, json!("mod+enter")),
            (SettingId::FollowUpBehavior, json!("queue")),
            (SettingId::ToolCallCollapse, json!("expanded")),
            (SettingId::DesktopNotifications, json!(false)),
            (SettingId::AlwaysShowContextUsage, json!("yes")),
        ];
        let preferences = Preferences::from_config(|id| {
            values
                .iter()
                .find(|(set, _)| *set == id)
                .map(|(_, value)| value)
        });

        assert_eq!(preferences.send_with, SendKey::ModEnter);
        assert_eq!(preferences.follow_up, FollowUp::Queue);
        assert_eq!(preferences.tool_calls, ToolCalls::Expanded);
        assert!(!preferences.notifications.desktop);
        assert!(preferences.notifications.sound);
        assert!(
            preferences.always_show_context,
            "not a boolean: the default"
        );
        assert_eq!(Preferences::from_config(|_| None), Preferences::default());
    }
}
