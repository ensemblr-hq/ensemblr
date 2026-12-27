## GPUI verifier

Capture with the pack's script, one run per state:

```sh
sh scripts/dev.sh sh scripts/capture.sh <absolute evidence dir> <state> <commands-file>
```

The commands file holds `gpui_kit::driver` lines that bring the window into the state, such as `click label:Settings` or `move label:Save`. The protocol is at `https://gpui-kit.com/docs/driver.md`, or `docs/driver.md` in the pinned checkout. The `default` state needs no file.

- The script covers the three widths and both themes, on a private X server. It never touches the user's screen.
- The script needs Linux. On macOS use the driver's own `screenshot` command on the running `app` run script, at the same widths and themes; when that gives no picture, record `visual: unverified`, which keeps the pull request a draft.
- A non-zero exit means a failed command, a blank shot or a wrong size. Report the state as `FAIL` or, when nothing renders at all, record `visual: unverified` with the script's output.
- A state the view cannot reach is `n/a` with the reason.
- Wayland-only behavior (window chrome, blur, layer shell) does not show under X. Check it in the running `app` run script and say so in the verdict.

Done when every cell has a screenshot you opened and a `PASS`, `FAIL` or `n/a` line.
