# About names the EU trade mark, without ®

ENSEMBLR is a registered EU word mark, No. 019409841, registered on 28 November 2026 in classes 9 and 42 to Philipp Soldunov. It expires on 15 August 2036 unless renewed. The repository goes public at launch, and section 6 of the Apache License gives no permission to use the name beyond describing where the software comes from.

## Decision

Both apps' About panes show a trade mark row under the license: "Ensemblr is a registered EU trade mark (No. 019409841) of Philipp Soldunov." The README says the same in its License section. This adds a row to the About panes of ADR 0040 and 0166.

The row's words, the number and the owner live once, in `ensemblr_ui::trade_mark`. The row is translated like any other text and always names the EU. Concierge's row also says "Ensemblr", the registered mark.

The apps and the README never use ®. They reach people in countries where the mark isn't registered, and some countries restrict the symbol to marks registered there. In the United States, that means registered with the USPTO.

## Considered options

- "Ensemblr®" in the apps: shorter, but wrong in the United States.
- Leaving the owner out, since the register lists them under the number: a transfer would need no change, but a reader couldn't tell whose mark it is without looking it up.
- A message in each app's catalogue: two copies of the number and owner, and twice the translations.

## Consequences

If the mark isn't renewed, or is surrendered or cancelled, remove the row and the README's sentence. If the mark changes hands, update the owner in both places. A registration elsewhere needs a change to the notice and a new ADR.
