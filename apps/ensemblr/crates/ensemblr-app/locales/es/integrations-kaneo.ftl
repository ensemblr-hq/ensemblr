# Same as English.
integrations-kaneo-name = Kaneo
# The connect row's name while no account is listed.
integrations-kaneo-not-connected = No hay ninguna cuenta de Kaneo conectada
integrations-kaneo-description = Cada cuenta accede a tus organizaciones y proyectos de Kaneo.
integrations-kaneo-connect = Conectar Kaneo
integrations-kaneo-connect-key = Conectar con clave API
integrations-kaneo-browser = Iniciar sesión en el navegador
integrations-kaneo-address = Dirección de Kaneo
integrations-kaneo-address-help = La dirección donde abres Kaneo. Usa HTTPS, salvo en localhost o bucle local.
integrations-kaneo-api-address = Dirección API (opcional)
integrations-kaneo-key = Clave API
integrations-kaneo-key-help = Crea una clave en Kaneo: Settings → Account → API Keys.
integrations-kaneo-key-required = Introduce una clave API o inicia sesión en el navegador.
integrations-kaneo-connected = Conectado
integrations-kaneo-reconnect = Volver a conectar
integrations-kaneo-reconnect-required = Debes volver a conectar
integrations-kaneo-unreachable = Inaccesible
integrations-kaneo-spec-refused = Especificación rechazada
integrations-kaneo-disconnect = Desconectar
# The question the disconnect dialog asks.
integrations-kaneo-disconnect-title = ¿Desconectar esta cuenta de Kaneo?
integrations-kaneo-disconnect-body = Se eliminarán de este equipo el token y las incidencias en caché.
integrations-kaneo-address-invalid = Introduce una dirección HTTPS válida; HTTP solo en localhost o bucle local.
integrations-kaneo-spec-notice = Falta { $missing } en esta instancia de Kaneo. Compatible desde { $floor }.
integrations-kaneo-unauthorized = Kaneo rechazó la credencial. Vuelve a conectar.
integrations-kaneo-rate-limited = Kaneo limita las solicitudes. Inténtalo más tarde.
integrations-kaneo-sign-in-timed-out = La sesión de Kaneo agotó el tiempo. Reinténtalo.
integrations-kaneo-sign-in-denied = Kaneo denegó el inicio de sesión. Reinténtalo.
integrations-kaneo-sign-in-canceled = Inicio de sesión de Kaneo cancelado.
integrations-kaneo-ports-busy = Los puertos de retorno están ocupados. Cierra otro inicio de sesión y reinténtalo.
integrations-kaneo-asset-host-refused = Kaneo rechazó la dirección del adjunto.
integrations-kaneo-narrowed = No se pudieron leer algunas cuentas de Kaneo. Se muestran incidencias guardadas.
integrations-kaneo-close-out-skipped = No se pudo cerrar la incidencia vinculada de Kaneo.
integrations-kaneo-project-key-ambiguous = La clave coincide con varios proyectos de Kaneo. Indica el id del proyecto de Kaneo.
integrations-kaneo-sync-paused = Sincronización pausada por el límite. Continuará al actualizar.
# Same as English.
integrations-kaneo-account-line = Sesión iniciada como { $user } · { $state }{ $has-refusal ->
        [yes] { " " }· { $refusal }
       *[no] { "" }
    }{ $has-expiry ->
        [yes] { " " }· { $expiry }
       *[no] { "" }
    }
integrations-kaneo-expires = La sesión caduca: { $expiry }
integrations-kaneo-copy-note = La credencial de Kaneo se copia una vez al almacén secreto del entorno seleccionado.

# Same as English.
integrations-kaneo-account-name = { $name } · { $detail }
integrations-kaneo-account-name-both = { $name } · { $authority } · { $person }
# Same as English.
integrations-kaneo-copy-name = Kaneo: { $account }

integrations-kaneo-disconnect-body-fleet = Se eliminarán el token y las incidencias en caché de todos los equipos de tu flota.
