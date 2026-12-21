# Core reads a schedule, and the editor checks it as it is typed

Partly superseded by ADR 0261: `describe` and croner's wording are gone. The core returns a `ScheduleShape` and the app words it, in its own language, with the times as the system writes them. The text below is kept as the record of the earlier decision.

The New Automation screen says what a schedule means in words ("Every weekday at 09:00") and when its next Run is, and it marks a field that is wrong while the user fills in the form, not only after Save. Both UIs need this, so it lives in Rust, and the schedule part needs the same parser the daemon fires schedules with. Otherwise the editor could accept an expression the daemon then refuses, or the other way round.

`concierge-core` now reads a `Schedule`. `Schedule::parse` returns a `ParsedSchedule` or an `InvalidSchedule` (blank, the wrong number of fields, or the parser's reason). `ParsedSchedule::next_after` finds the next match on the wall clock of a time zone the caller passes in, and `ParsedSchedule::describe` gives the words. The daemon's `schedule::parse_cron` and `next_after` call these, so the daemon and the editors read an expression the same way. Core still does no I/O and reads no clock: the caller passes `now` and the zone, the daemon and the Linux UI both pass `chrono::Local`. That brings croner and chrono into core. croner moves there from the daemon. chrono comes with the workspace's `clock` feature, which core compiles but never calls.

The words are our own for the shapes people write: every N minutes, every hour at a minute, one or more times a day, weekdays, a list of days, a day of every month and a day of every year, plus the `@daily` style nicknames. Anything else falls back to croner's own `describe`, which reads stiffly ("At minute 0, of hour 0-6") but is never wrong. The next Run is said in the Linux UI's model ("tomorrow at 09:00, in 14 h"), because formatting a date for a person is presentation and the Mac app will use its own formatter.

The editor works the next Run out itself from what is typed, rather than showing the daemon's `next_run`, so the line changes as the user types and needs no request. For a saved, unchanged schedule the two agree, except right after a missed match the daemon is about to fire. A turned-off Automation says it starts no Run instead of giving a time.

A field shows its error once the user has left it, and from then on as they type; Save shows every error at once, and the message over the form names the fields to check. A blank new form isn't called wrong before the user has done anything. The validation lives in the Linux UI's `model::automations` (`AutomationDraft::problems`, `form::field_error`), and Save still refuses what it finds.

## Considered options

- **A request that asks the daemon to describe a schedule.** The daemon already owns the parser, but every keystroke would be a round trip, and the editor would have nothing to say while the daemon is down.
- **Describing schedules in each UI.** The Mac app would need its own copy of the wording table and its own cron parser, and the two could drift from each other and from the daemon.
- **Only croner's descriptions.** They exist and they are correct, but "At 12:00, on Monday, Tuesday, Wednesday, Thursday, and Friday" is not how anyone says "every weekday at 12:00". The common shapes get our wording, the rest get croner's.
- **A cron description crate.** The candidates on crates.io, `cron-descriptor` and `cronspeak`, are 0.1 releases that read expressions with their own parsers, which could disagree with croner on what is valid. croner already ships a description, so a second crate would only add wording we can write in a short table.

## Consequences

- `concierge-core` depends on croner and chrono. A croner bump changes what both the daemon and the editors accept, together.
- The schedule wording is tested in `concierge-core`, the next-Run wording and the field errors in `concierge-linux`'s `model::automations::form`.
- `concierge-ffi` can expose `Schedule::parse` and `describe` to the Mac app when its editor is built (phase 12).

Update (ADR 0063): The macOS app is the GPUI app and links `concierge-core` directly. `concierge-ffi` is gone, so nothing needs to expose this to Swift.
