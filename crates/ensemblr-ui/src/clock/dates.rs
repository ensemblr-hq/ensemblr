//! A day as the system writes it. The region the user set there decides the
//! order of day and month, not the language on screen: a Mac in English
//! with its region in Cyprus writes 20/01/2027.

use chrono::NaiveDate;

/// Returns `date` in the system's short form: the format of macOS's
/// Language & Region settings, and of Linux's `LC_TIME`.
#[must_use]
pub fn date(date: NaiveDate) -> String {
    system::short(date)
}

#[cfg(target_os = "macos")]
mod system {
    use chrono::{Datelike as _, NaiveDate};
    use objc2::rc::Retained;
    use objc2_foundation::{NSDate, NSDateFormatter, NSDateFormatterStyle, NSTimeZone};

    /// The seconds in a day.
    const DAY: f64 = 86_400.;

    /// Returns `date` as the user's region and their own date format write it.
    pub(super) fn short(date: NaiveDate) -> String {
        written(&formatter(), date)
    }

    /// Returns a formatter of short dates in the user's locale. It reads in
    /// GMT, as [`written`] places a day at its midnight there.
    fn formatter() -> Retained<NSDateFormatter> {
        let formatter = NSDateFormatter::new();
        formatter.setDateStyle(NSDateFormatterStyle::ShortStyle);
        formatter.setTimeZone(Some(&NSTimeZone::timeZoneForSecondsFromGMT(0)));
        formatter
    }

    /// Returns `date` as `formatter` writes it.
    fn written(formatter: &NSDateFormatter, date: NaiveDate) -> String {
        let days = date.num_days_from_ce() - NaiveDate::default().num_days_from_ce();
        let midnight = NSDate::dateWithTimeIntervalSince1970(f64::from(days) * DAY);
        formatter.stringFromDate(&midnight).to_string()
    }

    #[cfg(test)]
    mod tests {
        use chrono::NaiveDate;
        use objc2_foundation::{NSLocale, NSString};

        use super::{formatter, written};

        #[test]
        fn the_region_decides_the_order_not_the_language() {
            let date = NaiveDate::from_ymd_opt(2027, 1, 20).expect("a day");
            let in_locale = |name: &str| {
                let formatter = formatter();
                let locale = NSLocale::localeWithLocaleIdentifier(&NSString::from_str(name));
                formatter.setLocale(Some(&locale));
                written(&formatter, date)
            };
            assert!(in_locale("en_US").starts_with("1/20/"));
            assert!(in_locale("en_US@rg=cyzzzz").starts_with("20/01/"));
            assert!(in_locale("de_DE").starts_with("20.01."));
        }
    }
}

#[cfg(target_os = "linux")]
mod system {
    use std::fmt::Write as _;

    use chrono::{Locale, NaiveDate};

    /// Returns `date` as the locale of the session's times writes it.
    pub(super) fn short(date: NaiveDate) -> String {
        let locale = ["LC_ALL", "LC_TIME", "LANG"]
            .into_iter()
            .filter_map(|name| std::env::var(name).ok())
            .find(|value| !value.is_empty());
        short_in(locale.as_deref().unwrap_or_default(), date)
    }

    /// Returns `date` as `locale` writes it, a name such as `en_GB.UTF-8`.
    ///
    /// A locale glibc doesn't have, `C` or its other name `POSIX`, or one
    /// whose digits chrono can't write gets 2027-01-20, which reads the same
    /// everywhere. chrono knows `POSIX` and would give it the US order.
    fn short_in(locale: &str, date: NaiveDate) -> String {
        let name = locale.split('.').next().unwrap_or_default();
        let mut text = String::new();
        let written = name != "POSIX"
            && name.parse::<Locale>().is_ok_and(|locale| {
                write!(text, "{}", date.format_localized("%x", locale)).is_ok()
            });
        if written { text } else { date.to_string() }
    }

    #[cfg(test)]
    mod tests {
        use chrono::NaiveDate;

        use super::short_in;

        #[test]
        fn a_date_is_written_as_its_locale_does() {
            let date = NaiveDate::from_ymd_opt(2027, 1, 20).expect("a day");
            assert_eq!(short_in("en_GB.UTF-8", date), "20/01/27");
            assert_eq!(short_in("en_US.UTF-8", date), "01/20/2027");
            assert_eq!(short_in("de_DE", date), "20.01.2027");
        }

        #[test]
        fn a_locale_it_cannot_write_reads_the_same_everywhere() {
            let date = NaiveDate::from_ymd_opt(2027, 1, 20).expect("a day");
            for locale in ["", "C.UTF-8", "POSIX", "en_CY.UTF-8", "fa_IR.UTF-8"] {
                assert_eq!(short_in(locale, date), "2027-01-20", "{locale}");
            }
        }
    }
}
