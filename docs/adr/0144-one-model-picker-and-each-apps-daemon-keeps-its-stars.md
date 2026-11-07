# One model picker for both apps, and each app's daemon keeps its stars

Both composers changed the model through a popup menu with a submenu of thinking levels, and Ensemblr had a second button for the level. The owner asked for a picker shaped like T3 Code's in both apps, with starred models that last.

## Decision

`ensemblr-ui` owns the picker (`model_picker`) and the control that opens it (`model_trigger`). The control shows the Harness's mark, the model and its level ("✳ Opus 5.5 · High"); a name longer than 22 characters is cut there and shown whole in the picker. The picker has a rail (Favorites, then each usable Harness), a search over every Harness's models, a list with a star and a check on the current model, ⌘1 to ⌘9 (Ctrl on Linux) on the first nine rows, the highlighted model's thinking levels in a column beside the list, and a footer with Fast where a Harness has it and the app's own access controls. Each app maps its models into the picker's plain data and carries out what the user picks; the picker knows no Task, Session or settings file.

A star is a preference of one Machine, so each app's daemon keeps it with that app's other settings:

- Ensemblr: `app.models.starredModels` in `config.json`, a list of model ids in the order starred. The Settings window gives it no row; the picker's stars set it.
- Concierge: the store's meta key `starred_models`, one `<harness word>/<model>` a line, since two Harnesses can offer a model of the same name. The defaults answer carries the list and each installed Harness's models as it last offered them, and `StarModel` changes one star.

A file or store from before stars has none. A star on a model no Harness offers any more stays and is skipped in Favorites.

A chat keeps the Harness its first message ran on (ADR 0088). After that message the rail still shows the other usable Harnesses, and their models are listed but can't be picked; the list says why. Before it, picking another Harness's model moves the chat to that Harness.

## Consequences

- Concierge's Access level and Approval mode, and Ensemblr's Permission mode, are reached from the picker's footer as well as from where they were.
- No Harness driver has a Fast mode yet, so neither app shows the toggle. The picker draws it once an app passes the Harness's state.
- The composer's own key handling steps aside while the picker is open, so Enter picks a model there instead of sending the draft.
