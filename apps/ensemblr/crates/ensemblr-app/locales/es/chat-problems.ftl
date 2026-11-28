## Why a turn failed or a Session didn't start: one short phrase per failure, shared by the row, the tab tooltip and the notification, and the words of Continue at reset.

# The switch on a rate limit's row.
chat-problems-continue-at-reset = Continuar al renovarse el límite

# Under a prompt the daemon sent at the reset for the user's switch.
chat-problems-sent-at-reset = Enviado al renovarse el límite

# Under a prompt the daemon sent at the reset for AFK.
chat-problems-sent-by-afk = Enviado por AFK al renovarse el límite

# A Session that never answered, in the start block's second sentence. The line under a prompt that wasn't sent while the start block says why.
chat-problems-not-sent-yet = Aún no se envió

chat-problems-never-answered = Aún no ha respondido.

# The disclosure under a failure, a notice and a start block.
chat-problems-details = Detalles

# The toggle of a running sign-in's output, apart from the failure's own Details.
chat-problems-sign-in-output = Salida del inicio de sesión

# Retry's label, disabled, while the start it began runs.
chat-problems-starting = Iniciando…

# What a failed turn is, in a few words: "Hit a rate limit". Case: TurnFailure::RateLimit
chat-problems-phrase-hit-a-rate-limit = Alcanzó el límite de solicitudes

# What a failed turn is, in a few words: "Hit a rate limit". Case: TurnFailure::Billing
chat-problems-phrase-stopped-on-billing = Se detuvo por un problema de facturación

# What a failed turn is, in a few words: "Hit a rate limit". Case: TurnFailure::NotSignedIn
chat-problems-phrase-lost-its-sign-in = Perdió el inicio de sesión

# What a failed turn is, in a few words: "Hit a rate limit". Case: TurnFailure::Refusal
chat-problems-phrase-declined = Rechazó la solicitud

# What a failed turn is, in a few words: "Hit a rate limit". Case: TurnFailure::Interrupted
chat-problems-phrase-was-stopped = Se detuvo

# What a failed turn is, in a few words: "Hit a rate limit". Case: TurnFailure::Crash
chat-problems-phrase-crashed = Terminó de forma inesperada

# What a failed turn is, in a few words: "Hit a rate limit". Case: TurnFailure::Disconnected
chat-problems-phrase-lost-its-connection = Perdió la conexión

# What a failed turn is, in a few words: "Hit a rate limit". Case: TurnFailure::Other
chat-problems-phrase-failed = Falló

# What a failed turn is, in a few words: "Hit a rate limit". Case: TurnFailure::AccountBlocked
chat-problems-phrase-account-blocked = Cuenta bloqueada

# What a failed turn is, in a few words: "Hit a rate limit". Case: TurnFailure::ProviderUnavailable
chat-problems-phrase-provider-unavailable = Proveedor no disponible

# What a failed turn is, in a few words: "Hit a rate limit". Case: TurnFailure::InvalidRequest
chat-problems-phrase-request-rejected = Solicitud rechazada

# What a failed turn is, in a few words: "Hit a rate limit". Case: TurnFailure::ModelUnavailable
chat-problems-phrase-model-unavailable = Modelo no disponible

# What a failed turn is, in a few words: "Hit a rate limit". Case: TurnFailure::ContextFull
chat-problems-phrase-ran-out-of-context = Se agotó el contexto

# What a turn that hit `limit` is, in a few words. Case: Limit::Output
chat-problems-limit-phrase-hit-its-output-limit = Alcanzó el límite de salida

# What a turn that hit `limit` is, in a few words. Case: Limit::Turns
chat-problems-limit-phrase-hit-its-turn-limit = Alcanzó el límite de turnos

# What a turn that hit `limit` is, in a few words. Case: Limit::Spend
chat-problems-limit-phrase-hit-its-spend-limit = Alcanzó el límite de gasto

# What a turn that hit `limit` is, in a few words. Case: Limit::Attempts
chat-problems-limit-phrase-ran-out-of-attempts = Agotó los intentos

# What a turn cancelled `by` someone is, in a few words. Case: CancelledBy::Harness
chat-problems-cancelled-phrase-was-cancelled = Se canceló

# What a turn cancelled `by` someone is, in a few words. Case: CancelledBy::Hook
chat-problems-cancelled-phrase-stopped-by-a-hook = Un hook lo detuvo

