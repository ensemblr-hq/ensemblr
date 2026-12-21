# Every date and time a UI shows is written the way the system writes it

Ensemblr showed `Finished on 2026-09-27` in Settings, the UTC day cut out of a stored stamp. Its chat tooltips said "continues at 14:05" in 24 hours on a system set to 12, and its chart axes wrote `Mar 1` in English with the month first. One helper, `ensemblr_ui::clock::date`, already wrote a day the way the system does, but it covered a day and nothing else, and nothing made a view use it. ADR 0212 settled which language the UIs speak and says nothing about dates.

## Decision

This adds to ADR 0212 and doesn't reopen it.

- **Every date and time a UI shows comes from `ensemblr_ui::clock`.** The functions are `date`, `day_of`, `time`, `time_with_seconds`, `date_time` and `time_of_day`. The shared crate holds them, so both apps' UIs use the same ones.
- **The language on screen words the sentence; the system writes the date inside it.** An app in Russian on a system set to US English shows a Russian sentence with `1/20/27` and `5:05 PM` in it.
- **Numeric forms only.** No form has a month name, which would bring the system's language in beside the app's. A day is the system's short date, a time its short time.
- **macOS** reads `NSDateFormatter` in the user's current locale, so the region override and the user's own formats apply. Production code never calls `setLocale`: the forced 24-hour clock applies only to the default locale. The formatter is reused for a second, so a change of region or clock shows at the first draw after that.
- **Linux** reads `LC_ALL`, then `LC_TIME`, then `LANG`, and writes through chrono's glibc table. A locale with a 12-hour clock gets its own am and pm words; any other, and any name glibc lacks, gets 24 hours and an ISO date. The environment is read at each call, but a desktop changes it only at the next start. The desktop's own clock setting, such as GNOME's `clock-format`, isn't read.
- **A stamp shows its local day**, not its UTC day. A plain day in `config.json` stays that day, and text that isn't a date stays as written.
- **A chart axis follows the same forms.** `ensemblr-chart` stays pure: a tick says which moment it names (`Moment`), and the renderer writes it. Chart times stay in UTC. Steps under a second and whole years keep the chart's own label.
- **What stays ISO or English:** logs, the diagnostics bundle, the CLIs, text for agents, file names, stored values, text another service wrote, a chart's data table and its copy, and the SVG that Concierge's Published copy carries, which other people read.
- **Ensemblr's source scan fails on a date formatted by hand** (`.format("%`, `.format_localized(`, `split('T')`, `split_once('T')`, `[..10]`) anywhere in the app's `src`.

## In Concierge

Concierge shows an absolute date in one place, an Automation's schedule, and it followed the rule in none of its parts: the sentence under the cron field was English with a 24-hour time, the next Run named English weekdays, and the hour menu listed `00` to `23`.

- **The core hands out a shape, the app words it.** `ParsedSchedule::shape` returns a `ScheduleShape`; `describe` and croner's English wording are gone, which partly supersedes ADR 0044. `concierge-core` stays pure: no system formats, no catalogue. The app words the shape from its catalogue and writes each time with `clock::time`.
- **Weekday names, and the month of a yearly schedule, are the app language's.** They are words in a sentence: a Russian app on a US system must not say "Каждый Monday". A yearly schedule has no year, so no system date form fits it. This is the one place a month name appears, and it is the app's own. A real date, such as the next Run's, is always `clock::date`.
- **The hour menu shows the system's hour**, `14` or `2 PM`. The minute menu is unchanged, and the colon between the two shows only when the hour is bare digits. Nobody types a time: only cron is typed, and it keeps its notation.
- **An odd cron line reads "Custom schedule: …"** instead of croner's description, and the next Run under it says exactly when it fires.
- **The first day of the week stays Monday** in the picker and the sentence. It is a layout, not a written date: the picker's order, its storage and cron's ranges all agree on it.
- **The Published copy stays `1 October 2026, 14:05 UTC`.** It is rendered once on the publisher's Machine, encrypted and read by other people elsewhere, so the publisher's region would be wrong for them and `03/04/2026` is ambiguous.
- **Concierge's source scan** (`ui::source_scan::every_date_comes_from_the_clock`) covers all of its `src`, with the pasted pictures' file names exempt.

## Rejected

- **A month name in the system's language.** Mixed with the app's language it would read as a bug.
- **Reading GNOME's or KDE's clock setting.** Each desktop has its own, and `LC_TIME` is the one thing every Linux session answers.
- **Calling `setLocale` on macOS to pin a form.** It would drop the user's 24-hour setting.

## Consequences

A Linux session writes dates and times in the environment it started with. A user who changes the region sees it after the next start.

A reset more than a day away still shows only a time. That is a missing day, not a wrong format; `clock::date_time` makes it a small follow-up.

The scan can't see a raw stamp drawn as it came, so a view that shows one still has to call `day_of`.
