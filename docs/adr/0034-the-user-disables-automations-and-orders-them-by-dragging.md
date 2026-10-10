# The user disables Automations and orders them by dragging

The sidebar listed Automations by name, and a row had no menu: renaming one, moving it into a Project or deleting it meant opening its page. The only way to stop an Automation firing was to delete it. The user asked for a right-click menu with Rename, Delete and a way to put an Automation in a Project, for dragging Automations into the order they want, for each row to name its Project, and for a switch that stops an Automation without deleting it, on its page and in the menu.

## Decision

**An Automation can be disabled.** A disabled Automation keeps its definition, its Runs and its place in the list, but its Trigger starts nothing. The trigger engine arms no schedule, watched Folder, login or wake for it, a webhook call to it is refused exactly like one with the wrong secret, and `concierge run` refuses it with a message that says why. "Run now" still starts it. Run now isn't a Trigger (see the glossary), and it lets the user try an Automation they have stopped. The list reports a disabled Automation as not armed, with no problem and no next run.

**Enabling goes through its own request.** `SetAutomationEnabled { automation, enabled }` sets it, and the daemon saves the Automation as it saves any edit. A save resets a schedule's checkpoint (ADR 0021), so a schedule enabled again counts from that moment: the times it missed while disabled start no Run. Setting the value it already has writes nothing. The flag isn't part of `AutomationSpec`, so `UpdateAutomation` keeps whatever the Automation had, and saving the Automation's page with edits made before a toggle can't undo the toggle. A new Automation starts enabled, and one saved before this change reads as enabled.

**A disabled Automation still holds its Project.** Deleting a Project is refused while an Automation runs in it (ADR 0030), and that includes a disabled one, because Run now can still start it there.

**An Automation the user placed has a rank.** `PlaceAutomation { automation, before }` ranks Automations the way `PlaceProject` ranks Projects, and `AutomationEvent::Placed` records it. Automations come in rank order, and the ones never placed follow them by name. The first drag ranks every Automation in the order shown. A new Automation goes below the placed ones. The daemon places Projects and Automations through the same code.

**Rename and Move to Project are edits.** The sidebar sends `UpdateAutomation` with the Automation's definition and only its name or Project changed, as the page's Save would. Moving an Automation into a Project goes through the same check against the Project's deletion as any save. The sidebar shows the change before the daemon answers, so a second edit made in the meantime builds on the first, and a refused one is undone when the list is read again. The Automation's page takes a change the daemon reports into every field the user hasn't changed in its form, so a rename from the sidebar reaches a page with unsaved edits without being undone by its next Save.

**The Linux sidebar.** An Automation's right-click menu has Rename, Disable or Enable, Move to Project and Delete. Rename edits the name in place, as it does a Task's title. Move to Project lists No Project and then each Project, with a check by the one the Automation is in, as the page's Project picker does. Delete asks first. A row names its Project before its next run or its problem, and a disabled row is dimmed and says "Disabled". Dragging a row onto another places it as Projects are placed. The Automation's page has an "Enabled" switch in its header that takes effect at once, without Save.

## Considered options

- **The flag in `AutomationSpec`.** The page sends the whole spec on Save, so a form opened before a toggle in the sidebar would quietly undo it.
- **Refusing Run now on a disabled Automation.** Disabling is about the Trigger. The user starts Run now by hand, and refusing it would leave no way to try an Automation without enabling it.
- **Catching up on a schedule enabled again.** The user disabled it so it wouldn't run. Starting a Run for the time it missed the moment they enable it would surprise them.
- **Rename and Move requests of their own.** They would do what `UpdateAutomation` already does. The cost of reusing it is that a rename also resets a schedule's checkpoint, and a running daemon has already started anything due by then.
- **Grouping Automations under their Projects, as Tasks are.** The user asked to see each Automation's Project, and the list stays short. Naming the Project on the row does that without a second tree in the sidebar.

## Consequences

- `PROTOCOL_VERSION` is 10: `AutomationInfo` has `enabled`, and there are `SetAutomationEnabled` and `PlaceAutomation`.
- Migration 6 adds `automations.rank`, and fold version 7 rebuilds the projections. Saving an Automation now updates its row instead of replacing it, so a save keeps the rank.
- The CLI has `concierge automation enable` and `disable`, and its table says `off` for a disabled Automation. There's no CLI command to place one.
- Nothing pushes Automation changes to clients. The Linux UI lists Automations again after each change it makes, as it already did after a save.
