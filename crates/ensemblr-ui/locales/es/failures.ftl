## What both apps say when a turn or an agent failed (ADR 0211, 0327).

ui-failure-rate-limit = { $agent } alcanzó el límite de solicitudes de su plan.
ui-failure-billing = La cuenta del proveedor de { $agent } no puede pagar este turno.
ui-failure-refusal = El modelo de { $agent } se negó a responder.
ui-failure-crash-status = { $agent } se detuvo. Su proceso terminó con el estado { $status }.
ui-failure-crash-killed = { $agent } se detuvo porque se forzó el cierre de su proceso.
ui-failure-disconnected = { $agent } perdió la conexión con el proveedor.
ui-failure-not-signed-in = { $agent } no ha iniciado sesión o su sesión caducó.
ui-failure-other = { $agent } se detuvo por un error.
ui-failure-account-blocked = El proveedor de { $agent } bloqueó esta cuenta.
ui-failure-provider-unavailable = El proveedor de { $agent } no está disponible.
ui-failure-invalid-request = El proveedor de { $agent } rechazó la solicitud.
ui-failure-model-unavailable = El modelo de { $agent } no está disponible para esta cuenta.
ui-failure-context-full = La conversación ya no cabe en la ventana de contexto de { $agent }.
ui-failure-limit-output = { $agent } alcanzó el límite de salida del modelo para este turno.
ui-failure-limit-turns = { $agent } alcanzó su límite de turnos.
ui-failure-limit-spend = { $agent } alcanzó su límite de gasto para este turno.
ui-failure-limit-attempts = { $agent } agotó sus intentos.
ui-failure-cancelled-harness = { $agent } canceló el turno.
ui-failure-cancelled-hook = Un hook detuvo a { $agent }.

ui-failure-agent-next-sign-in = Inicia sesión y vuelve a pedir este trabajo.
ui-failure-agent-next-pi = Ejecuta pi en una terminal, escribe /login y vuelve a pedir este trabajo.
ui-failure-agent-next-plan = Consulta el plan y la facturación y vuelve a pedir este trabajo.
ui-failure-agent-next-wait = Espera un momento y vuelve a pedir este trabajo.
ui-failure-agent-next-model = Vuelve a pedir este trabajo con otro modelo.
ui-failure-agent-next-again = Puedes volver a pedir este trabajo.

ui-failure-sign-in = Iniciar sesión
ui-failure-switch-model = Cambiar modelo
ui-failure-open-status-page = Abrir página de estado
ui-failure-open-diagnostics = Abrir diagnóstico

ui-failure-details = Detalles
# Same as English.
ui-failure-http-status = HTTP { $status }
