# Phase 15: SwiftUI app: menu bar, Main window, Quick panel

- Linear: [THE-251](https://linear.app/theswisscheese/issue/THE-251)
- Milestone: M4 macOS app
- Depends on: [phase 13](phase-13-macos-daemon.md),
  [phase 14](phase-14-uniffi-bridge.md)
- ADRs: 0002, 0003
- Code: `macos/Concierge`, `macos/Packages/ConciergeKit`

## Goal

The macOS app matches the Linux UI feature for feature, with Liquid Glass on
macOS 26 and later.

## Work

- A resident app that starts at login with its windows hidden (an
  `SMAppService` login item) and owns the menu-bar icon.
- The Main window with the same surfaces as
  [phase 7](phase-07-linux-main-window.md), plus Automations from
  [phase 9](phase-09-automations.md) and the Outputs list.
- The Quick panel as a non-activating panel near the top of the screen,
  opened from the menu-bar icon or a global hotkey.
- Claude's Questions in the Main window and the Quick panel, with the same
  keyboard, "Other", notes, previews and review step as the Linux prompt
  (ADR 0038, THE-257).
- Settings' Network section, which lists the hosts a sandbox reaches and
  edits the user's own through the daemon (ADR 0048, THE-266).
- The setup screen from the Linux UI (ADR 0050, THE-268), plus installing
  Claude Code on macOS 13 or later: "Install with Homebrew"
  (`brew install --cask claude-code`, with a note that Homebrew installs
  don't update themselves) when `brew` is on the login shell's `PATH` or in
  `/opt/homebrew/bin` or `/usr/local/bin`, and the native installer
  (`curl -fsSL https://claude.ai/install.sh | bash`) otherwise or as the
  second option. The screen shows the exact command, runs it only after a
  click and streams its output; a failure links to
  https://code.claude.com/docs/en/troubleshoot-install. An outdated `claude`
  is offered `claude update`, or `brew upgrade claude-code` for a Homebrew
  install.
- Subagent cards in the Task view, with their steps under them and the
  count of those running in the header, from the history entries'
  `subagent` link and `SubagentsChanged` (ADR 0053, THE-272).
- Settings' Storage section and the Task delete confirmation with its
  checkboxes, which show what Concierge keeps on disk, deleted Tasks
  included, and move files to the Trash through the daemon (ADR 0051,
  THE-267).
- Settings' Connectors section, the Connectors list in the Automation editor
  and a Project's "Connectors…" dialog, and the Connectors control in the
  Task header, which list every MCP server Claude Code loads with its kind,
  status and tools and set each one Allowed, Ask first or Off through the
  daemon (ADR 0056, THE-274).
- Liquid Glass on macOS 26 and later, vibrancy materials on macOS 15, and
  macOS 27 APIs behind `#available(macOS 27, *)`. Shared styling lives in the
  `DesignSystem` module.
- No behaviour in Swift. Anything both UIs need goes into the daemon.

## Done when

- The checks from phases 7, 8 and 9 pass on macOS 15 and on macOS 26 or
  later.
