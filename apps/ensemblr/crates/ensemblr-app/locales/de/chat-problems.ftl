## Why a turn failed or a Session didn't start: one short phrase per failure, shared by the row, the tab tooltip and the notification, and the words of Continue at reset.
# The switch on a rate limit's row.
chat-problems-continue-at-reset = Nach Zurücksetzen fortfahren
# Under a prompt the daemon sent at the reset for the user's switch.
chat-problems-sent-at-reset = Beim Zurücksetzen gesendet
# Under a prompt the daemon sent at the reset for AFK.
chat-problems-sent-by-afk = Von AFK beim Zurücksetzen gesendet
# A Session that never answered, in the start block's second sentence. The line under a prompt that wasn't sent while the start block says why.
chat-problems-not-sent-yet = Noch nicht gesendet
chat-problems-never-answered = Sie hat noch nicht geantwortet.
# The disclosure under a failure, a notice and a start block.
# Same as English.
chat-problems-details = Details
# The toggle of a running sign-in's output, apart from the failure's own Details.
chat-problems-sign-in-output = Ausgabe der Anmeldung
# Retry's label, disabled, while the start it began runs.
chat-problems-starting = Startet…
# What a failed turn is, in a few words: "Hit a rate limit". Case: TurnFailure::RateLimit
chat-problems-phrase-hit-a-rate-limit = Ratenlimit erreicht
# What a failed turn is, in a few words: "Hit a rate limit". Case: TurnFailure::Billing
chat-problems-phrase-stopped-on-billing = Wegen Abrechnung gestoppt
# What a failed turn is, in a few words: "Hit a rate limit". Case: TurnFailure::NotSignedIn
chat-problems-phrase-lost-its-sign-in = Anmeldung verloren
# What a failed turn is, in a few words: "Hit a rate limit". Case: TurnFailure::Refusal
chat-problems-phrase-declined = Abgelehnt
# What a failed turn is, in a few words: "Hit a rate limit". Case: TurnFailure::Interrupted
chat-problems-phrase-was-stopped = Gestoppt
# What a failed turn is, in a few words: "Hit a rate limit". Case: TurnFailure::Crash
chat-problems-phrase-crashed = Abgestürzt
# What a failed turn is, in a few words: "Hit a rate limit". Case: TurnFailure::Disconnected
chat-problems-phrase-lost-its-connection = Verbindung verloren
# What a failed turn is, in a few words: "Hit a rate limit". Case: TurnFailure::Other
chat-problems-phrase-failed = Fehlgeschlagen
# What a failed turn is, in a few words: "Hit a rate limit". Case: TurnFailure::AccountBlocked
chat-problems-phrase-account-blocked = Konto gesperrt
# What a failed turn is, in a few words: "Hit a rate limit". Case: TurnFailure::ProviderUnavailable
chat-problems-phrase-provider-unavailable = Anbieter nicht verfügbar
# What a failed turn is, in a few words: "Hit a rate limit". Case: TurnFailure::InvalidRequest
chat-problems-phrase-request-rejected = Anfrage abgelehnt
# What a failed turn is, in a few words: "Hit a rate limit". Case: TurnFailure::ModelUnavailable
chat-problems-phrase-model-unavailable = Modell nicht verfügbar
# What a failed turn is, in a few words: "Hit a rate limit". Case: TurnFailure::ContextFull
chat-problems-phrase-ran-out-of-context = Kontext erschöpft
# What a turn that hit `limit` is, in a few words. Case: Limit::Output
chat-problems-limit-phrase-hit-its-output-limit = Ausgabelimit erreicht
# What a turn that hit `limit` is, in a few words. Case: Limit::Turns
chat-problems-limit-phrase-hit-its-turn-limit = Turn-Limit erreicht
# What a turn that hit `limit` is, in a few words. Case: Limit::Spend
chat-problems-limit-phrase-hit-its-spend-limit = Ausgabenlimit erreicht
# What a turn that hit `limit` is, in a few words. Case: Limit::Attempts
chat-problems-limit-phrase-ran-out-of-attempts = Versuche aufgebraucht
# What a turn cancelled `by` someone is, in a few words. Case: CancelledBy::Harness
chat-problems-cancelled-phrase-was-cancelled = Abgebrochen
# What a turn cancelled `by` someone is, in a few words. Case: CancelledBy::Hook
chat-problems-cancelled-phrase-stopped-by-a-hook = Von einem Hook gestoppt
# What a mark says for a failed turn, in its tooltip and to a screen reader. Case: TurnFailure::RateLimit
chat-problems-mark-failed-rate-limited = Fehlgeschlagen: Ratenlimit
# What a mark says for a failed turn, in its tooltip and to a screen reader. Case: TurnFailure::Refusal
chat-problems-mark-failed-the-model-refused = Fehlgeschlagen: Modell hat abgelehnt
# What a mark says for a failed turn, in its tooltip and to a screen reader. Case: TurnFailure::Crash
chat-problems-mark-failed-the-agent-crashed = Fehlgeschlagen: Agent abgestürzt
# What a mark says for a failed turn, in its tooltip and to a screen reader. Case: TurnFailure::Disconnected
chat-problems-mark-failed-lost-its-connection = Fehlgeschlagen: Verbindung verloren
# What a mark says for a failed turn, in its tooltip and to a screen reader. Case: TurnFailure::Billing
chat-problems-mark-failed-billing = Fehlgeschlagen: Abrechnung
# What a mark says for a failed turn, in its tooltip and to a screen reader. Case: TurnFailure::Interrupted
chat-problems-mark-stopped = Gestoppt
# What a mark says for a failed turn, in its tooltip and to a screen reader. Case: TurnFailure::NotSignedIn
chat-problems-mark-failed-not-signed-in = Fehlgeschlagen: nicht angemeldet
# What a mark says for a failed turn, in its tooltip and to a screen reader. Case: TurnFailure::Other
chat-problems-mark-failed = Fehlgeschlagen
# What a mark says for a failed turn, in its tooltip and to a screen reader. Case: TurnFailure::AccountBlocked
chat-problems-mark-failed-account-blocked = Fehlgeschlagen: Konto gesperrt
# What a mark says for a failed turn, in its tooltip and to a screen reader. Case: TurnFailure::ProviderUnavailable
chat-problems-mark-failed-provider-unavailable = Fehlgeschlagen: Anbieter nicht verfügbar
# What a mark says for a failed turn, in its tooltip and to a screen reader. Case: TurnFailure::InvalidRequest
chat-problems-mark-failed-request-rejected = Fehlgeschlagen: Anfrage abgelehnt
# What a mark says for a failed turn, in its tooltip and to a screen reader. Case: TurnFailure::ModelUnavailable
chat-problems-mark-failed-model-unavailable = Fehlgeschlagen: Modell nicht verfügbar
# What a mark says for a failed turn, in its tooltip and to a screen reader. Case: TurnFailure::ContextFull
chat-problems-mark-failed-out-of-context = Fehlgeschlagen: Kontext erschöpft
# What a mark says for a failed turn, in its tooltip and to a screen reader. Case: TurnFailure::LimitReached
chat-problems-mark-failed-hit-a-limit = Fehlgeschlagen: Limit erreicht
# What a mark says for a failed turn, in its tooltip and to a screen reader. Case: TurnFailure::Cancelled
chat-problems-mark-failed-cancelled = Fehlgeschlagen: abgebrochen
# What a Session whose Harness didn't start or resume is, in a few words. Case: StartCause::NotSignedIn
chat-problems-problem-phrase-lost-its-sign-in = Anmeldung verloren
# What a Session whose Harness didn't start or resume is, in a few words. Case: StartCause::Directory
chat-problems-problem-phrase-can-t-open-its = Ordner nicht zu öffnen
# What a Session whose Harness didn't start or resume is, in a few words. Case: StartCause::Program
chat-problems-problem-phrase-can-t-run-its = Agent nicht startbar
# What a Session whose Harness didn't start or resume is, in a few words. Case: StartCause::Unready  | StartCause::Unknown
chat-problems-problem-phrase-didn-t-start = Nicht gestartet
# What a Session whose Harness didn't start or resume is, in a few words. Case: ResumeProblem::NotFound
chat-problems-problem-phrase-lost-its-conversation = Unterhaltung verloren
# What a Session whose Harness didn't start or resume is, in a few words. Case: ResumeProblem::Refused
chat-problems-problem-phrase-couldn-t-resume = Fortsetzen nicht möglich
# What a mark says for a Session that didn't start or resume. Case: StartCause::NotSignedIn
chat-problems-problem-mark-failed-not-signed-in = Fehlgeschlagen: nicht angemeldet
# What a mark says for a Session that didn't start or resume. Case: StartCause::Directory
chat-problems-problem-mark-failed-can-t-open = Fehlgeschlagen: Ordner nicht zu öffnen
# What a mark says for a Session that didn't start or resume. Case: StartCause::Program
chat-problems-problem-mark-failed-can-t-run = Fehlgeschlagen: Agent nicht startbar
# What a mark says for a Session that didn't start or resume. Case: StartCause::Unready  | StartCause::Unknown
chat-problems-problem-mark-failed-didn-t-start = Fehlgeschlagen: nicht gestartet
# What a mark says for a Session that didn't start or resume. Case: ResumeProblem::NotFound
chat-problems-problem-mark-failed-lost-its-conversation = Fehlgeschlagen: Unterhaltung verloren
# What a mark says for a Session that didn't start or resume. Case: ResumeProblem::Refused
chat-problems-problem-mark-failed-couldn-t-resume = Fehlgeschlagen: Fortsetzen nicht möglich
# The line under the start block's sentence: what to do about it. Case: StartCause::NotSignedIn, _)
chat-problems-start-next-sign-in-then-send = Melden Sie sich an und senden Sie dann erneut.
# The line under the start block's sentence: what to do about it. Case: StartCause::Directory, true)
chat-problems-start-next-check-the-folder-exists = Prüfen Sie, ob der Ordner existiert und Ensemblr ihn lesen kann, und versuchen Sie es dann erneut.
# The line under the start block's sentence: what to do about it. Case: StartCause::Directory, false)
chat-problems-start-next-check-the-folder-exists-2 = Prüfen Sie, ob der Ordner existiert und Ensemblr ihn lesen kann, und senden Sie dann eine Nachricht.
# The line under the start block's sentence: what to do about it. Case: StartCause::Program, true)
chat-problems-start-next-install-or-fix-it = Installieren oder reparieren Sie den Agenten in der Einrichtung und versuchen Sie es dann erneut.
# The line under the start block's sentence: what to do about it. Case: StartCause::Program, false)
chat-problems-start-next-install-or-fix-it-2 = Installieren oder reparieren Sie den Agenten in der Einrichtung und senden Sie dann eine Nachricht.
# The line under the start block's sentence: what to do about it. Case: StartCause::Unready  | StartCause::Unknown, true)
chat-problems-start-next-retry-or-check-diagnostics = Versuchen Sie es erneut oder sehen Sie in der Diagnose nach, was er gemeldet hat.
# The line under the start block's sentence: what to do about it. Case: StartCause::Unready  | StartCause::Unknown, false)
chat-problems-start-next-sending-a-message-starts = Eine Nachricht startet ihn erneut. Die Diagnose zeigt, was er gemeldet hat.
# The line under the start block's sentence: what to do about it. Case: ResumeProblem::NotFound
chat-problems-start-next-its-saved-conversation-is = Die gespeicherte Unterhaltung ist weg. Dieses Protokoll bleibt hier lesbar; eine neue Sitzung ist eine eigene Unterhaltung, Ihre Nachricht liegt in ihrem Entwurf.
# The line under the start block's sentence: what to do about it. Case: ResumeProblem::Refused
chat-problems-start-next-retry-or-start-a = Versuchen Sie es erneut oder starten Sie eine neue Sitzung mit Ihrer Nachricht.
# The line under the start block's sentence: what to do about it. Case: ResumeProblem::NotFound
chat-problems-start-next-its-saved-conversation-is-2 = Die gespeicherte Unterhaltung ist weg. Dieses Protokoll bleibt hier lesbar; eine neue Sitzung ist eine eigene Unterhaltung.
# The line under the start block's sentence: what to do about it. Case: ResumeProblem::Refused
chat-problems-start-next-sending-a-message-tries = Eine Nachricht versucht es erneut, oder starten Sie eine neue Sitzung.
# The start block's first sentence. $agent is the Harness's name.
chat-problems-start-not-signed-in = { $agent } ist nicht angemeldet.
chat-problems-start-directory = { $agent } kann den Ordner dieses Chats nicht nutzen.
chat-problems-start-program = { $agent } läuft auf diesem Computer nicht.
# $status is the exit status it ended with.
chat-problems-start-exited = { $agent } wurde beim Start mit Status { $status } beendet.
chat-problems-start-unknown = { $agent } wurde nicht gestartet.
chat-problems-resume-not-found = { $agent } hat diese Unterhaltung nicht mehr.
chat-problems-resume-refused = { $agent } wollte diese Unterhaltung nicht fortsetzen.
# The tail of a rate limit's countdown line while a Continue at reset is armed. $time is a clock time.
chat-problems-continues-at = weiter um { $time }
# The same line when AFK armed it.
chat-problems-afk-continues-at = AFK macht weiter um { $time }
# A tooltip's addition while a Continue at reset is armed.
chat-problems-tooltip-continues = weiter um { $time }
# The HTTP status line under a failure's detail. $status is the code.
# Same as English.
chat-problems-http-status = HTTP { $status }
# The start block's second sentence. $ago is how long ago, such as "4 min ago".
chat-problems-last-answered = Sie hat zuletzt { $ago } geantwortet.