# What a mark says for a failed turn, in its tooltip and to a screen reader. Case: TurnFailure::RateLimit
chat-problems-mark-failed-rate-limited = Falló: límite de solicitudes

# What a mark says for a failed turn, in its tooltip and to a screen reader. Case: TurnFailure::Refusal
chat-problems-mark-failed-the-model-refused = Falló: el modelo rechazó la solicitud

# What a mark says for a failed turn, in its tooltip and to a screen reader. Case: TurnFailure::Crash
chat-problems-mark-failed-the-agent-crashed = Falló: el agente terminó de forma inesperada

# What a mark says for a failed turn, in its tooltip and to a screen reader. Case: TurnFailure::Disconnected
chat-problems-mark-failed-lost-its-connection = Falló: se perdió la conexión

# What a mark says for a failed turn, in its tooltip and to a screen reader. Case: TurnFailure::Billing
chat-problems-mark-failed-billing = Falló: problema de facturación

# What a mark says for a failed turn, in its tooltip and to a screen reader. Case: TurnFailure::Interrupted
chat-problems-mark-stopped = Detenido

# What a mark says for a failed turn, in its tooltip and to a screen reader. Case: TurnFailure::NotSignedIn
chat-problems-mark-failed-not-signed-in = Falló: falta iniciar sesión

# What a mark says for a failed turn, in its tooltip and to a screen reader. Case: TurnFailure::Other
chat-problems-mark-failed = Falló

# What a mark says for a failed turn, in its tooltip and to a screen reader. Case: TurnFailure::AccountBlocked
chat-problems-mark-failed-account-blocked = Falló: cuenta bloqueada

# What a mark says for a failed turn, in its tooltip and to a screen reader. Case: TurnFailure::ProviderUnavailable
chat-problems-mark-failed-provider-unavailable = Falló: proveedor no disponible

# What a mark says for a failed turn, in its tooltip and to a screen reader. Case: TurnFailure::InvalidRequest
chat-problems-mark-failed-request-rejected = Falló: solicitud rechazada

# What a mark says for a failed turn, in its tooltip and to a screen reader. Case: TurnFailure::ModelUnavailable
chat-problems-mark-failed-model-unavailable = Falló: modelo no disponible

# What a mark says for a failed turn, in its tooltip and to a screen reader. Case: TurnFailure::ContextFull
chat-problems-mark-failed-out-of-context = Falló: se agotó el contexto

# What a mark says for a failed turn, in its tooltip and to a screen reader. Case: TurnFailure::LimitReached
chat-problems-mark-failed-hit-a-limit = Falló: alcanzó un límite

# What a mark says for a failed turn, in its tooltip and to a screen reader. Case: TurnFailure::Cancelled
chat-problems-mark-failed-cancelled = Falló: se canceló

# What a Session whose Harness didn't start or resume is, in a few words. Case: StartCause::NotSignedIn
chat-problems-problem-phrase-lost-its-sign-in = Perdió el inicio de sesión

# What a Session whose Harness didn't start or resume is, in a few words. Case: StartCause::Directory
chat-problems-problem-phrase-can-t-open-its = No puede abrir su carpeta

# What a Session whose Harness didn't start or resume is, in a few words. Case: StartCause::Program
chat-problems-problem-phrase-can-t-run-its = No puede ejecutar su agente

# What a Session whose Harness didn't start or resume is, in a few words. Case: StartCause::Unready  | StartCause::Unknown
chat-problems-problem-phrase-didn-t-start = No se inició

# What a Session whose Harness didn't start or resume is, in a few words. Case: ResumeProblem::NotFound
chat-problems-problem-phrase-lost-its-conversation = Perdió la conversación

# What a Session whose Harness didn't start or resume is, in a few words. Case: ResumeProblem::Refused
chat-problems-problem-phrase-couldn-t-resume = No pudo reanudar la conversación

# What a mark says for a Session that didn't start or resume. Case: StartCause::NotSignedIn
chat-problems-problem-mark-failed-not-signed-in = Falló: falta iniciar sesión

# What a mark says for a Session that didn't start or resume. Case: StartCause::Directory
chat-problems-problem-mark-failed-can-t-open = Falló: no puede abrir su carpeta

# What a mark says for a Session that didn't start or resume. Case: StartCause::Program
chat-problems-problem-mark-failed-can-t-run = Falló: no puede ejecutar su agente

