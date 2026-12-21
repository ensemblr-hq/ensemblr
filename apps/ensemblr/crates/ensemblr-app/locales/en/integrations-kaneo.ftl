integrations-kaneo-name = Kaneo
# The connect row's name while no account is listed.
integrations-kaneo-not-connected = No Kaneo account is connected
integrations-kaneo-description = Each Kaneo account reaches every Kaneo organization and Kaneo project you belong to.
integrations-kaneo-connect = Connect Kaneo
integrations-kaneo-connect-key = Connect with API key
integrations-kaneo-browser = Sign in with the browser
integrations-kaneo-address = Kaneo address
integrations-kaneo-address-help = The address you open Kaneo at. Use HTTPS, except on localhost or loopback.
integrations-kaneo-api-address = API address (optional)
integrations-kaneo-key = API key
integrations-kaneo-key-help = Create a key in Kaneo: Settings → Account → API Keys.
integrations-kaneo-key-required = Enter an API key or sign in with the browser.
integrations-kaneo-connected = Connected
integrations-kaneo-reconnect = Reconnect
integrations-kaneo-reconnect-required = Reconnect required
integrations-kaneo-unreachable = Unreachable
integrations-kaneo-spec-refused = Spec refused
integrations-kaneo-disconnect = Disconnect
# The question the disconnect dialog asks.
integrations-kaneo-disconnect-title = Disconnect this Kaneo account?
integrations-kaneo-disconnect-body = Its token and cached issues are removed from this computer.
integrations-kaneo-address-invalid = Enter a valid HTTPS address, or HTTP on localhost or loopback.
integrations-kaneo-spec-notice = This Kaneo instance lacks { $missing }. Supported since { $floor }.
integrations-kaneo-unauthorized = Kaneo refused the credential. Reconnect this account.
integrations-kaneo-rate-limited = Kaneo is limiting requests. Try again later.
integrations-kaneo-sign-in-timed-out = Kaneo sign-in timed out. Try again.
integrations-kaneo-sign-in-denied = Kaneo sign-in was denied. Try again.
integrations-kaneo-sign-in-canceled = Kaneo sign-in was canceled.
integrations-kaneo-ports-busy = The browser callback ports are busy. Close another sign-in and retry.
integrations-kaneo-asset-host-refused = Kaneo refused the attachment address.
integrations-kaneo-narrowed = Some Kaneo accounts could not be read. Showing cached issues.
integrations-kaneo-close-out-skipped = The linked Kaneo issue could not be closed.
integrations-kaneo-project-key-ambiguous = This key matches several Kaneo projects. Set a Kaneo project id.
integrations-kaneo-sync-paused = Kaneo sync paused under the request limit. It continues at the next refresh.
integrations-kaneo-account-line = Signed in as { $user } · { $state }{ $has-refusal ->
        [yes] { " " }· { $refusal }
       *[no] { "" }
    }{ $has-expiry ->
        [yes] { " " }· { $expiry }
       *[no] { "" }
    }
integrations-kaneo-expires = Session expires: { $expiry }
integrations-kaneo-copy-note = The Kaneo credential is copied once to the selected Environment and kept in its secret store.

# Same as English.
integrations-kaneo-account-name = { $name } · { $detail }
integrations-kaneo-account-name-both = { $name } · { $authority } · { $person }
# Same as English.
integrations-kaneo-copy-name = Kaneo: { $account }

# What disconnecting removes, inside a Fleet.
integrations-kaneo-disconnect-body-fleet = Its token and cached issues are removed from every Machine in your Fleet.
