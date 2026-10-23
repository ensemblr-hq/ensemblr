//! Whether the desktop asks apps to hold still, from the settings it
//! publishes. Pure: `state::motion` reads them over the settings portal.

/// What the desktop publishes about animation. A setting the desktop
/// doesn't have stays `None`.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub(crate) struct MotionSettings {
    /// `org.freedesktop.appearance` `reduced-motion`: 1 asks for less,
    /// 0 and 2 mean no preference.
    pub(crate) portal: Option<u32>,
    /// GNOME's `org.gnome.desktop.interface` `enable-animations`.
    pub(crate) gnome_animations: Option<bool>,
    /// KDE's `AnimationDurationFactor`: 0 switches animations off.
    pub(crate) kde_duration_factor: Option<f64>,
}

impl MotionSettings {
    /// Whether any setting the desktop publishes asks for less motion.
    pub(crate) fn reduced(&self) -> bool {
        self.portal == Some(1)
            || self.gnome_animations == Some(false)
            || self.kde_duration_factor.is_some_and(|factor| factor <= 0.)
    }
}

#[cfg(test)]
mod tests {
    use super::MotionSettings;

    #[test]
    fn a_desktop_that_publishes_nothing_keeps_motion() {
        assert!(!MotionSettings::default().reduced());
    }

    #[test]
    fn the_portals_reduced_motion_key_reduces() {
        let settings = MotionSettings {
            portal: Some(1),
            ..MotionSettings::default()
        };
        assert!(settings.reduced());
        let none = MotionSettings {
            portal: Some(0),
            ..MotionSettings::default()
        };
        assert!(!none.reduced());
    }

    #[test]
    fn gnome_with_animations_off_reduces() {
        let off = MotionSettings {
            gnome_animations: Some(false),
            ..MotionSettings::default()
        };
        let on = MotionSettings {
            gnome_animations: Some(true),
            ..MotionSettings::default()
        };
        assert!(off.reduced());
        assert!(!on.reduced());
    }

    #[test]
    fn kde_with_a_zero_duration_factor_reduces() {
        let at = |factor| MotionSettings {
            kde_duration_factor: Some(factor),
            ..MotionSettings::default()
        };
        assert!(at(0.).reduced());
        assert!(!at(1.).reduced());
        assert!(!at(0.5).reduced());
    }

    #[test]
    fn one_setting_asking_is_enough() {
        let settings = MotionSettings {
            portal: Some(0),
            gnome_animations: Some(true),
            kde_duration_factor: Some(0.),
        };
        assert!(settings.reduced());
    }
}