# What a mark says for a Session that didn't start or resume. Case: StartCause::Unready  | StartCause::Unknown
chat-problems-problem-mark-failed-didn-t-start = Falló: no se inició

# What a mark says for a Session that didn't start or resume. Case: ResumeProblem::NotFound
chat-problems-problem-mark-failed-lost-its-conversation = Falló: perdió la conversación

# What a mark says for a Session that didn't start or resume. Case: ResumeProblem::Refused
chat-problems-problem-mark-failed-couldn-t-resume = Falló: no pudo reanudar la conversación

# The line under the start block's sentence: what to do about it. Case: StartCause::NotSignedIn, _)
chat-problems-start-next-sign-in-then-send = Inicia sesión y vuelve a enviar el mensaje.

# The line under the start block's sentence: what to do about it. Case: StartCause::Directory, true)
chat-problems-start-next-check-the-folder-exists = Comprueba que la carpeta exista y Ensemblr pueda leerla. Luego vuelve a intentarlo.

# The line under the start block's sentence: what to do about it. Case: StartCause::Directory, false)
chat-problems-start-next-check-the-folder-exists-2 = Comprueba que la carpeta exista y Ensemblr pueda leerla. Luego envía un mensaje.

# The line under the start block's sentence: what to do about it. Case: StartCause::Program, true)
chat-problems-start-next-install-or-fix-it = Instala el programa o soluciona el problema en «Configuración inicial» y vuelve a intentarlo.

# The line under the start block's sentence: what to do about it. Case: StartCause::Program, false)
chat-problems-start-next-install-or-fix-it-2 = Instala el programa o soluciona el problema en «Configuración inicial». Luego envía un mensaje.

# The line under the start block's sentence: what to do about it. Case: StartCause::Unready  | StartCause::Unknown, true)
chat-problems-start-next-retry-or-check-diagnostics = Vuelve a intentarlo o consulta el mensaje del programa en Diagnóstico.

# The line under the start block's sentence: what to do about it. Case: StartCause::Unready  | StartCause::Unknown, false)
chat-problems-start-next-sending-a-message-starts = Envía un mensaje para volver a iniciarlo. Puedes consultar lo que informó en Diagnóstico.

# The line under the start block's sentence: what to do about it. Case: ResumeProblem::NotFound
chat-problems-start-next-its-saved-conversation-is = La conversación guardada ya no está disponible. El historial sigue aquí. Si abres una sesión nueva, el mensaje quedará como borrador en otra conversación.

# The line under the start block's sentence: what to do about it. Case: ResumeProblem::Refused
chat-problems-start-next-retry-or-start-a = Vuelve a intentarlo o inicia una sesión nueva con tu mensaje.

# The line under the start block's sentence: what to do about it. Case: ResumeProblem::NotFound
chat-problems-start-next-its-saved-conversation-is-2 = La conversación guardada ya no está disponible. El historial sigue aquí. Una sesión nueva abre otra conversación.

# The line under the start block's sentence: what to do about it. Case: ResumeProblem::Refused
chat-problems-start-next-sending-a-message-tries = Envía un mensaje para reintentar o inicia una sesión nueva.


# The start block's first sentence. $agent is the Harness's name.
chat-problems-start-not-signed-in = { $agent } no ha iniciado sesión.
chat-problems-start-directory = { $agent } no puede usar la carpeta de este chat.
chat-problems-start-program = { $agent } no se puede ejecutar en este equipo.
# $status is the exit status it ended with.
chat-problems-start-exited = { $agent } terminó con el estado { $status } durante el inicio.
chat-problems-start-unknown = { $agent } no se inició.
chat-problems-resume-not-found = { $agent } ya no tiene esta conversación.
chat-problems-resume-refused = { $agent } rechazó reanudar esta conversación.

# The tail of a rate limit's countdown line while a Continue at reset is armed. $time is a clock time.
chat-problems-continues-at = continúa a las { $time }
# The same line when AFK armed it.
chat-problems-afk-continues-at = AFK continúa a las { $time }
# A tooltip's addition while a Continue at reset is armed.
chat-problems-tooltip-continues = continúa a las { $time }
# The HTTP status line under a failure's detail. $status is the code.
# Same as English.
chat-problems-http-status = HTTP { $status }
# The start block's second sentence. $ago is how long ago, such as "4 min ago".
chat-problems-last-answered = Última respuesta: { $ago }.
