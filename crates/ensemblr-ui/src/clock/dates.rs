//! Days and times as the system writes them. The region the user set there
//! decides the order of day and month and the clock, not the language on
//! screen: a Mac in English with its region in Cyprus writes 20/01/2027.

use chrono::{NaiveDate, NaiveDateTime};

/// Returns `date` in the system's short form: the format of macOS's
/// Language & Region settings, and of Linux's `LC_TIME`.
#[must_use]
pub fn date(date: NaiveDate) -> String {
    system::short(date)
}

/// Returns the time of `at` as the system writes it, "17:05" or "5:05 PM".
/// `at` is the wall clock to show: no time zone is applied.
#[must_use]
pub fn time(at: NaiveDateTime) -> String {
    system::time(at, false)
}

/// Returns the time of `at` with its seconds, as the system writes it.
/// `at` is the wall clock to show: no time zone is applied.
#[must_use]
pub fn time_with_seconds(at: NaiveDateTime) -> String {
    system::time(at, true)
}

/// Returns the day and time of `at` as the system writes them. `at` is the
/// wall clock to show: no time zone is applied.
#[must_use]
pub fn date_time(at: NaiveDateTime) -> String {
    system::date_time(at)
}

/// Returns the day of `stamp` in the system's form: a plain day, or the
/// local day of an RFC 3339 time. Any other text stays as it is.
#[must_use]
pub fn day_of(stamp: &str) -> String {
    chrono::DateTime::parse_from_rfc3339(stamp)
        .map(|at| at.with_timezone(&chrono::Local).date_naive())
        .or_else(|_| stamp.parse::<NaiveDate>())
        .map_or_else(|_| stamp.to_owned(), date)
}

#[cfg(target_os = "macos")]
mod system {
    use std::cell::RefCell;
    use std::time::{Duration, Instant};

    use chrono::{Datelike as _, NaiveDate, NaiveDateTime, Timelike as _};
    use objc2::rc::Retained;
    use objc2_foundation::{NSDate, NSDateFormatter, NSDateFormatterStyle, NSTimeZone};

    /// The seconds in a day.
    const DAY: f64 = 86_400.;

    /// How long a formatter is reused before a new one reads the user's
    /// region and clock again. A formatter costs about 76 µs to make and 1 µs
    /// to reuse, and a bar chart draws a thousand labels at every paint; a
    /// second keeps a change of region or clock showing within a second.
    const REUSE: Duration = Duration::from_secs(1);

    /// A formatter and what it was made for.
    struct Made {
        /// The date and time styles it was made with.
        styles: (NSDateFormatterStyle, NSDateFormatterStyle),
        /// When it was made.
        at: Instant,
        /// The formatter itself.
        formatter: Retained<NSDateFormatter>,
    }

    thread_local! {
        /// The last formatter this thread made, for [`written_with`].
        static LAST: RefCell<Option<Made>> = const { RefCell::new(None) };
    }

    /// Returns `at` as a formatter with the two styles writes it: the last
    /// one this thread made while it has the same styles and is younger than
    /// [`REUSE`], else a new one.
    fn written_with(
        date_style: NSDateFormatterStyle,
        time_style: NSDateFormatterStyle,
        at: NaiveDateTime,
    ) -> String {
        LAST.with_borrow_mut(|slot| {
            let reusable = slot.as_ref().is_some_and(|made| {
                made.styles == (date_style, time_style) && made.at.elapsed() < REUSE
            });
            if !reusable {
                *slot = Some(Made {
                    styles: (date_style, time_style),
                    at: Instant::now(),
                    formatter: formatter(date_style, time_style),
                });
            }
            slot.as_ref()
                .map_or_else(String::new, |made| written(&made.formatter, at))
        })
    }

    /// Returns `date` as the user's region and their own date format write it.
    pub(super) fn short(date: NaiveDate) -> String {
        written_with(
            NSDateFormatterStyle::ShortStyle,
            NSDateFormatterStyle::NoStyle,
            date.and_time(chrono::NaiveTime::MIN),
        )
    }

    /// Returns the time of `at` as the user's region writes it, with its
    /// seconds when `seconds` is set.
    pub(super) fn time(at: NaiveDateTime, seconds: bool) -> String {
        let style = if seconds {
            NSDateFormatterStyle::MediumStyle
        } else {
            NSDateFormatterStyle::ShortStyle
        };
        written_with(NSDateFormatterStyle::NoStyle, style, at)
    }

