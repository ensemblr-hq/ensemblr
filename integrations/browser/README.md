# Send to Concierge: browser extension

A WebExtension for Firefox and Chromium. Right-click a page, a link, an image
or selected text and choose "Send to Concierge". The extension passes what you
clicked to a native messaging host, `concierge browser-host`, which hands it to
the Linux app the way `concierge share` does, and the Share picker opens.
Nothing reaches Claude until you press Send in the Task's Composer (ADR 0039).

The extension requests three permissions: `contextMenus`, `nativeMessaging`
and `activeTab`. The browser grants `activeTab` for the tab you right-click,
so the share can carry that page's title. The
extension has no content scripts and does not read the page. It sends only what the
context menu event provides.

## Files

| Path | Purpose |
| --- | --- |
| `src/background.js` | The background script, shared by both browsers. |
| `manifest.firefox.json` | MV3 manifest with `background.scripts` and a fixed Gecko id. |
| `manifest.chromium.json` | MV3 manifest with `background.service_worker` and a `key` that fixes the id. |
| `host/firefox.json`, `host/chromium.json` | Native messaging host manifest templates. `@host@` is replaced with the host's path. |
| `icons/` | 16, 32, 48 and 128 px PNGs rendered from `packaging/linux/dev.soldunov.concierge.svg`. |

`nix build .#concierge-browser` lays them out under `share/concierge/browser/`:

```
firefox/                 unpacked Firefox extension
chromium/                unpacked Chromium extension
concierge-firefox.xpi    the firefox/ directory, zipped
host/firefox/dev.soldunov.concierge.json     only when built with hostPath
host/chromium/dev.soldunov.concierge.json    only when built with hostPath
```

The extension version is the workspace version in `Cargo.toml`. The package's
install check fails if a manifest differs.

## Fixed ids

| Browser | Id |
| --- | --- |
| Firefox | `share@concierge.soldunov.dev` |
| Chromium, Chrome, Brave | `jicbjkfnggdimfalaojaaigifckdeaic` |

The Chromium id is derived from the `key` in `manifest.chromium.json`: the
first 32 hex digits of the SHA-256 of the DER public key, with `0-f` mapped to
`a-p`. The private key was deleted after generation, so the id stays fixed as
long as `key` does. If you change `key`, change `allowed_origins` in
`host/chromium.json` as well.

## Loading it

Firefox:

- For development, open `about:debugging#/runtime/this-firefox`, choose "Load
  Temporary Add-on" and select `manifest.json` in the `firefox/` directory.
  The add-on is removed when Firefox restarts.
- For permanent use, the `.xpi` has to be signed by Mozilla as an unlisted
  add-on. Release Firefox refuses unsigned extensions permanently. Signing
  needs the maintainer's addons.mozilla.org account, and nothing here is
  signed yet. Developer Edition and Nightly accept unsigned add-ons when
  `xpinstall.signatures.required` is `false`.

Chromium, Chrome, Brave:

1. Open `chrome://extensions` and turn on Developer mode.
2. Choose "Load unpacked" and select
   `~/.local/share/concierge/browser/chromium`, where the home-manager module
   links it. That path stays the same when the package updates; a path in the
   Nix store doesn't.

Both browsers also need the host manifest in their native messaging directory.
The home-manager module installs it for the browsers in
`programs.concierge.share.browsers`. The host itself is
`libexec/concierge/browser-host` in the main package.

## Host contract

On each click the extension calls
`runtime.sendNativeMessage("dev.soldunov.concierge", message)`. Absent or
empty fields are left out.

| Menu | Message |
| --- | --- |
| page | `{"kind":"page","url":<tab url>,"title":<tab title>}` |
| link | `{"kind":"link","url":<link url>,"title":<link text>}`. Only Firefox provides the link text. |
| image | `{"kind":"image","url":<image url>,"title":<tab title>}`. The URL is sent, not the image bytes. |
| selection | `{"kind":"selection","text":<selected text>,"url":<tab url>,"title":<tab title>}` |

URLs are plain strings. `file:`, `data:`, `javascript:`, `about:` and `chrome:`
URLs are passed on unchanged, and the host decides what to accept.

The host replies `{"ok":true}` or `{"ok":false,"error":"..."}`. On an error
reply, or when the call throws because the host is not installed, the
extension logs with `console.error` and shows a "!" badge on that tab's toolbar
button for four seconds.
