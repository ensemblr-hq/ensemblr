# Automations have pages of their own, and Issue links have one editor

Applies to Ensemblr. Amends ADR 0275. Amended by [ADR 0317](0317-the-app-says-when-an-automation-needs-the-user.md): the runs dialog lists every kept run.

Setting up Issue pickups took four Settings panes. The pickups and the commands sat under Scripts, the Machine that runs them under Environments, the limit under Machines there, and the lists of teams and projects could be changed both under Issues and in the pickups' own card. A person could not see in one place what stood between them and a running pickup.

## Decision

**Repository → Automations holds what runs for one repository.** It comes after Issues and shows where the automations run, the pickups and the scheduled commands, with what stands in each one's way and the button that fixes it. Scripts holds neither kind.

**You → Automations holds what applies to every repository.** It has the default Machine of the Fleet, which was under Environments, and "Issues at once" for each Machine. Environments has neither.

**The app adds and edits both kinds.** Add and Edit write to the `settings.toml` of a live Workspace, or make one first. The write keeps ADR 0275's check that the file still says what the user saw.

**Issue links are edited under Repository → Issues and nowhere else.** The app no longer writes `[linear]` or `[kaneo]`. Both are still read, and the user's picks still replace them tracker by tracker (ADR 0278).

**"Set up the factory" opens a chat with `/factory:adopt` typed in and unsent.** It is on the empty page and in the Add menu. Nothing runs until the user sends it, and nothing turns on by itself.

**The runs dialog shows the latest run.** Older ones are still read with `ensemblr automation log --run`.

Approval, the Machine rule of ADR 0276 and `permit` are unchanged.
