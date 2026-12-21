# Same as English.
integrations-kaneo-name = Kaneo
# The connect row's name while no account is listed.
integrations-kaneo-not-connected = Kein Kaneo-Konto verbunden
integrations-kaneo-description = Jedes Kaneo-Konto erreicht alle deine Kaneo-Organisationen und Kaneo-Projekte.
integrations-kaneo-connect = Kaneo verbinden
integrations-kaneo-connect-key = Mit API-Schlüssel verbinden
integrations-kaneo-browser = Im Browser anmelden
integrations-kaneo-address = Kaneo-Adresse
integrations-kaneo-address-help = Die Adresse, unter der du Kaneo öffnest. HTTPS ist erforderlich, außer für localhost und Loopback.
integrations-kaneo-api-address = API-Adresse (optional)
integrations-kaneo-key = API-Schlüssel
integrations-kaneo-key-help = Schlüssel in Kaneo erstellen: Settings → Account → API Keys.
integrations-kaneo-key-required = API-Schlüssel eingeben oder im Browser anmelden.
integrations-kaneo-connected = Verbunden
integrations-kaneo-reconnect = Erneut verbinden
integrations-kaneo-reconnect-required = Erneute Verbindung erforderlich
integrations-kaneo-unreachable = Nicht erreichbar
integrations-kaneo-spec-refused = Spezifikation abgelehnt
integrations-kaneo-disconnect = Trennen
# The question the disconnect dialog asks.
integrations-kaneo-disconnect-title = Dieses Kaneo-Konto trennen?
integrations-kaneo-disconnect-body = Sein Token und die zwischengespeicherten Issues werden von diesem Computer entfernt.
integrations-kaneo-address-invalid = Gültige HTTPS-Adresse eingeben; HTTP nur für localhost oder Loopback.
integrations-kaneo-spec-notice = Dieser Kaneo-Instanz fehlt { $missing }. Unterstützt seit { $floor }.
integrations-kaneo-unauthorized = Kaneo hat die Zugangsdaten abgelehnt. Konto erneut verbinden.
integrations-kaneo-rate-limited = Kaneo begrenzt Anfragen. Später erneut versuchen.
integrations-kaneo-sign-in-timed-out = Kaneo-Anmeldung abgelaufen. Erneut versuchen.
integrations-kaneo-sign-in-denied = Kaneo-Anmeldung abgelehnt. Erneut versuchen.
integrations-kaneo-sign-in-canceled = Kaneo-Anmeldung abgebrochen.
integrations-kaneo-ports-busy = Die Rückrufports sind belegt. Andere Anmeldung schließen und erneut versuchen.
integrations-kaneo-asset-host-refused = Kaneo hat die Anhangadresse abgelehnt.
integrations-kaneo-narrowed = Einige Kaneo-Konten konnten nicht gelesen werden. Gespeicherte Issues werden angezeigt.
integrations-kaneo-close-out-skipped = Das verknüpfte Kaneo-Issue konnte nicht geschlossen werden.
integrations-kaneo-project-key-ambiguous = Dieser Schlüssel passt zu mehreren Kaneo-Projekten. Eine Kaneo-Projekt-ID angeben.
integrations-kaneo-sync-paused = Kaneo-Abgleich wegen Anfragelimit pausiert. Fortsetzung bei der nächsten Aktualisierung.
# Same as English.
integrations-kaneo-account-line = Angemeldet als { $user } · { $state }{ $has-refusal ->
        [yes] { " " }· { $refusal }
       *[no] { "" }
    }{ $has-expiry ->
        [yes] { " " }· { $expiry }
       *[no] { "" }
    }
integrations-kaneo-expires = Sitzung läuft ab: { $expiry }
integrations-kaneo-copy-note = Die Kaneo-Zugangsdaten werden einmal in den Geheimnisspeicher der gewählten Umgebung kopiert.

# Same as English.
integrations-kaneo-account-name = { $name } · { $detail }
integrations-kaneo-account-name-both = { $name } · { $authority } · { $person }
# Same as English.
integrations-kaneo-copy-name = Kaneo: { $account }

integrations-kaneo-disconnect-body-fleet = Sein Token und die zwischengespeicherten Issues werden von jedem Rechner Ihrer Flotte entfernt.
