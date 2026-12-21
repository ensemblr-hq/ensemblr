## The keyring's, Machine Identities' and Secret rows' words.

# The Secrets pane's line while the computer that holds its Project isn't connected, so nothing it asks can be read or saved.
integrations-secrets-not-connected = El equipo que aloja este proyecto está desconectado. Sus secretos no se pueden leer ni guardar.
# Why one Machine Identity's projects are missing from a merged picker. Case: auth-failed.
integrations-secrets-narrowed-auth-failed = No se pudieron listar los proyectos de Infisical de { $label } porque se rechazaron sus credenciales de cliente.
# Why one Machine Identity's projects are missing from a merged picker. Case: unreachable.
integrations-secrets-narrowed-unreachable = No se pudieron listar los proyectos de Infisical de { $label } porque no se pudo conectar con su instancia.
# Why one Machine Identity's projects are missing from a merged picker. Case: keyring-unavailable.
integrations-secrets-narrowed-keyring-unavailable = No se pudieron listar los proyectos de Infisical de { $label } porque no se pudo leer su secreto de cliente del llavero.
# Why one Machine Identity's projects are missing from a merged picker. Case: secret-missing.
integrations-secrets-narrowed-secret-missing = No se pudieron listar los proyectos de Infisical de { $label } porque su secreto de cliente no está en el llavero.
# What `failure` says. Case: keyring-unavailable.
integrations-secrets-failure-keyring-unavailable = No hay un llavero disponible. Elige el almacenamiento en archivo cifrado antes de guardar un secreto.
# What `failure` says. Case: infisical-insecure-url.
integrations-secrets-failure-infisical-insecure-url = Usa HTTPS para Infisical, salvo si la instancia está en este equipo.
# What `failure` says. Case: infisical-auth-failed.
integrations-secrets-failure-infisical-auth-failed = Infisical rechazó ese ID y ese secreto de cliente.
# What `failure` says. Case: infisical-unreachable.
integrations-secrets-failure-infisical-unreachable = No se pudo conectar con Infisical.
# What `failure` says. Case: unknown-infisical-account.
integrations-secrets-failure-unknown-infisical-account = Esa identidad de equipo ya no está en este equipo.
# What `failure` says. Case: infisical-no-account.
integrations-secrets-failure-infisical-no-account = Ninguna identidad de equipo tiene acceso a la instancia de Infisical vinculada.
# What `failure` says. Case: infisical-ambiguous-account.
integrations-secrets-failure-infisical-ambiguous-account = Elige la identidad de equipo para resolver este vínculo de secretos.
# What `failure` says. Case: invalid-env-name.
integrations-secrets-failure-invalid-env-name = Usa un nombre de variable de entorno como API_KEY. Los nombres que empiezan por ENSEMBLR_ están reservados.
# What `notice` says. Case: infisical-fallback-used.
integrations-secrets-notice-infisical-fallback-used = Infisical no respondió, así que este inicio usó los últimos valores que había devuelto.
# What `notice` says. Case: infisical-unavailable.
integrations-secrets-notice-infisical-unavailable = Infisical no respondió. El proceso se inició sin sus variables.
# What `notice` says. Case: infisical-no-account-for-link.
integrations-secrets-notice-infisical-no-account-for-link = Este equipo no tiene ninguna identidad de equipo que coincida con el vínculo de secretos.
# What `notice` says. Case: weak-secret-store-in-use.
integrations-secrets-notice-weak-secret-store-in-use = Los secretos están en un archivo cifrado y la clave está junto a él. Esta opción ofrece menos protección que el llavero del sistema.
# A Secrets notice's fix, where a Workspace shows it.
integrations-secrets-open-secrets = Abrir la configuración de secretos
# The tooltip of a Workspace's Secrets notice's ×.
integrations-secrets-hide-notice = Ocultar en este espacio de trabajo hasta que Ensemblr se reinicie
# The Project's link that no Machine Identity here can read.
integrations-secrets-no-identity = Ninguna identidad de este equipo puede leer el vínculo. Los procesos se iniciarán sin sus secretos.
# Keyring.
integrations-secrets-keyring = Almacenamiento de secretos
# Keyring line.
integrations-secrets-keyring-line = Dónde guarda este equipo las credenciales y los secretos.
# The same inside a Fleet: it stands above the three account lists.
integrations-secrets-keyring-line-fleet = Dónde guarda este equipo las credenciales y los secretos. Las cuentas de Linear, Kaneo e Infisical se comparten con todos los equipos de tu flota.
# The store's row in its card: where they are kept now.
integrations-secrets-stored-in = Guardado en
# System keyring.
integrations-secrets-system-keyring = Llavero del sistema
# Weak file.
integrations-secrets-weak-file = Archivo cifrado (menos seguro)
# Memory.
integrations-secrets-memory = Solo en memoria
# Unavailable.
integrations-secrets-unavailable = No disponible
# Accept weak.
integrations-secrets-accept-weak = Usar archivo cifrado
# Confirm weak.
integrations-secrets-confirm-weak = Usar archivo cifrado
# Weak question.
integrations-secrets-weak-question = ¿Guardar los secretos en un archivo cifrado?
# Weak warning.
integrations-secrets-weak-warning = La clave se guarda junto al archivo cifrado. Cualquiera que pueda leer ambos archivos puede recuperar los secretos.
# Identities.
# Same as English.
integrations-secrets-identities = Infisical
# Identities line.
integrations-secrets-identities-line = Cada identidad solo puede leer los proyectos de Infisical para los que tiene autorización.
# Add identity.
integrations-secrets-add-identity = Agregar identidad de equipo
# Recheck.
integrations-secrets-recheck = Volver a comprobar
# Remove.
integrations-secrets-remove = Quitar
# Remove line.
integrations-secrets-remove-line = Los proyectos que usan esta identidad dejarán de recibir sus secretos hasta que vuelvas a agregarla.
# The question before removing a Machine Identity.
integrations-secrets-remove-question = ¿Quitar { $label }?
# Connected.
integrations-secrets-connected = Conectada
# Auth failed.
integrations-secrets-auth-failed = Credenciales de cliente rechazadas
# Unreachable.
integrations-secrets-unreachable = Instancia inaccesible
# Keyring unavailable.
integrations-secrets-keyring-unavailable = El llavero no está disponible y no se pudo leer el secreto de cliente
# Secret missing.
integrations-secrets-secret-missing = Falta el secreto de cliente. Vuelve a agregar la identidad de equipo.
# Label.
integrations-secrets-label = Nombre
# Site.
integrations-secrets-site = Instancia
# The hint under the instance field. $us and $eu are the two cloud addresses.
integrations-secrets-site-hint = EE. UU.: { $us } · UE: { $eu }
# Client id.
integrations-secrets-client-id = ID de cliente
# Client secret.
integrations-secrets-client-secret = Secreto de cliente
# The fields' placeholders: an example where a label would only repeat.
integrations-secrets-label-placeholder = Por ejemplo, producción
# Client id placeholder.
integrations-secrets-client-id-placeholder = Del apartado Universal Auth de la identidad
# Add.
integrations-secrets-add = Agregar
# Cancel.
integrations-secrets-cancel = Cancelar
# Repo link.
integrations-secrets-repo-link = Vínculo de secretos
# Repo link line.
integrations-secrets-repo-link-line = Un vínculo indica el proyecto, el entorno y la ruta en Infisical. Los valores solo se consultan al iniciar una terminal o un script.
# Secret rows.
integrations-secrets-secret-rows = Entradas de secretos
# Secret rows line.
integrations-secrets-secret-rows-line = Los valores son de solo escritura. Ensemblr muestra los nombres y los campos para reemplazar los valores guardados, que permanecen ocultos.
# Value.
integrations-secrets-value = Nuevo valor
# Delete.
integrations-secrets-delete = Eliminar
# Delete line.
integrations-secrets-delete-line = El valor se elimina de este equipo de forma permanente.
# The question before deleting a secret.
integrations-secrets-delete-question = ¿Eliminar { $name }?
# No link.
integrations-secrets-no-link = Este repositorio no tiene ningún vínculo de Infisical.
# Loading.
integrations-secrets-loading = Leyendo secretos…
# App scope.
integrations-secrets-app-scope = Aplicación
# Repository scope.
integrations-secrets-repository-scope = Repositorio
# Workspace scope.
integrations-secrets-workspace-scope = Espacio de trabajo
# Link project.
integrations-secrets-link-project = Proyecto
# Link environment.
integrations-secrets-link-environment = Entorno
# Link path.
integrations-secrets-link-path = Ruta
integrations-secrets-link-path-line = / lee la carpeta raíz del entorno.
# Save link.
integrations-secrets-save-link = Guardar vínculo
# Save detected line.
integrations-secrets-save-detected-line = Al guardar, la selección se escribe en .ensemblr/settings.toml.
# Detected.
integrations-secrets-detected = Detectado en .infisical.json
# Committed.
integrations-secrets-committed = Guardado en .ensemblr/settings.toml
# Dismiss.
integrations-secrets-dismiss = Descartar
# Choose identity.
integrations-secrets-choose-identity = Elegir identidad
# Workspace.
integrations-secrets-workspace = Escribir desde el espacio de trabajo
# Site needs https.
integrations-secrets-site-needs-https = La dirección debe empezar por https://.
# Needs client id.
integrations-secrets-needs-client-id = Introduce el ID de cliente de la identidad.
# Needs secret.
integrations-secrets-needs-secret = Introduce el secreto de cliente de la identidad.
# More than one Machine Identity matches the instance.
integrations-secrets-ambiguous-identity = Hay varias identidades que coinciden con esta instancia.
# The heading over the names a Secret resolves to.
integrations-secrets-resolved-names = Nombres resueltos
# A stored Secret's line.
integrations-secrets-stored-here = Se guarda en este equipo y su valor permanece oculto.
# Under the new Secret's name.
integrations-secrets-name-replaces = Si usas un nombre existente, reemplazarás su valor.
# Secrets with no Project chosen.
integrations-secrets-choose-project = Elige un proyecto para editar sus secretos.
# A link whose Machine Identity is gone.
integrations-secrets-unknown-identity = Identidad desconocida
# What a computer-wide Secret reaches.
integrations-secrets-scope-everywhere = Todos los proyectos y espacios de trabajo de este equipo.
# What a Project's Secret reaches.
integrations-secrets-scope-project = Todos los espacios de trabajo de este proyecto.
# What a Workspace's Secret reaches.
integrations-secrets-scope-workspace = Solo el espacio de trabajo seleccionado.
# The empty list of machine identities.
integrations-secrets-no-identities = Aún no hay identidades de equipo
# The add row's name once an identity is listed.
integrations-secrets-another-identity = Otra identidad de equipo
# The add dialog's line: what a machine identity is for.
integrations-secrets-add-identity-line = Una identidad de equipo permite que Ensemblr lea los secretos de tus proyectos desde Infisical en este equipo al iniciar una terminal o un script.
# Under the client secret field.
integrations-secrets-secret-once = Se envía una sola vez y no se vuelve a mostrar.

integrations-secrets-remove-line-fleet = Se quita de todos los equipos de tu flota. Los proyectos vinculados con ella dejan de recibir sus secretos hasta que la vuelvas a añadir.

integrations-secrets-delete-line-fleet = El valor se elimina de todos los equipos de tu flota de forma permanente.

integrations-secrets-stored-shared = Compartido con tu flota y su valor permanece oculto.

integrations-secrets-stored-only-here = Solo en este equipo y su valor permanece oculto.

integrations-secrets-only-here = Solo en este equipo

integrations-secrets-share-question = ¿Compartir { $name } con tu flota?

integrations-secrets-share-line = Tu flota ya tiene una entrada con este nombre. Este valor la sustituye en todos los equipos.

integrations-secrets-share-ok = Compartir
