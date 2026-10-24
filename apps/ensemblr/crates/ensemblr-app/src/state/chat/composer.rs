//! One chat tab's composer (phase 8, Builder C; the plan's §3.6): a
//! multiline `gpui-component` field with `submit_on_enter(false)`, Enter
//! taken in a capture as config.json's send key says, attachments as
//! inline tokens and stored text in a tray, the `@`, `/` and `#` popups,
//! paste caught before the field, attaching through the daemon's store at
//! once, and sending, steering and queueing. Its draft lives in
//! `AppState`'s `ChatTabs`; nothing heavy runs on a keystroke.
