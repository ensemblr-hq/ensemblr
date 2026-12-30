<!-- Not released yet. To release: rename this file to v<version>.md, put the version in place of each <version>, and delete this comment. -->

## New in both apps

- On Linux without Nix, one command installs either app for your user, with its menu entry and its terminal command: `curl -fsSL https://raw.githubusercontent.com/ensemblr-hq/ensemblr/master/install.sh | sh`. Add `-s -- concierge` for Concierge.

## New in Ensemblr

- The same script sets up a server: `-s -- --headless` installs only the daemon and the `ensemblr` command, as a service that keeps running after you log out. It needs no FUSE. See [Installing on Linux](https://github.com/ensemblr-hq/ensemblr/blob/master/docs/linux-install.md#install-script).
