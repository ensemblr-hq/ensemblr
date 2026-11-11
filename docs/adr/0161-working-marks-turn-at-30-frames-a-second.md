# Working marks turn at 30 frames a second

ADR 0119 set the working marks to 8 frames a second, in step, so fifty of them cost one redraw. They are the spinners in the sidebar, the chat tabs, the Agents panel, the dock and every button that is busy. At 1.2 s a turn that is 37.5° a frame. The owner found every spinner outside the timeline choppy; the timeline's looked smooth only because streaming text redraws it far more often than the cap allows the others. The owner asked for smooth spinners.

## Decision

**The working marks turn at 30 frames a second, still in step.** `ensemblr_ui::status_mark`'s `FPS` is 30, so each frame turns the arc 10°. Every spinner still shares the one synced animation, so fifty of them still cost one redraw a frame: 30 redraws a second while anything works, up from 8. Reduced motion still holds them still.

## Considered options

- **Keep 8 frames a second.** The cheapest, and what the owner reported as broken.
- **The display's full rate.** Smoothest, but the window would draw at 60 to 144 frames a second for as long as any agent thinks. ADR 0119 rejected that, and ADR 0108's budgets would feel it most.
- **15 or 24 frames a second.** The arc would still jump 20° or 12.5° a frame, which shows as stepping on the lopsided loader-circle icon.

## Consequences

- While an agent works, the views holding a spinner redraw 30 times a second instead of 8. Cached views keep the rest of the window still, as before.
- `ensemblr_ui::status_mark` is shared, so Concierge's spinners and its refresh button turn at 30 frames a second too.
- `just bench`'s frame floor (`FEWEST_FRAMES_PER_S`) stays at 4, since it only detects a window that isn't on screen.
- The next `just bench` run should confirm the app's CPU stays inside ADR 0108's budgets with fifty agents working, `app_cpu_hidden_terminals` included: at 8 frames a second one running script's arc in the dock's tab already cost 1.5 % of a core against its 0.3 % (`docs/plan/ensemblr/bench/phase-09.md`).
