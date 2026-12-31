//! Which settings "Copy settings to…" carries to another Environment
//! (ADR 0193). Pure, no I/O.

use super::spec::{Kind, SettingId};

/// The settings that belong to the Machine they were set on, or to the app
/// that runs on it, by their dotted keys' starts: the app's look and
/// dictation follow the app's own Environment, its notifications and updates
/// follow the Machine, the compute queue is sized to the hardware, the
/// wizard's mark is that Machine's, the built-in Concierge is replaced by
/// the Concierge Bridge (ADR 0112), and a Fleet shares its Shared memory
/// switch by itself (ADR 0318). Muse's Contributor mode is consent given
/// for one Machine.
const MACHINE_BOUND: &[&str] = &[
    "app.appearance.",
    "app.dictation.",
    "app.onboarding.",
    "app.computeQueue.",
    "app.concierge.",
    "app.providers.museContributorMode",
    "app.general.desktopNotifications",
    "app.general.notificationSound",
    "app.general.caffeinateWhileRunning",
    "app.general.automaticUpdates",
];

/// The settings only the app reads, from the Environment it runs on, by
/// their dotted keys' starts: its look, dictation, the wizard's mark, the
/// composer and timeline, its notifications and updates. Another
/// Environment's value of one changes nothing in this app's window.
const APP_ONLY: &[&str] = &[
    "app.appearance.",
    "app.dictation.",
    "app.onboarding.",
    "app.general.sendShortcut",
    "app.general.language",
    "app.general.autoConvertLongText",
    "app.general.alwaysShowContextUsage",
    "app.general.toolCallCollapse",
    "app.general.desktopNotifications",
    "app.general.notificationSound",
    "app.general.automaticUpdates",
];

/// The settings under [`APP_ONLY`]'s starts that the daemon reads too:
/// whether it fetches an answer's pictures from the web, and how much
/// scrollback its terminals keep.
const READ_BY_THE_DAEMON: &[&str] = &[
    "app.appearance.loadImagesFromWeb",
    "app.appearance.terminalScrollbackMb",
];

/// Whether only the app on the Machine `id` is set on reads it, so Settings
/// greys it while it edits another Environment.
#[must_use]
pub fn app_only(id: SettingId) -> bool {
    let key = id.key();
    APP_ONLY.iter().any(|start| key.starts_with(start)) && !READ_BY_THE_DAEMON.contains(&key)
}

/// Whether "Copy settings to…" carries `id`: what the user set in
/// `config.json`, minus what belongs to one Machine. It leaves out the
/// machine-bound `app.*` settings and every setting whose [`Kind`] is a path
/// or a program (the Harnesses' executables). The root isn't a setting, so it
/// stays where it is.
#[must_use]
pub fn copyable(id: SettingId) -> bool {
    let bound = MACHINE_BOUND
        .iter()
        .any(|start| id.key().starts_with(start));
    let program = id
        .spec()
        .is_some_and(|spec| matches!(spec.kind, Kind::Executable));
    !bound && !program
}

#[cfg(test)]
mod tests {
    use super::{app_only, copyable};
    use crate::config::spec::SettingId;

    #[test]
    fn what_shapes_the_apps_window_is_read_by_the_app_alone() {
        for id in [
            SettingId::Theme,
            SettingId::TerminalFont,
            SettingId::DictationEnabled,
            SettingId::DictationSpeechModel,
            SettingId::SendShortcut,
            SettingId::Language,
            SettingId::ToolCallCollapse,
            SettingId::DesktopNotifications,
            SettingId::AutomaticUpdates,
        ] {
            assert!(app_only(id), "{id:?}");
        }
    }

    #[test]
    fn what_the_daemon_reads_is_another_environments_own() {
        for id in [
            SettingId::DefaultModel,
            SettingId::FollowUpBehavior,
            SettingId::PermissionMode,
            SettingId::QueueConcurrency,
            SettingId::CaffeinateWhileRunning,
            SettingId::ClaudeExecutablePath,
            SettingId::BranchPrefixSource,
            SettingId::LoadImagesFromWeb,
            SettingId::TerminalScrollbackMb,
        ] {
            assert!(!app_only(id), "{id:?}");
        }
    }

    #[test]
    fn what_the_user_chose_for_how_agents_work_is_copied() {
        for id in [
            SettingId::DefaultModel,
            SettingId::FollowUpBehavior,
            SettingId::BranchPrefixSource,
            SettingId::StarredModels,
            SettingId::Environment,
            SettingId::PermissionMode,
            SettingId::Language,
        ] {
            assert!(copyable(id), "{id:?}");
        }
    }

    #[test]
    fn what_belongs_to_one_machine_is_left_out() {
        for id in [
            SettingId::Theme,
            SettingId::TerminalFont,
            SettingId::DictationEnabled,
            SettingId::DictationSpeechModel,
            SettingId::DesktopNotifications,
            SettingId::AutomaticUpdates,
            SettingId::QueueConcurrency,
            SettingId::OnboardingCompletedAt,
            SettingId::ConciergeModel,
            SettingId::MuseContributorMode,
        ] {
            assert!(!copyable(id), "{id:?}");
        }
    }

    #[test]
    fn a_program_is_left_out_wherever_its_key_lives() {
        for id in [
            SettingId::ClaudeExecutablePath,
            SettingId::CodexExecutablePath,
            SettingId::PiExecutablePath,
            SettingId::MuseExecutablePath,
        ] {
            assert!(!copyable(id), "{id:?}");
        }
    }
}
