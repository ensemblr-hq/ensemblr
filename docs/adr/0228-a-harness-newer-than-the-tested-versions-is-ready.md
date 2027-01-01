# A Harness newer than the tested versions is ready

Amended by ADR 0325: a Codex older than the tested versions is "Too old" and not ready, as Muse Code is (ADR 0324).

Each Harness's driver has a range of versions it was tested with. Ensemblr treated every version outside it the same: a grey "Works · untested version" pill in place of "Ready", a sentence saying the version hadn't been tested, and one more check to look at in Setup. Harnesses update often, sometimes daily, and most updates change nothing Ensemblr relies on. So a user who kept a Harness up to date saw a warning most of the time. A version older than the range is a different case: Ensemblr may rely on what it lacks. Codex before its oldest supported version never reports the gate hook as trusted, so its tool calls can't be checked.

## Decision

**The daemon says which side of the range a version is on.** `Readiness::Ready` carries a `VersionFit` (`Tested`, `Newer` or `Older`) instead of an `untested` flag.

**A newer version passes.** Its check is `Passed`, with `Fact::NewerVersion` in place of `Fact::Version`, so it reads "Ready" and doesn't count as something to look at. A small, muted "!" sits just before the pill in Diagnostics, the wizard and Settings › Harnesses. Its tooltip says the version is newer than the tested ones, should work normally, and may have new features Ensemblr doesn't fully support. It never promises that everything works, since nobody has tested that version. In Diagnostics and the wizard, a check that runs again drops the mark until it passes.

**An older version still warns**, in the words it had: a neutral pill and a sentence (ADR 0139).

## Considered options

- **The quiet mark for both sides.** It needs no protocol change, but it tells the user of an old version that it should work normally, which can be wrong.
- **Keep the warning and only restyle it.** Setup would still count it as something to look at, and every place that shows a warning would need an exception.
- **Say nothing about a newer version**, as Concierge does. A user who finds a new feature missing would have no hint why.

## Consequences

- This changes ADR 0139's example: "Works · untested version" now means an older version only.
- `PROTOCOL_VERSION` goes to 61. An app and a daemon of different versions can't connect, so a Fleet's Machines need the same version (ADR 0105, 0174).
- The daemon still logs a warning for any version outside the range.