    /// Returns the day and time of `at` as the user's region writes them.
    pub(super) fn date_time(at: NaiveDateTime) -> String {
        written_with(
            NSDateFormatterStyle::ShortStyle,
            NSDateFormatterStyle::ShortStyle,
            at,
        )
    }

    /// Returns a formatter in the user's locale with the two styles. It
    /// reads in GMT, as [`written`] places a wall clock there.
    ///
    /// Production code never calls `setLocale`: the user's 24-hour clock
    /// setting applies only to the default locale.
    fn formatter(
        date_style: NSDateFormatterStyle,
        time_style: NSDateFormatterStyle,
    ) -> Retained<NSDateFormatter> {
        let formatter = NSDateFormatter::new();
        formatter.setDateStyle(date_style);
        formatter.setTimeStyle(time_style);
        formatter.setTimeZone(Some(&NSTimeZone::timeZoneForSecondsFromGMT(0)));
        formatter
    }

    /// Returns `at` as `formatter` writes it.
    fn written(formatter: &NSDateFormatter, at: NaiveDateTime) -> String {
        let days = at.date().num_days_from_ce() - NaiveDate::default().num_days_from_ce();
        let since_epoch = f64::from(days) * DAY + f64::from(at.num_seconds_from_midnight());
        let moment = NSDate::dateWithTimeIntervalSince1970(since_epoch);
        formatter.stringFromDate(&moment).to_string()
    }

    #[cfg(test)]
    mod tests {
        use chrono::{NaiveDate, NaiveDateTime};
        use objc2_foundation::{NSLocale, NSString};

        use super::{NSDateFormatterStyle as Style, formatter, written};

        /// Returns the afternoon of 20 January 2027 at 14:05.
        fn afternoon() -> NaiveDateTime {
            NaiveDate::from_ymd_opt(2027, 1, 20)
                .and_then(|day| day.and_hms_opt(14, 5, 0))
                .expect("a moment")
        }

        /// Returns `at` as `locale` writes it with the two styles.
        fn in_locale(locale: &str, date: Style, time: Style, at: NaiveDateTime) -> String {
            let formatter = formatter(date, time);
            let locale = NSLocale::localeWithLocaleIdentifier(&NSString::from_str(locale));
            formatter.setLocale(Some(&locale));
            written(&formatter, at)
        }

        #[test]
        fn the_region_decides_the_order_not_the_language() {
            let day = |locale| in_locale(locale, Style::ShortStyle, Style::NoStyle, afternoon());
            assert!(day("en_US").starts_with("1/20/"));
            assert!(day("en_US@rg=cyzzzz").starts_with("20/01/"));
            assert!(day("de_DE").starts_with("20.01."));
        }

        #[test]
        fn the_region_decides_the_clock() {
            let time = |locale| in_locale(locale, Style::NoStyle, Style::ShortStyle, afternoon());
            assert_eq!(time("en_GB"), "14:05");
            let american = time("en_US");
            assert!(american.starts_with("2:05"), "{american}");
            assert!(american.ends_with("PM"), "{american}");
        }

        #[test]
        fn a_reused_formatter_still_writes_each_form_its_own_way() {
            let at = afternoon();
            let fresh = |date, time| written(&formatter(date, time), at);
            let date = fresh(Style::ShortStyle, Style::NoStyle);
            let time = fresh(Style::NoStyle, Style::ShortStyle);
            assert_eq!(super::short(at.date()), date);
            assert_eq!(super::time(at, false), time);
            assert_eq!(super::short(at.date()), date);
            assert_eq!(
                super::date_time(at),
                fresh(Style::ShortStyle, Style::ShortStyle)
            );
            assert_eq!(
                super::time(at, true),
                fresh(Style::NoStyle, Style::MediumStyle)
            );
        }

        #[test]
        fn a_day_and_time_has_both() {
            let both = in_locale("en_GB", Style::ShortStyle, Style::ShortStyle, afternoon());
            assert!(both.starts_with("20/01/"), "{both}");
            assert!(both.ends_with("14:05"), "{both}");
        }
    }
}

#[cfg(target_os = "linux")]
mod system {
    use std::fmt::Write as _;

    use chrono::{DateTime, Locale, NaiveDate, NaiveDateTime, Utc};

    /// Returns the name of the locale the session's times are written in:
    /// `LC_ALL`, then `LC_TIME`, then `LANG`, or an empty name.
    fn session_locale() -> String {
        ["LC_ALL", "LC_TIME", "LANG"]
            .into_iter()
            .filter_map(|name| std::env::var(name).ok())
            .find(|value| !value.is_empty())
            .unwrap_or_default()
    }

