# Phase 23: Harness errors, native screens with a way out

- Linear: [TSC-413](https://linear.app/theswisscheese/issue/TSC-413)
- Milestone: M4 Agents and control
- Depends on: [phase 6](phase-06-agent-sessions.md), [phase 8](phase-08-timeline-and-composer.md), [phase 15](phase-15-settings-and-onboarding.md), [phase 20](phase-20-install-and-sign-in.md) and [phase 22](phase-22-harness-activity.md)
- ADRs: 0211, with 0105, 0115, 0121, 0199, 0203, 0210
- Crates: `ensemblr-harness`, `ensemblr-claude`, `ensemblr-codex`, `ensemblr-pi`, `ensemblr-fake-harness`, `ensemblr-core`, `ensemblr-protocol`, `ensemblr-client`, `ensemblr-daemon`, `ensemblr-app`

## Goal

Claude Code, Codex and Pi report about two hundred distinct error states between them. Ensemblr shows eight. The daemon flattens the rest to `TurnFailure::Other` or `Failure::SessionNotRunning`, drops the Harness's own words before the app sees them, and the app answers almost every failure with Retry. A user whose organisation forbids OAuth, whose model was withdrawn, or whose prompt no longer fits the context window sees "The turn failed." and a Retry that fails the same way.

This phase gives every state a code that says which recovery it earns, keeps the Harness's words beside the code in a bounded detail, and gives each kind of failure a native screen in the place the design language puts it, with buttons that lead out of it.

The drivers classify, the daemon maps and keeps, the app presents.

## Decisions

The user asked, on 2026-11-28, for native error screens for every error state the three Harnesses produce, with action items, from four audits (`.context/p23/audit-claude.md`, `audit-codex.md`, `audit-pi.md`, `audit-ensemblr.md`). The same day the user answered five open questions (`.context/p23/open-questions.md`):

- New Session after a missing conversation starts with the failed prompt in its draft, and nothing else.
- A silent Harness shows as Not responding after three minutes.
- A rate-limited turn with a known reset continues by itself once at the reset: always while AFK is on, and outside AFK when the user turns on the row's Continue at reset.
- Notifications go out for failed turns as today, each code with its own body, and for Not responding once.
- A Harness warning shows as one notice per source and name per turn, its text under Details.

The rest were made without the user and are in ADR 0211 and logged in `ASSUMPTIONS.md`.

The audits' own open questions, settled here:

- A failed turn's provider text is stored on the row, capped at 4 KiB, and shown under the row's disclosure (design language §4.1, Failure row). It also stays in the daemon's log.
- The flattened kinds become their own codes where the recovery differs, and merge where it doesn't (the taxonomy below).
- A Session that can't start or resume shows a block in its chat tab, not a toast and not only the failed echo.
- A turn that fails with `NotSignedIn` or `Crash`, and a start that fails as `NotSignedIn` or `Program`, make the daemon probe that Harness again at once, so the footer and Setup agree with the row.
- The `NotSignedIn` row runs Setup's Sign-in in place, through `fix_controls`.
- A refused model, Thinking level or Permission mode change shows in the composer's problem strip, beside the control that snapped back, with its real cause.
- A missing saved conversation offers New Session first. Restoring Claude's or Codex's own transcript isn't something Ensemblr can do or reads (ADR 0007).
- A Harness's automatic retry shows as live status while it runs and leaves nothing in the timeline when it succeeds. One that gives up ends in the turn's failure row.

One audit claim didn't hold: `audit-ensemblr.md` §3 says nothing scans Ensemblr's app for foreign tooltips and plain refresh buttons. `ensemblr-ui`'s own tests scan `apps/ensemblr/crates` for both (`crates/ensemblr-ui/src/source_scan/tests.rs:20`, `:222`), so the scans already guard this phase's screens.

## What review added

Council loops reviewed the code and the screens after the build. Where they changed a rule, these lines replace the ones below.

- Only the failure that ended the Session's newest turn gets a primary button, the rate-limit switch, the countdown and the in-place sign-in. Older rows keep their mark, sentence and Details, with secondary recoveries. A failure row has 24 px above and below it.
- Details uses one disclosure everywhere: a chevron and "Details" in secondary text. Retry is a text button everywhere. The start block's Retry reads "Starting…" while its start runs.
- The rate-limit row has one tabular line, "Resets in 1:42:10 · continues at 22:29". While the switch shows, Continue is the secondary "Continue now" and the switch is the main control. Once a later turn exists, the old row loses its countdown and switch.
- A signed-out row has no command chip. The row and the start block offer the Harness's own Sign in in place, whatever Setup's check says. While the sign-in runs, its progress and Stop take the button's place and Retry waits for it. For a Workspace on another Environment the row shows the command to run there instead.
- Turn off Plan Mode and Turn off AFK set the mode off and never toggle it. They show only while the mode is on.
- The start block's Retry resends the message that didn't get through. With no such message, the block says that sending one starts the Harness again. While the block shows, the message's own tag is one muted "Not sent yet" line with Edit prompt. Copy path is gone: it copied the Workspace's root, not the directory that failed, and Details already carries the Harness's words with the path.
- Not responding uses the needs-you tone. Its popover puts "Restart Claude Code" (the Harness's name) first, with one line on what each choice does. The notification reads `SessionSummary.unresponsive_since` (protocol 47), so a Session in a Workspace the user isn't looking at notifies too.
- A refused Permission mode change stays a toast, since it is a Workspace request and not a Session's. The composer strip puts the Harness's reason after a colon.
- Models unreadable carries no detail; the daemon logs the error with the Harness named. Setup offers "Check again", and Diagnostics shows it as quietly as the footer does, since the Harness still starts with a known model.
- Every failure detail goes through one sanitizer, `FailureDetail::redacted`: it strips control sequences and masks the Workspace's secrets on the whole text before it caps it.
- Continue at reset checks the wall clock at least once a minute, so a Machine that slept through the reset continues within a minute of waking. A firing that the send's checks refuse uses up that failure's one automatic attempt.
- A send picks its Harness process and queues its command under one lock, so Restart and the reset timer can't come between them. A turn that settled with a failure before the process ended keeps that failure and gets no Crash row.
- Pi keeps a sign-in or rate-limit failure that follows an overflow compaction. Codex keys its quota windows by bucket, and a reset counts down only when exactly one window ran out. A Codex final error that never gets its completion settles at once on EOF, or after 2 s with the queued messages held until the completion or EOF. A Codex Connector's startup error reaches the daemon at the next turn's Init. Claude's generic failed Result after a limit that came after work leaves the turn Idle.
- Follow-ups: Restart Agent is enabled for a Session whose Harness isn't running (the daemon answers, and the next message starts it); a start problem isn't tied to the prompt that caused it.

## Changed after the phase

The user asked for these on 2026-11-28, after the phase merged. They replace the Connector and notice rules above and below.

- Two or more Connectors down in one turn draw one notice at the last one's row: how many and why, one Open Connectors, and each name with what the Harness said behind Details. One Connector keeps its own notice (#228).
- A Session says its Connectors are down once. The daemon records Connector down notices only from the first Init that has any Connector down; a later Init, a Restart, a crash or a daemon restart adds none, since the store says the Session said it; the daemon keeps that answer per Session while it runs. A timeline recorded before this holds Connector notices at every Harness run, so the app shows only the first turn with any. A Connector that goes down only after that Init (Codex reports a slow server's startup failure at a later turn's Init) gets no notice, and the count can be lower than the Connectors panel's; the panel shows each one's status.
- A notice with an action, Open Connectors today, stays in view when its turn settles instead of folding behind the work line, so the one Connector notice isn't hidden by the turn's calls.
- A sub-agent's Session, a Manager's or a Leaf's, records no notice of a problem that didn't stop its turn: Compaction failed, Connector down, Harness warning and Checkpoint failed. Its failures still show.
- Every recovery press reaches the chat tabs directly rather than through the keyboard focus, so Open Connectors works with the focus in the sidebar or a terminal (#228).

## Scope

In:

1. **One taxonomy.** `TurnFailure` gains seven codes, so a failed turn has fifteen. A Session that can't start or resume carries a `StartCause` or `ResumeProblem`. Transient states (retrying, compacting, not responding) are live status. A refused setting change and a control request that timed out get their own request failure codes. Every Harness state in the audits lands on one of these, by the table in Function.
2. **Failure detail.** A failure keeps the Harness's or provider's words beside its code: at most 4 KiB, control sequences stripped, known secret values redacted, and the HTTP status when the Harness gave one. The app shows it only under a disclosure, in an `output_box`. The code still picks the sentence (ADR 0115, ADR 0211).
3. **The drivers classify.** Claude's `assistant.error` names, `terminal_reason` and `api_error_status`; Codex's `codexErrorInfo` tags, `ModelProviderError` data and `willRetry`; Pi's `stopReason`, `auto_retry_*`, `compaction_*` and `extension_error`. Each driver reports them through new harness-neutral events. Only the driver parses its protocol.
4. **Recoveries per code**, on the failure row: Retry, Continue, Edit prompt, Sign in (in place), Switch model, New Session, Open status page, Open diagnostics, Open Connectors. A tool refused for Plan Mode, AFK or an Off Connector gets the action that undoes it.
5. **Start and resume block.** A chat tab whose Harness didn't start or resume shows a block at the end of its timeline: what failed, when the Session last answered, the detail under a disclosure, and the recoveries its cause earns.
6. **Live status in the activity strip.** Retrying, with the attempt and a `tnum` countdown to the next one; Compacting; and Not responding after three minutes with no word from the Harness while no tool call, approval or question is open. Not responding offers Stop and Restart.
7. **Restart.** A user can end a Session's Harness process and have it resume on the next message, from the Not responding status, the start block and the palette.
8. **Notices.** Compaction failed, a Connector that failed or needs sign-in, and a Harness warning (a hook, a Pi extension, Codex's configuration), each once per source and name per turn, with its detail.
9. **One wording per code** across the row, the tab and Workspace mark tooltips, the desktop notification and Setup.
10. **Setup tells the truth.** A model list that fails for any reason other than sign-in reports `Readiness::ModelsUnreadable` instead of keeping `Ready`.
11. **Fixes found by the audits**: a rate limit's reset comes from the window that ran out, not the last one reported; a steer Codex can't take during review or compaction goes to the queue.
12. **Continue at reset.** A turn that stopped on a rate limit with a known reset continues once, sent by the daemon shortly after the reset: on its own while AFK is on, and outside AFK when the user turns on the row's Continue at reset, which is off by default.

Out, each a follow-up:

- Compacting on request (`/compact`, Codex's `thread/compact/start`, Pi's `compact`) as a recovery for a full context window.
- Links to a provider's billing or usage page.
- Claude's `startup_failure_reason`, which needs `CLAUDE_CODE_STARTUP_FAILURE_RESULTS` set on the CLI.
- Model fallback and reroute notices (Claude's `model_refusal_fallback`, Codex's `model/rerouted`).
- A sub-agent's failure reason on its card, and Codex's child turn errors.
- Reconnect, sign-in and elicitation for a Connector (still phase 22's follow-up).
- A counter of unknown or malformed Harness frames in Diagnostics.
- The Setup fix run's daemon-written `RunState::Failed { message }` and the Connectors panel's raw error string, which predate ADR 0211 and move to codes and a disclosure in a later pass.
- Codex's misalignment continuation and verification workflows.
- An armed Continue at reset that survives a daemon restart.

## Placement

Nothing is a window-wide banner. Each failure lives where its scope is.

- **Failure row** (timeline, design language §4.1). The failed mark, one sentence from the code, a "Details" disclosure when a detail exists, and the recoveries the code earns as buttons, the first one primary. The disclosure opens an `output_box` with the detail and, on its own line, "HTTP 529" when a status came with it. A rate limit with a known reset counts down in `tnum`, and has a Continue at reset switch beside Continue. While a continue is armed the switch is on and a line under the countdown says when and who armed it: "Continues at 14:05", or "AFK continues at 14:05". Turning the switch off disarms either kind. `NotSignedIn` swaps its command chip for `fix_controls`' Sign-in row, which runs the sign-in in place and shows the run's last lines if it fails.
- **Start block** (chat tab, at the end of the timeline, above the composer). Drawn like the failure row inside `parts::attention_card`, with the failed mark: one sentence for the cause, a second saying when the Session last answered, the disclosure, and the recoveries. It stays until the Harness starts. The composer below it keeps the draft, and sending tries the start again. A Session with no turns yet shows the block in place of the empty state.
- **Composer problem strip** (above the composer, the existing strip). A refused setting change names the setting and why ("Codex didn't take the model gpt-x: it isn't offered on this account."), with the detail as a tooltip and Pick another model, which opens the picker it came from.
- **Activity strip** (phase 22's strip above the composer). A third trigger, on the left before the goal: Retrying 2 of 10 · 0:08, Compacting…, or Not responding · 3 min. It opens a popover with the detail and, for Not responding, Stop and Restart {Harness}. Nothing else in the strip moves.
- **Tab and Workspace marks.** The failed glyph, as today, for a failed turn and for a start or resume problem. The tooltip uses the code's short phrase, the same words the row's sentence starts from, and adds "continues at 14:05" while a continue is armed. The Workspace mark's tooltip names the Session.
- **Desktop notification.** One body per code ("Lost its sign-in in {workspace}", "Ran out of context in {workspace}"). Start problems and live status don't notify; Not responding does, once.
- **Setup and the footer.** `ModelsUnreadable` gets a check row with its sentence and "Check again". It carries no detail; the daemon logs the error. A re-probe after a failed turn updates both at once.
- **Toasts** stay for transient request failures only (a branch that didn't start, a tab that didn't close), now with the cause's sentence.

At 960×600 the row's buttons wrap under the sentence, and the strip's status trigger drops its countdown before the goal truncates.

## Function

### The codes and what each earns

| Code | Claude Code | Codex | Pi | Row recoveries |
| --- | --- | --- | --- | --- |
| `not_signed_in` | `authentication_failed` | `unauthorized`, any nested 401 | the existing 401 and API-key match | Sign in, Retry |
| `account_blocked` | `oauth_org_not_allowed`, `account_on_hold`, `verification_required`, `cloud_credential_error` | | | Retry |
| `billing` | `billing_error` | `sessionBudgetExceeded`, `apiKeySpendLimitExceeded`, `projectSpendLimitExceeded`, `organizationSpendLimitExceeded`, credits or spend control reached | a quota or budget error Pi didn't retry | Continue |
| `rate_limit` | `rate_limit` | `usageLimitExceeded`, `rateLimitExceeded` | a rate limit that outlived Pi's retries | Continue, with the countdown; Continue at reset when the reset is known |
| `provider_unavailable` | `overloaded`, `server_error` | `serverOverloaded`, `internalServerError`, `flexUnavailable`, `policyCapacityUnavailable`, `responseTooManyFailedAttempts` | `auto_retry_end` with `success: false` | Retry, Open status page (Claude Code, Codex) |
| `disconnected` | | `httpConnectionFailed`, `responseStreamConnectionFailed`, `responseStreamDisconnected` | | Retry |
| `invalid_request` | `invalid_request`, `terminal_reason: image_error` | `badRequest` | | Edit prompt, Retry |
| `model_unavailable` | `model_not_found` | `modelNotFound`, `modelProviderMismatch`, `modelProviderNotConfigured`, `modelProviderPolicyConflict` | | Switch model, Retry |
| `context_full` | `terminal_reason: prompt_too_long` | `contextWindowExceeded` | an error after a compaction whose reason was `overflow` | Edit prompt, New Session |
| `limit_reached` | `max_output_tokens` (output), `error_max_turns` (turns), `error_max_budget_usd` (spend), `error_max_structured_output_retries` and `malformed_tool_use_exhausted` (attempts) | `tooManyDenials` (attempts) | `stopReason: length` (output) | Continue, Edit prompt |
| `refusal` | `stop_reason: refusal`, `model_refusal_no_fallback` | `cyberPolicy`, `bioPolicy`, `misalignmentPolicyViolation` | | Edit prompt |
| `cancelled` | `hook_stopped`, `stop_hook_prevented` (hook) | `inferenceHookDenied` (hook); an interruption Ensemblr didn't ask for (Harness) | `stopReason: aborted` that Ensemblr didn't ask for (Harness) | Continue, Retry |
| `crash` | the process exited mid-turn | the same | the same | Retry, Open diagnostics |
| `other` | `error_during_execution`, `unknown`, any other name | `other`, `sandboxError`, `threadRollbackFailed`, a failed turn with no cause | any other error, a refused prompt RPC | Retry |
| `interrupted` | the user's Stop | the same | the same | none |

Every row with a detail has the disclosure. `crash`'s detail is the end of the process's stderr. `other` is no longer a dead end: its detail says what failed.

The first main-thread failure of a turn wins, as today. A rate limit or billing stop after the turn did work still doesn't fail it, and its words stay. A user's interrupt and a submitted plan still take precedence.

### A Session that can't start or resume

| Cause | From | Block recoveries |
| --- | --- | --- |
| `not_signed_in` | `StartError::NotLoggedIn`, Codex's `account: null`, Pi with no eligible model | Sign in (the Harness's own Setup fix), Retry |
| `directory` | `StartError::WorkingDirectory`, `StartError::SessionDirectory` | Retry, Open diagnostics |
| `program` | `StartError::Spawn` | Open Setup, Retry |
| `unready { exit }` | `StartError::Exited` (exit code, stderr as detail), `StartError::Handshake` (no exit, the error as detail) | Retry, Open diagnostics, Open Setup |
| resume `not_found` | the existing missing-conversation detection on each Harness | New Session, Retry |
| resume `refused` | any other resume failure | Retry, New Session, Open diagnostics |

New Session opens a Session on the same Harness and model in the same Workspace, with the failed prompt in its draft. The old Session stays, readable. Nothing starts a fresh conversation in place of the one that failed to resume (spec 5).

The problem is live state on the Session's summary. It clears when the Harness starts, and a daemon restart clears it: the next send tries again.

### Live status

- **Retrying** comes from Claude's `system/api_retry`, Codex's `error` notification with `willRetry: true`, and Pi's `auto_retry_start`. It holds the attempt, the limit and the time of the next attempt when the Harness gives them, with the last error as detail. It clears on the next output from the model, on a tool call, or at the turn's end.
- **Compacting** comes from Claude's `system/status` with `compacting`, Pi's `compaction_start` and `summarization_retry_scheduled`. It clears on the compaction's end. A failed compaction (Claude's `compact_result: failed`, Pi's `compaction_end` with an `errorMessage`) adds the Compaction failed notice with its detail. A cancelled one adds nothing.
- **Not responding** is the daemon's own: three minutes without any Harness event while a turn runs and no tool call, approval or question is open. It clears on the next event. Ensemblr never acts on it by itself.

### Restart

Restart ends the Harness's process group (ADR 0203), parks the queue as a crash does, and leaves the Session Idle. The next message resumes it. It is a user action, allowed in every mode, AFK included, and it isn't on the agent control table (ADR 0122). A Restart while a turn runs ends that turn as `interrupted`.

### Requests and changes

- A refused model, Thinking level or Permission mode change answers `ChangeRefused` with the setting and the Harness's words. `SessionError::InvalidModel` is a refused model change.
- A control request the Harness didn't answer in time answers `HarnessTimedOut`, not `Internal` or `SessionNotRunning`.
- A send that finds the process gone still answers `SessionNotRunning`, which is now true every time it appears.
- A steer Codex refuses as `activeTurnNotSteerable` goes to the queue with the `SteerQueued` notice, as Pi's refused steer already does.

### Notices

- Compaction failed, with the detail.
- Connector down: a Connector that failed to start or needs sign-in, named, with Open Connectors. The Session says it once, from its first Init with any Connector down (Changed after the phase). Codex's startup failure keeps its error now instead of dropping it.
- Harness warning: a hook that failed or blocked (Claude's `hook_response`, Codex's `hook/completed`), a Pi `extension_error`, a Codex `configWarning` or `deprecationNotice`. Once per source and name per turn. No recovery beyond the detail.

### Rate limit resets

The daemon takes a failure's reset from the window the Harness marked as rejected or exhausted. When it can't tell which window ran out, the row says the limit was hit and shows no countdown. An allowed window's reset never overwrites an exhausted one's.

### Continue at reset

This is the one place Ensemblr sends a message nobody typed (ADR 0211). The daemon owns it.

- It applies only to a Session whose latest turn failed as `RateLimit { resets_at: Some(_) }`, with the reset taken from the rejected window, and that has had no message since. Nothing else arms it.
- AFK arms it: when such a failure lands while AFK is on, and when AFK turns on while such a failure is waiting.
- The user arms it with the row's switch, `ContinueAtReset { on: true }`, which answers the Session's summary. A Session with nothing of the kind waiting answers `NoResetWaiting`. Turning it on over an AFK-armed continue makes it the user's, so AFK turning off no longer disarms it.
- It fires at the reset plus `CONTINUE_MARGIN`, 30 seconds, because resets arrive in whole seconds and the provider's clock isn't the Machine's. A reset already past fires after the margin from now.
- It sends `CONTINUE_MESSAGE`, "Continue", the text the row's Continue button sends today (`ensemblr-app/src/state/chat/composer/send.rs:228`, `words::CONTINUE`). The text moves to `ensemblr-core` so the daemon and the app send the same words; the button's label stays in the app's strings. The message goes through the normal send path: the follow-up rules, the queue, and the check every sent message passes, so Plan Mode's review applies to it as to a typed one.
- The prompt entry records who armed it, and the timeline shows "Sent at the reset" or "Sent by AFK at the reset" under the bubble.
- It fires once and disarms. If the continued turn hits the limit again, AFK arms again for the new failure; a continue the user armed doesn't arm again.
- It disarms when the user turns the switch off, when any message reaches the Session first (typed, queued or from the control layer), when AFK turns off (an AFK-armed one only), and when the Session closes.
- It is live state and isn't logged. A daemon restart drops it and nothing re-arms it on start: the switch shows off, and turning it on or turning AFK on again arms it.
- A send that fails fails as any send does, and nothing retries it.

### The app

- `failures::of` stays the one place request failures become sentences, and the timeline strings stay the one place turn failures do. Each code gets one short phrase that the tooltip, the notification and the row's sentence share.
- New recoveries go in `model/chat/failure.rs`, each a `Recovery` with its id, run through `command::chat::Recover` or the action it names.
- A new command table, `command/failures.rs`, with one line in `command::TABLES`: Restart Agent (enabled while the focused Session's Harness runs). No new global shortcut. In a failure row, Tab moves through the recoveries and the disclosure, and Space opens the disclosure.

## Contract

Part 0 lays these down as written. Every new field has `#[serde(default)]`, so old logs and old frames read, and `PROTOCOL_VERSION` moves.

Core, `apps/ensemblr/crates/ensemblr-core/src/timeline.rs`:

```rust
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "code", rename_all = "snake_case")]
pub enum TurnFailure {
    RateLimit { resets_at: Option<i64> },
    Refusal,
    Crash { exit: Option<i32> },
    Disconnected,
    Billing,
    Interrupted,
    NotSignedIn,
    Other,
    AccountBlocked,
    ProviderUnavailable,
    InvalidRequest,
    ModelUnavailable,
    ContextFull,
    LimitReached { limit: Limit },
    Cancelled { by: CancelledBy },
}

pub enum EntryKind {
    UserPrompt {
        // … the existing fields, then:
        /// Who armed the Continue at reset that sent it; `None` for a message someone sent.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        continued_by: Option<ContinueBy>,
    },
    // …
    Notice {
        notice: SessionNotice,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        detail: Option<FailureDetail>,
    },
    Failure {
        failure: TurnFailure,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        detail: Option<FailureDetail>,
    },
}

pub enum SessionNotice {
    // … the existing codes, then:
    CompactionFailed,
    ConnectorDown { name: String, trouble: ConnectorTrouble },
    HarnessWarning { source: WarningSource, name: Option<String> },
}
```

Core, new `apps/ensemblr/crates/ensemblr-core/src/failure.rs`, re-exported from `lib.rs`:

```rust
/// The most of a failure's detail an entry keeps, in bytes (4 KiB).
pub const DETAIL_MAX: usize = 4 * 1024;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FailureDetail {
    pub source: DetailSource,
    pub text: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub http_status: Option<u16>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub cut: bool,
}

impl FailureDetail {
    /// Trims `text`, strips control sequences, cuts it to `DETAIL_MAX` on a
    /// character boundary and sets `cut` if it did. `None` when nothing is left.
    pub fn new(source: DetailSource, text: &str, http_status: Option<u16>) -> Option<Self>;
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DetailSource { Provider, Harness, Stderr }

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Limit { Output, Turns, Spend, Attempts }

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CancelledBy { Harness, Hook }

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "code", rename_all = "snake_case")]
pub enum StartCause {
    NotSignedIn,
    Directory,
    Program,
    Unready { exit: Option<i32> },
    #[default]
    #[serde(other)]
    Unknown,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ConnectorTrouble { Failed, NeedsSignIn }

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WarningSource { Hook, Extension, Config, Harness }

/// What a failure row's Continue and a Continue at reset send the Session.
pub const CONTINUE_MESSAGE: &str = "Continue";

/// Who armed a Continue at reset.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ContinueBy { User, Afk }
```

Protocol, `apps/ensemblr/crates/ensemblr-protocol/src/failure.rs`:

```rust
pub enum Failure {
    // …
    HarnessStartFailed {
        harness: HarnessId,
        #[serde(default)]
        cause: StartCause,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        detail: Option<FailureDetail>,
    },
    ResumeFailed {
        harness: HarnessId,
        reason: ResumeProblem,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        detail: Option<FailureDetail>,
    },
    /// The Harness refused a change to one of the Session's settings.
    #[error("{} refused the {setting:?} change", harness.word())]
    ChangeRefused {
        harness: HarnessId,
        setting: SessionSetting,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        detail: Option<FailureDetail>,
    },
    /// The Harness didn't answer a control request in time.
    #[error("{} didn't answer in time", harness.word())]
    HarnessTimedOut { harness: HarnessId },
    /// No turn of the Session waits on a rate limit with a known reset.
    #[error("Session {session} has no rate limit with a known reset waiting")]
    NoResetWaiting { session: SessionId },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SessionSetting { Model, ThinkingLevel, PermissionMode }
```

Protocol, `session.rs` and `activity.rs`:

```rust
pub struct SessionSummary {
    // …
    /// Why its Harness didn't start or resume, until it does. Live, not logged.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub problem: Option<SessionProblem>,
    /// The Continue at reset armed on its rate-limited turn. Live, not logged.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub continue_at: Option<ContinueAt>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct ContinueAt {
    /// When it sends, in milliseconds since the Unix epoch: the reset plus the margin.
    pub at: i64,
    pub by: ContinueBy,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SessionProblem {
    pub kind: ProblemKind,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub detail: Option<FailureDetail>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "code", rename_all = "snake_case")]
pub enum ProblemKind {
    StartFailed { cause: StartCause },
    ResumeFailed { reason: ResumeProblem },
}

pub struct SessionActivity {
    // …
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub status: Option<LiveStatus>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "status", rename_all = "snake_case")]
pub enum LiveStatus {
    Retrying {
        attempt: Option<u32>,
        max_attempts: Option<u32>,
        /// Milliseconds since the Unix epoch.
        next_at: Option<i64>,
        detail: Option<FailureDetail>,
    },
    Compacting,
    Unresponsive {
        /// When the Harness last said anything, in milliseconds since the Unix epoch.
        since: i64,
    },
}
```

Protocol, `harness.rs`: `Readiness::ModelsUnreadable`. `request.rs`: `Request::RestartHarness { session: SessionId }` → `Session`, failing with `UnknownSession` or `SessionClosed`; `Request::ContinueAtReset { session: SessionId, on: bool }` → `Session`, failing with `UnknownSession`, `SessionClosed` or, for `on: true`, `NoResetWaiting` (`on: false` with nothing armed answers the summary as it is). Client: `restart_harness(session)` and `continue_at_reset(session, on)`.

Harness-neutral, `crates/ensemblr-harness/src/event.rs` (shared, so Concierge compiles too; Concierge ignores the new events until it adopts them):

```rust
pub enum Event {
    // …
    /// Why the turn is failing, as the driver classified it. Sent before the turn's `Result`.
    Failure(HarnessFailure),
    /// The Harness is retrying a request by itself.
    Retry(Retry),
    /// A compaction started, failed or was cancelled. Success stays the `compact_boundary` system message.
    Compaction(CompactionPhase),
    /// Something the Harness warns about that doesn't fail the turn.
    Warning(HarnessWarning),
}

pub struct HarnessFailure { pub kind: FailureKind, pub text: Option<String>, pub http_status: Option<u16> }

pub enum FailureKind {
    NotSignedIn, AccountBlocked, Billing, RateLimit, ProviderUnavailable, Disconnected,
    InvalidRequest, ModelUnavailable, ContextFull, Limit(LimitKind), Refusal,
    Cancelled { by_hook: bool }, Other,
}

pub enum LimitKind { Output, Turns, Spend, Attempts }

pub struct Retry {
    pub attempt: Option<u32>, pub max_attempts: Option<u32>, pub delay_ms: Option<u64>,
    pub text: Option<String>, pub http_status: Option<u16>,
}

pub enum CompactionPhase { Started, Failed { text: Option<String> }, Cancelled }

pub struct HarnessWarning { pub source: HarnessWarningSource, pub name: Option<String>, pub text: String }

pub enum HarnessWarningSource { Hook, Extension, Config, Harness }
```

`AssistantError` and `TurnResult` stay as they are, so Concierge's reading of them doesn't change. The daemon prefers a turn's `Event::Failure` and falls back to them.

## Parts

Every part that isn't UI is built by a Codex model; every UI part by a Claude model. Part 0 goes first in the root worktree. Then P1 to P6 run side by side in one child worktree, `backend`, each on its own files, while U1 runs in the root worktree; U2, U3 and U4 start once U1 has landed and run side by side. Then the merge back, `just check`, the review loop, `just ui-snapshots`, the design review and the pull request. D, the docs part, is the orchestrator's.

| Part | Owner | Depends on |
| --- | --- | --- |
| P0 contract | Codex | |
| P1 Claude driver | Codex | P0 |
| P2 Codex driver | Codex | P0 |
| P3 Pi driver | Codex | P0 |
| P4 daemon: turns and notices | Codex | P0 |
| P5 daemon: Sessions, status, restart, Continue at reset, Setup | Codex | P0 |
| P6 fake Harness and scripts | Codex | P0 |
| U1 app model, strings, commands | Claude | P0 |
| U2 failure row and notices | Claude | U1 |
| U3 start block, composer strip, status | Claude | U1 |
| U4 marks, notifications, Setup | Claude | U1 |
| D docs | orchestrator | |

### P0 contract (Codex)

Crates `ensemblr-core`, `ensemblr-protocol`, `ensemblr-harness`, `ensemblr-client`. Files: `apps/ensemblr/crates/ensemblr-core/src/{timeline.rs,failure.rs,lib.rs}`, `apps/ensemblr/crates/ensemblr-protocol/src/{failure.rs,session.rs,activity.rs,harness.rs,request.rs,handshake.rs}`, `crates/ensemblr-harness/src/event.rs`, `apps/ensemblr/crates/ensemblr-client/src/`.

- [ ] Add every type in Contract, as written, with doc comments.
- [ ] `FailureDetail::new` with its unit tests: trim, control sequences, the cap on a character boundary, `cut`, empty text.
- [ ] Round-trip tests for each new variant and field, and a read of an old entry, summary and failure without them.
- [ ] Move `PROTOCOL_VERSION`.
- [ ] `Client::restart_harness` and `Client::continue_at_reset`, and daemon stubs that answer `Unsupported`.
- [ ] Move the app's carry-on text to `ensemblr_core::failure::CONTINUE_MESSAGE` and point `send.rs`'s Continue at it; the button label stays `words::CONTINUE`.
- [ ] The smallest edits elsewhere that keep the workspace compiling: `detail: None`, `..` in patterns, and match arms that treat each new code like `Other` until P4 and U1 replace them. No other behaviour changes in the app or the daemon.

### P1 Claude driver (Codex)

Crate `ensemblr-claude`. Files: `crates/ensemblr-claude/src/{incoming.rs,incoming/,session.rs,session/}`, fixtures under `crates/ensemblr-claude/tests/fixtures/`.

- [ ] Map `assistant.error` names to `Event::Failure` by the table, with the synthetic message's text as `text`.
- [ ] Read `result.terminal_reason` (`prompt_too_long`, `image_error`, `hook_stopped`, `stop_hook_prevented`, `malformed_tool_use_exhausted`), `result.subtype` (`error_max_turns`, `error_max_budget_usd`, `error_max_structured_output_retries`) and `api_error_status`, and emit `Event::Failure` before the `Result`. `errors[]` and the result text become `text`.
- [ ] `model_refusal_no_fallback` → `Refusal` with its explanation.
- [ ] `system/api_retry` → `Event::Retry`.
- [ ] `system/status` `compacting` → `Compaction(Started)`; `compact_result: failed` → `Compaction(Failed)` with `compact_error`.
- [ ] A failed or blocking `hook_response` → `Event::Warning` (`Hook`, the hook's name, its stderr).
- [ ] A recorded fixture or a hand-written one per mapping, and a test each.

### P2 Codex driver (Codex)

Crate `ensemblr-codex`. Files: `crates/ensemblr-codex/src/{translate.rs,translate/limits.rs,translate/items.rs,session.rs,wire.rs}`, fixtures under `crates/ensemblr-codex/tests/`.

- [ ] Map every `codexErrorInfo` tag to `Event::Failure` by the table, a nested 401 first. `message` and `additionalDetails` become `text`, `httpStatusCode` the status.
- [ ] `error` with `willRetry: true` → `Event::Retry`; coalesce the final `willRetry: false` with the completion.
- [ ] `ModelProviderError` data (`modelProviderMismatch`, `modelProviderNotConfigured`, `modelProviderPolicyConflict`) on `turn/start` or a setting change → `ModelUnavailable`, or `SessionError::Refused` carrying the message for a setting change.
- [ ] An interrupted turn the daemon didn't ask for → `Cancelled { by_hook: false }`.
- [ ] `activeTurnNotSteerable` on a steer → `SessionError::Refused`, so the daemon queues it.
- [ ] `configWarning`, `deprecationNotice` and a failed `hook/completed` → `Event::Warning`.
- [ ] Keep an MCP server's startup `error` on its Connector status.
- [ ] Mark the rejected rate-limit window so the daemon can pick its reset.
- [ ] Tests from the generated schema's shapes for each.

### P3 Pi driver (Codex)

Crate `ensemblr-pi`. Files: `crates/ensemblr-pi/src/{translate.rs,translate/messages.rs,translate/build.rs,session.rs}`.

- [ ] `auto_retry_start` → `Event::Retry`; `auto_retry_end` with `success: false` → `Event::Failure(ProviderUnavailable)` with `finalError`.
- [ ] `stopReason: length` at settlement → `Limit(Output)`; an `aborted` Ensemblr didn't ask for → `Cancelled { by_hook: false }`, keeping `errorMessage`.
- [ ] A failure after a compaction whose reason was `overflow` → `ContextFull`.
- [ ] `compaction_start` and `summarization_retry_scheduled` → `Compaction(Started)`; `compaction_end` with an `errorMessage` → `Compaction(Failed)`; with `aborted: true` → `Compaction(Cancelled)`.
- [ ] `extension_error` → `Event::Warning` (`Extension`, its path, its error).
- [ ] Keep the provider's text on the existing credentials match, and on every `Other`, including a refused prompt RPC.
- [ ] Tests from Pi 1.5.2's documented shapes for each.

### P4 daemon: turns and notices (Codex)

Crate `ensemblr-daemon`. Files: `apps/ensemblr/crates/ensemblr-daemon/src/sessions/{normalize.rs,normalize/usage.rs}`, new `sessions/normalize/failure.rs`, `sessions/normalize/notices.rs`.

- [ ] Map `FailureKind` to `TurnFailure` one to one, prefer a turn's `Event::Failure` over `AssistantError`, keep today's precedence and the limit-after-work rule.
- [ ] Build each `FailureDetail` through the Workspace's `Redactor`, then `FailureDetail::new`.
- [ ] Take a rate limit's reset from the rejected window only.
- [ ] Add the three notices, with the once-per-source-and-name-per-turn rule and the Connector rule.
- [ ] Tests for every code's mapping, precedence, redaction and the reset rule.

### P5 daemon: Sessions, status, restart, Continue at reset, Setup (Codex)

Crate `ensemblr-daemon`. Files: `apps/ensemblr/crates/ensemblr-daemon/src/sessions/{open.rs,actor.rs,harnesses.rs,harnesses/readiness.rs}`, `sessions/actor/activity/`, and new `sessions/actor/status.rs` and `sessions/actor/continue_at.rs`.

- [ ] Map `StartError` to `StartCause` with its detail, in `HarnessStartFailed` and in `SessionSummary.problem`; give `ResumeFailed` its detail; clear the problem when the Harness starts.
- [ ] `actor.rs` `changed`: `ChangeRefused` with the setting and detail; `SessionError::Timeout` → `HarnessTimedOut` everywhere it surfaces.
- [ ] A crash's detail: the stderr tail the actor already logs.
- [ ] `LiveStatus`: Retrying and Compacting from the new events, Not responding from a three-minute timer that pauses while a tool call, approval or question is open; send it with `SessionChange::Activity`.
- [ ] `RestartHarness`: end the process group, park the queue, Idle, resume on the next message.
- [ ] Re-probe a Harness after `NotSignedIn` or `Crash`, and after a start that fails as `NotSignedIn` or `Program`.
- [ ] `harnesses.rs`: a model list failure other than sign-in → `ModelsUnreadable`.
- [ ] Continue at reset, in a new `sessions/actor/continue_at.rs`: arming by AFK and by `ContinueAtReset`, the `CONTINUE_MARGIN` timer, the send of `CONTINUE_MESSAGE` through the normal send path with `continued_by` on its prompt entry, every disarm rule, and `SessionSummary.continue_at` kept current.
- [ ] Tests for each, including Restart while a turn runs, a status cleared by output, the timer pausing for a long tool call, and for Continue at reset: AFK arming on a failure and on turning on, the user arming and the `NoResetWaiting` refusal, a reset with no rejected window not arming, the send firing once at the margin, each disarm, a second limit re-armed by AFK and not by the user, a Plan Mode review applying to the sent message, and a restart leaving nothing armed.

### P6 fake Harness and scripts (Codex)

Crates `ensemblr-fake-harness`, `ensemblr-daemon` (tests). Files: `crates/ensemblr-fake-harness/src/script.rs`, new scripts under `apps/ensemblr/bench/scripts/errors/`, `apps/ensemblr/crates/ensemblr-daemon/tests/`.

- [ ] New steps: `failure` (kind, text, http status), `retry`, `compaction`, `warning`, and a script header that fails the start with a cause and stderr or fails a resume as not found or refused. `pause` already covers a silent Harness.
- [ ] One script per code, per start cause, per resume problem, and per live status and notice, and a `continue-at-reset` script: a rate limit whose reset is a few seconds away, then an answer on the continued turn.
- [ ] A daemon end-to-end test per script: the entry, the detail, the summary's problem, the status and the request failure each arrive as the Contract says. For `continue-at-reset`, once with AFK on and once with the switch: the summary shows the continue armed, the daemon sends "Continue" after the margin with `continued_by` set, and the turn answers. The actor takes the margin as a parameter, so the test runs with a short one.
- [ ] Add one retrying agent and one failing agent to the bench scenario.

### U1 app model, strings, commands (Claude)

Crate `ensemblr-app`. Files: `apps/ensemblr/crates/ensemblr-app/src/model/chat/failure.rs`, `src/strings/{failures.rs,chat/timeline.rs,chat/tabs.rs,sidebar.rs,setup.rs}`, `src/model/status.rs`, `src/model/workspace_mark.rs`, new `src/command/failures.rs`, the fake daemon's fixtures.

- [ ] `Recovery` gains `SignIn`, `SwitchModel`, `NewSession`, `StatusPage`, `OpenDiagnostics`, `OpenSetup`, `OpenConnectors`, `Restart`, `CopyPath`, `TurnOffPlanMode`, `TurnOffAfk`; `recoveries` and the start-cause and refused-row tables follow Function.
- [ ] One sentence, one next line and one short phrase per code, cause and resume problem; the tooltip, the notification and the row share the phrase. `ChangeRefused` and `HarnessTimedOut` in `failures::of`.
- [ ] `model/status.rs` and `workspace_mark.rs`: a summary with a problem shows Failed; the Workspace tooltip names the Session; the tab tooltip adds when an armed continue sends.
- [ ] The rate-limit row's model: whether the switch shows (a known reset), whether it is on, and its line from `SessionSummary.continue_at`; the words "Continue at reset", "Continues at {time}", "AFK continues at {time}", "Sent at the reset" and "Sent by AFK at the reset".
- [ ] `command/failures.rs` with Restart Agent, one line in `command::TABLES`.
- [ ] The status page addresses per Harness as constants beside the Recovery table, none for Pi.
- [ ] Fake daemon fixtures for every code, cause, status and notice.
- [ ] View-model tests for every table.

### U2 failure row and notices (Claude)

Crate `ensemblr-app`. Files: `src/model/chat/timeline/lines/entries.rs`, `src/ui/chat/timeline/` (the row and notice views), snapshot scenes under `src/ui/snapshots/chat/`.

- [ ] The row: mark, sentence, Details disclosure with `output_box` and the status line, recoveries as buttons with `.tip(..)`, the first primary.
- [ ] `NotSignedIn`: `fix_controls`' Sign-in row in place of the command chip.
- [ ] Status page through the app's open-URL path; Switch model opens the composer's model picker; New Session opens a Session with the prompt in its draft.
- [ ] Notices with a detail get the same disclosure; Connector down gets Open Connectors.
- [ ] Refused rows: Turn Plan Mode off, Turn AFK off, Open Connectors.
- [ ] The rate-limit row's Continue at reset switch, with `.tip(..)`, calling `continue_at_reset` and showing a refusal in the row; its armed line under the countdown; "Sent at the reset" under a prompt bubble with `continued_by`.
- [ ] Scenes: `timeline-failures` extended with every code, `timeline-failures-details` with the disclosure open, `timeline-failure-signing-in`, `timeline-notices-harness`, `timeline-refused-actions`, `timeline-continue-at-reset` (off, armed by the user, armed by AFK, and the sent prompt).

### U3 start block, composer strip, status (Claude)

Crate `ensemblr-app`. Files: new `src/ui/chat/start_problem.rs`, `src/ui/chat/composer/parts.rs`, `src/state/chat/composer/model_pick.rs`, `src/ui/chat/{activity.rs,activity/}` (phase 22's strip), snapshot scenes under `src/ui/snapshots/chat/`.

- [ ] The start block at the timeline's end, and in place of the empty state for a Session with no turns, with its recoveries; Retry with `ensemblr_ui::refresh::Refresh`, spinning while the start runs.
- [ ] The composer strip for `ChangeRefused`, with Pick another model, and the toasts' mode changes moved into it.
- [ ] The status trigger and its popover: countdown in `tnum`, detail in `output_box`, Stop and Restart for Not responding.
- [ ] Scenes: `chat-start-failed` (each cause), `chat-resume-not-found`, `chat-resume-refused`, `composer-change-refused`, `activity-retrying`, `activity-compacting`, `activity-unresponsive`.

### U4 marks, notifications, Setup (Claude)

Crate `ensemblr-app`. Files: `src/app/notify/sessions.rs`, `src/ui/sidebar/footer.rs`, `src/ui/setup.rs`, `src/ui/onboarding/harness.rs`, snapshot scenes under `src/ui/snapshots/`.

- [ ] Notification bodies per code; Not responding notifies once; start problems and live status don't.
- [ ] Setup's `ModelsUnreadable` row with Retry and Details; the onboarding card the same.
- [ ] The footer follows a re-probe at once.
- [ ] Scenes: `tab-marks-failures`, `settings-diagnostics-models-unreadable`, `footer-setup-popover` with a failed Harness.

### D docs (orchestrator)

- [ ] This file, ADR 0211, the README row, `PROGRESS.md`, `ASSUMPTIONS.md`, the Linear sub-issue, and glossary entries for Failure detail and Restart in `apps/ensemblr/GLOSSARY.md`.

## Tests

- Harness drivers: a fixture per mapping in the codes table, per live status source and per warning source, and a Harness frame Ensemblr doesn't know still landing on `Other` with its text.
- Core: `FailureDetail::new`'s cuts; old entries, notices and failures reading without the new fields.
- Protocol and client: the round trip of every new variant, field and request.
- Daemon: every code's mapping and precedence; redaction of a known secret inside a detail; the rejected window's reset; each start cause and resume problem in the request failure and on the summary; the problem clearing on start; `ChangeRefused` and `HarnessTimedOut` where `SessionNotRunning` and `Internal` were; Restart idle and mid-turn; the Not responding timer, its pause and its clearing; the re-probe; `ModelsUnreadable`; the notices' once-per rules; Codex's refused steer queued; Continue at reset's arming, firing, once-only and disarm rules, as listed in P5.
- End to end: one fake Harness script per code, cause, resume problem, status and notice, through the daemon to the client.
- App: view-model tests for recoveries, wording, marks, notifications and the command table; the snapshot scenes below.

## Done when

- A user whose turn fails for any reason in the codes table sees a row that says what happened, shows the Harness's words under Details, and offers the recoveries its row lists. Each recovery works: Sign in signs in without leaving the row, Switch model opens the picker, New Session opens a Session with the prompt, Open status page opens the provider's page.
- A user whose Session can't start or resume sees the start block with its cause, its detail and its recoveries, and New Session works after a missing conversation.
- A Harness retrying by itself shows Retrying with the attempt and a countdown, and nothing stays behind when it succeeds. A silent Harness shows Not responding after three minutes, and Restart brings it back on the next message.
- A turn stopped on a rate limit with a known reset continues by itself once, half a minute after the reset, while AFK is on, and does the same outside AFK when the user turns on Continue at reset. The row says when it will send and who armed it, and sending anything first disarms it.
- A refused model change says why, in the composer strip, with Pick another model.
- Setup shows Models unreadable instead of Ready when the model list fails.
- `just check` passes. `just mac-check` runs from Linux if a Linux machine does the phase; a Mac runs `just check` itself.
- `just bench` stays within every budget with the retrying and failing agents added, written up in [`bench/phase-23.md`](bench/).
- `just ui-snapshots` renders every scene in the U parts at the five sizes, light and dark, on both chromes, and the design review's findings are fixed.
- The sub-issue is In Review with what was done, the bench numbers, the snapshot paths and the assumptions made.
