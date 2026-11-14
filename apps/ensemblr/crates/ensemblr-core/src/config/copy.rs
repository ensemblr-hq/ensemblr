//! Which settings "Copy settings to…" carries to another Environment
//! (ADR 0193). Pure, no I/O.

use super::spec::{Kind, SettingId};

/// The settings that belong to the Machine they were set on, or to the app
/// that runs on it, by their dotted keys' starts: the app's look and
/// dictation follow the app's own Environment, its notifications and updates
/// follow the Machine, the compute queue is sized to the hardware, the
/// wizard's mark is that Machine's, and the built-in Concierge is replaced by
/// the Concierge Bridge (ADR 0112).
const MACHINE_BOUND: &[&str] = &[
    "app.appearance.",
    "app.dictation.",
    "app.onboarding.",
    "app.computeQueue.",
    "app.concierge.",
    "app.general.desktopNotifications",
    "app.general.notificationSound",
    "app.general.caffeinateWhileRunning",
    "app.general.automaticUpdates",
];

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
    use super::copyable;
    use crate::config::spec::SettingId;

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
            SettingId::DesktopNotifications,
            SettingId::AutomaticUpdates,
            SettingId::QueueConcurrency,
            SettingId::OnboardingCompletedAt,
            SettingId::ConciergeModel,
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
        ] {
            assert!(!copyable(id), "{id:?}");
        }
    }

    #[test]
    fn every_setting_is_either_copied_or_left_out_by_name() {
        let copied = SettingId::ALL.iter().filter(|id| copyable(**id)).count();

        assert!(copied > 0 && copied < SettingId::ALL.len());
    }
}