    /// Returns `date` as the locale of the session's times writes it.
    pub(super) fn short(date: NaiveDate) -> String {
        short_in(&session_locale(), date)
    }

    /// Returns the time of `at` as the session's locale writes it, with its
    /// seconds when `seconds` is set.
    pub(super) fn time(at: NaiveDateTime, seconds: bool) -> String {
        time_in(&session_locale(), at, seconds)
    }

    /// Returns the day, a space and the time of `at`, as the session's
    /// locale writes them.
    pub(super) fn date_time(at: NaiveDateTime) -> String {
        format!("{} {}", short(at.date()), time(at, false))
    }

    /// Returns the glibc locale chrono has under `locale`, a name such as
    /// `en_GB.UTF-8`. `C` and its other name `POSIX` have none, though
    /// chrono knows `POSIX` and would give it the US forms.
    fn known(locale: &str) -> Option<Locale> {
        let name = locale.split('.').next().unwrap_or_default();
        if name == "POSIX" {
            return None;
        }
        name.parse::<Locale>().ok()
    }

    /// Returns `date` as `locale` writes it, a name such as `en_GB.UTF-8`.
    ///
    /// A locale glibc doesn't have, `C` or its other name `POSIX`, or one
    /// whose digits chrono can't write gets 2027-01-20, which reads the same
    /// everywhere.
    fn short_in(locale: &str, date: NaiveDate) -> String {
        let mut text = String::new();
        let written = known(locale)
            .is_some_and(|locale| write!(text, "{}", date.format_localized("%x", locale)).is_ok());
        if written { text } else { date.to_string() }
    }

