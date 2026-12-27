# Kaneo

Connect a Kaneo account in **Settings › Integrations › Connect Kaneo**, or in
the Setup wizard's optional **Trackers** step. One account reaches every Kaneo
organization and Kaneo project you belong to on that Kaneo instance.

Enter the address you open Kaneo at. The default is `https://cloud.kaneo.app`.
Ensemblr uses its `/api` endpoint. If the API lives elsewhere, enter its address
in **API address (optional)**. Remote addresses require HTTPS with a trusted
certificate. HTTP is accepted for localhost and loopback addresses.

Choose either way to connect:

1. In Kaneo, open **Settings → Account → API Keys**, create an API key, then paste
   it into Ensemblr and choose **Connect with API key**.
2. Choose **Sign in with the browser** and finish the sign-in in your browser.
   A browser session lasts 30 days. When it expires, the account says
   **Reconnect required**; choose **Reconnect** to sign in again.

Ensemblr checks the instance's API specification before accepting the account.
If required operations are missing, the message names them and the supported
release floor, v2.29.3. Upgrade that Kaneo instance before reconnecting.

A repository takes every issue the account reaches until you choose which Kaneo
projects belong to it. Open **Settings**, pick the repository under
**Repository**, choose **Issues**, then **Add** beside **Kaneo**. The list works
at once, and every Machine in your Fleet uses it.

To give everyone who clones the repository a default, add this to its
`.ensemblr/settings.toml`:

```toml
[kaneo]
projects = ["KAN", "project-id"]
```

Keys match without case sensitivity. Use a Kaneo project id when several Kaneo
projects share a key: such a key takes no issues, and the **Issues** pane and
Setup say so. Adding the project you mean in the pane settles it. A list you
pick in Settings is used instead of this one, and **Use settings.toml** goes
back to it. [Integrations](integrations.md#which-issues-belong-to-which-repository)
has the details, which are the same for Linear.

When you create a Workspace from an issue's detail, Ensemblr asks every
connected Machine which of its repositories take the issue, and lists those.

Ensemblr calls an account by its instance's name. When the instance has no name
of its own, it uses the host, with the port if the address has one. Settings shows who is signed in, the state and
the browser session expiry. **Copy sign-in** copies its sign-in to another
Environment and shows when there is one to copy to. **Reconnect** appears when the
account needs it or its session ends within 7 days. **Disconnect** removes the
account and its cached issues from this Environment. If something goes wrong, the
section says so above its card.
Credentials stay in the Environment's secret store and never enter repository
settings.

In the Issues view's organization filter, each account has its tracker's icon,
so a Linear organization and a Kaneo instance with the same name stay apart.
