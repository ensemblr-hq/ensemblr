# The Ensemblr Bridge has controls of its own, outside the Connectors

Amends ADR 0124, ADR 0137 and ADR 0180.

> Amended by ADR 0310: a chip that both the Task and its Project link says **Task and Project** and has a button that removes the Task's own link.

> Amended by ADR 0214: in light mode the lit e takes the azure accent `#0963c4`.

The Ensemblr Bridge was set as one row among the Connectors. That row held the Bridge's setting, Ensemblr's state and the Bridge Task picker, and in a Task's panel a checkbox for every Ensemblr Project on the computer. With twenty Projects, the list of MCP servers turned into a list of repositories, and the one Connector that starts agents outside Concierge's sandbox looked like any other server. The owner asked for the Bridge to have controls of its own, with a button in the composer for linking Projects quickly.

## Decision

**No list of Connectors shows the Ensemblr Connector.** Settings' Connectors section, a Project's Connectors tab, an Automation's list and a Task's Connectors panel leave its row out, and the panel's count doesn't include it. The Connector, its setting in each scope and ADR 0180's rules stay as they were: a Task reaches Ensemblr only with the setting not Off and at least one Linked Ensemblr Project. Other Connectors never applied to it and still doesn't.

**The composer has an Ensemblr Bridge button.** It sits after Attach and shows Ensemblr's symbolic e, then the Task's first link and how many more ("Website +2"). The e takes Ensemblr's blue while the Task reaches its links: the setting isn't Off, Ensemblr runs and something is linked. Otherwise the e is muted, and a Task whose Bridge is Off adds "· Off" after its links, so the state never rests on colour alone. The button opens a menu with Ensemblr's state, the setting for this Task, the warning while it isn't Off, and the Task's links in a multi-select field.

**Settings has an Ensemblr Bridge section, and a Project an Ensemblr tab.** The section holds Ensemblr's state, the default for every Task and the Bridge Task picker. The tab holds the setting for the Project's Tasks and the Project's links.

**Links are picked in one multi-select field.** A list of checkboxes grows with every Project in Ensemblr. The field shows the links as chips instead, each with a button that unlinks it, and a link the Task's Project makes as a chip that says so and has no button. Under the chips a search offers the unlinked Projects, five at most until the user types, with a line counting the rest. A click or Enter links one. The composer's menu and the Project's tab use the same field, and the menu puts the keyboard in its search when it opens.

**Nothing of the Bridge shows where Ensemblr was never run.** The button, the section and the tab follow `EnsemblrState::NotInstalled`, as the old row did. A section or tab that disappears while open gives way to Connectors or to Tasks.

**Ensemblr's e is the Bridge's icon in Concierge.** ADR 0137 kept the symbolic e for Ensemblr alone. Concierge now draws the same SVG on the composer's button, before the Project's Ensemblr tab label and as the Settings section's icon. It takes Ensemblr's blue where the Bridge reaches linked Projects: ADR 0140's royal blue in light mode and, in dark mode, the palette's lighter needs-you blue, since the deep one is too faint for a small glyph on the dark chrome. Elsewhere it takes the ink of the label beside it. The owner asked for the e on the tab, so, as ADR 0166 did for Ensemblr's title band, the tab and the Settings list set it beside the name. The composer's button keeps it alone, with the name in its tooltip and the menu's title.

## Considered options

- **Let a link turn the Bridge on.** One click would let a Task reach a Project, with no setting to change. But the setting is also where Ask first lives, and its Off default (ADR 0124) keeps unsandboxed agents away from Tasks that never asked for them. The menu puts the setting beside the links instead.
- **Put the button on the line under the composer**, beside Access and Connectors. That line holds the Task's limits. The Bridge is something the Task works with, as its attachments are, so it sits in the composer's own row.
- **gpui-component's Combobox with several picks.** It opens its list in a dropdown, which in the composer would stack over the Bridge's own menu, and its trigger joins the picks into one line of text, where a Project's link can't be told from the Task's.
- **Draw the kit's three-blue e.** It needs a PNG render per scale, and those live in Ensemblr's own crate. The symbolic SVG is shared and takes one colour.

## Consequences

- A Task's Connectors count drops by one where the Ensemblr Connector was on.
- An Automation's editor can no longer set the Ensemblr Connector; its Runs take their Project's setting. A setting an Automation saved before still applies.
- A Project added in Ensemblr shows in the menu the next time the Bridge starts, as before.