    /// Where a 12-hour clock puts its am or pm word.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    enum Meridiem {
        /// Before the hour, as `zh_HK` writes it.
        Before,
        /// After the minutes, as `en_US` writes it.
        After,
    }

    /// How a locale writes its clock: what parts the hour from the minutes,
    /// and, for a 12-hour clock, where its am or pm word goes.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    struct Clock {
        /// `:`, or `.` as `fi_FI` writes it.
        separator: char,
        /// `None` for a 24-hour clock.
        meridiem: Option<Meridiem>,
    }

    /// What a name chrono lacks, and a locale whose time can't be written,
    /// get: 24 hours with a colon.
    const TWENTY_FOUR_HOURS: Clock = Clock {
        separator: ':',
        meridiem: None,
    };

    /// Returns `time` written with `form` in `locale`, or `None` when chrono
    /// can't write it. It never panics: it writes with `write!`, not
    /// `to_string()`.
    fn localized(time: &DateTime<Utc>, form: &str, locale: Locale) -> Option<String> {
        let mut text = String::new();
        write!(text, "{}", time.format_localized(form, locale))
            .is_ok()
            .then_some(text)
    }

    /// Returns what parts the hour from the minutes in `clock`, the text of
    /// a locale's `%X`: `.` when that is all that stands between the two,
    /// else `:`. A locale that writes 時分秒 keeps the colon.
    fn separator_of(clock: &str) -> char {
        let after_hour = clock
            .trim_start_matches(|c: char| !c.is_ascii_digit())
            .trim_start_matches(|c: char| c.is_ascii_digit());
        match after_hour.split(|c: char| c.is_ascii_digit()).next() {
            Some(".") => '.',
            _ => ':',
        }
    }

    /// Returns how `locale` writes its clock, read from its own `%X` and
    /// `%p` for 13:00:00.
    ///
    /// The moment is written in UTC, since some locales' `%X` names a zone
    /// (`hi_IN`, `ar_EG`), which a value without one can't give. A clock is
    /// 12-hour when its `%X` has no "13" and the locale has an am and pm
    /// word: glibc has `ms_MY` with a 12-hour `%X` and no such words. The
    /// word leads when it stands before the first digit, as in `zh_HK`.
    fn clock_of(locale: Locale) -> Clock {
        let Some(thirteen) = NaiveDate::from_ymd_opt(2000, 1, 1)
            .and_then(|day| day.and_hms_opt(13, 0, 0))
            .map(|at| at.and_utc())
        else {
            return TWENTY_FOUR_HOURS;
        };
        let Some(clock) = localized(&thirteen, "%X", locale) else {
            return TWENTY_FOUR_HOURS;
        };
        let word = localized(&thirteen, "%p", locale).unwrap_or_default();
        let meridiem = (!word.is_empty() && !clock.contains("13")).then(|| {
            let first_digit = clock.find(|c: char| c.is_ascii_digit());
            match (clock.find(&word), first_digit) {
                (Some(at), Some(digit)) if at < digit => Meridiem::Before,
                _ => Meridiem::After,
            }
        });
        Clock {
            separator: separator_of(&clock),
            meridiem,
        }
    }

    /// Returns the digits of the time of `at`: `hour` is chrono's form of
    /// the hour, `separator` parts it from the minutes and the seconds.
    fn digits(at: NaiveDateTime, hour: &str, separator: char, seconds: bool) -> String {
        let form = if seconds {
            format!("{hour}{separator}%M{separator}%S")
        } else {
            format!("{hour}{separator}%M")
        };
        at.format(&form).to_string()
    }

    /// Returns the time of `at` as `locale` writes it, a name such as
    /// `en_GB.UTF-8`, with its seconds when `seconds` is set.
    ///
    /// A locale with a 12-hour clock gets its own am and pm word, before or
    /// after the time as it puts it, and its own separator; any other,
    /// including a name glibc lacks, gets 24 hours.
    fn time_in(locale: &str, at: NaiveDateTime, seconds: bool) -> String {
        let Some(locale) = known(locale) else {
            return digits(at, "%H", TWENTY_FOUR_HOURS.separator, seconds);
        };
        let clock = clock_of(locale);
        let word = clock
            .meridiem
            .and_then(|place| Some((place, localized(&at.and_utc(), "%p", locale)?)));
        match word {
            Some((Meridiem::Before, word)) => {
                format!("{word} {}", digits(at, "%-I", clock.separator, seconds))
            }
            Some((Meridiem::After, word)) => {
                format!("{} {word}", digits(at, "%-I", clock.separator, seconds))
            }
            None => digits(at, "%H", clock.separator, seconds),
        }
    }

    #[cfg(test)]
    mod tests {
        use chrono::{NaiveDate, NaiveDateTime};

        use super::{short_in, time_in};

        /// Returns the afternoon of 20 January 2027 at 14:05:09.
        fn afternoon() -> NaiveDateTime {
            NaiveDate::from_ymd_opt(2027, 1, 20)
                .and_then(|day| day.and_hms_opt(14, 5, 9))
                .expect("a moment")
        }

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

        #[test]
        fn a_time_is_written_as_its_locale_does() {
            let at = afternoon();
            assert_eq!(time_in("en_US.UTF-8", at, false), "2:05 PM");
            assert_eq!(time_in("en_GB.UTF-8", at, false), "14:05");
            assert_eq!(time_in("de_DE", at, false), "14:05");
            assert_eq!(time_in("en_US.UTF-8", at, true), "2:05:09 PM");
            assert_eq!(time_in("de_DE", at, true), "14:05:09");
        }

        #[test]
        fn a_locale_writes_its_own_separator_and_places_its_am_pm_word() {
            let at = afternoon();
            assert_eq!(time_in("fi_FI.UTF-8", at, false), "14.05");
            assert_eq!(time_in("fi_FI.UTF-8", at, true), "14.05.09");
            assert_eq!(time_in("zh_HK", at, false), "下午 2:05");
            assert_eq!(time_in("zh_HK", at, true), "下午 2:05:09");
            let assamese = time_in("as_IN", at, false);
            assert!(assamese.starts_with("2.05 "), "{assamese}");
            let tamil = time_in("ta_IN", at, false);
            assert!(tamil.ends_with(" 2:05"), "{tamil}");
        }

        #[test]
        fn a_locale_without_a_clock_of_its_own_gets_24_hours() {
            for locale in ["", "C.UTF-8", "POSIX", "en_CY.UTF-8", "ms_MY"] {
                assert_eq!(time_in(locale, afternoon(), false), "14:05", "{locale}");
            }
        }

        #[test]
        fn a_locale_whose_time_names_a_zone_still_gets_12_hours() {
            let text = time_in("hi_IN", afternoon(), false);
            assert!(text.starts_with("2:05"), "{text}");
        }
    }
}

#[cfg(test)]
mod tests {
    use chrono::NaiveDate;

    use super::{date, day_of};

    #[test]
    fn a_stamp_reads_as_its_local_day() {
        let day = NaiveDate::from_ymd_opt(2026, 12, 31).expect("a day");
        let written = date(day);
        assert_eq!(day_of("2026-12-31"), written);
        let noon = day
            .and_hms_opt(12, 0, 0)
            .and_then(|noon| noon.and_local_timezone(chrono::Local).single())
            .expect("a local noon");
        assert_eq!(day_of(&noon.to_rfc3339()), written);
        assert_eq!(day_of("someday"), "someday");
    }
}
